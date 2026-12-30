use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};
use std::slice;

use split_core::audio::audio_output::AudioOutput;
use split_core::edge_voices::NO_DETAILS;
use split_core::online_voices::OnlineVoice;
use split_core::service_network::boundary::{
    ExchangeId, HttpRequestView, NetworkCalls, NetworkEventKind, SocketRequestView,
};
use split_core::service_network::site::ProfileId;
use split_core::speech::utterance::UtteranceView;
use split_core::voice_lists::NO_VOICES;

use super::outputs::{
    split_audio_output, split_choose_audio_output, split_use_chosen_audio_output,
};
use super::profile_voices::{
    split_edge_voice_details, split_is_signed_out, split_speaker_end_voices,
    split_speaker_forget_voices, split_speaker_read_voices, split_speaker_read_voices_in,
    split_voice_table,
};
use super::speaking::{split_speaker_stop, voice_of};
use super::*;

const PROFILE: ProfileId = ProfileId(7);

/// The service gets the id as it is: also one that no list of ours has.
#[test]
fn a_voice_is_known_by_its_service_and_its_id() {
    let voice_of_view = |service: i32, voice: &str| {
        voice_of(&UtteranceView {
            text: null(),
            text_length: 0,
            service,
            voice: voice.as_ptr(),
            voice_length: voice.len(),
            utterance: 1,
            rate: 1.0,
            volume: 1.0,
            profile: PROFILE,
        })
    };
    for (service, id) in [
        (Service::Google, "nova"),
        (Service::Google, "koda"),
        (Service::Claude, "airy"),
        (Service::Chatgpt, "orbit"),
    ] {
        let expected = OnlineVoice::named(service, id, PROFILE);
        assert!(expected.is_some());
        assert_eq!(voice_of_view(service as i32, id), expected);
    }
    assert_eq!(voice_of_view(Service::Google as i32, "../nova"), None);
    assert_eq!(voice_of_view(0, "nova"), None);
}

#[test]
fn a_panic_is_caught() {
    assert_eq!(caught("testing", || panic!("a bug")), None::<()>);
    assert_eq!(caught("testing", || 1), Some(1));
}

unsafe extern "C" fn ignore_report(_context: *mut c_void, _report: *const SpeechReport) {}
unsafe extern "C" fn ignore_voices(_: *mut c_void, _: VoicesNews, _: Service) {}
unsafe extern "C" fn ignore_change(_context: *mut c_void) {}
unsafe extern "C" fn refuse_load(_: *mut c_void, _: *const HttpRequestView) -> bool {
    false
}
unsafe extern "C" fn refuse_socket(_: *mut c_void, _: *const SocketRequestView) -> bool {
    false
}
unsafe extern "C" fn refuse_text(_: *mut c_void, _: ExchangeId, _: *const u8, _: usize) -> bool {
    false
}
unsafe extern "C" fn refuse_cookie(_: *mut c_void, _: ProfileId, _: ExchangeId) -> bool {
    false
}
unsafe extern "C" fn ignore_cancel(_: *mut c_void, _: ExchangeId) {}
unsafe extern "C" fn keep_text(context: *mut c_void, text: *const u8, length: usize) {
    // SAFETY: the test hands over a `String` and a text that is good for the call.
    let (kept, text) = unsafe {
        (
            &mut *context.cast::<String>(),
            slice::from_raw_parts(text, length),
        )
    };
    *kept = String::from_utf8(text.to_vec()).unwrap();
}

fn table_of(speaker: &SpeakerHandle, service: Service) -> String {
    let mut table = String::new();
    let context = (&raw mut table).cast();
    // SAFETY: `keep_text` gets a `String`, and the speaker isn't freed yet.
    unsafe { split_voice_table(speaker, service as i32, PROFILE, keep_text, context) };
    table
}

fn edge_details_of(speaker: &SpeakerHandle) -> String {
    let mut details = String::new();
    // SAFETY: as above.
    unsafe { split_edge_voice_details(speaker, keep_text, (&raw mut details).cast()) };
    details
}

fn output_of(speaker: &SpeakerHandle) -> String {
    let mut output = String::new();
    // SAFETY: as above.
    unsafe { split_audio_output(speaker, keep_text, (&raw mut output).cast()) };
    output
}

#[test]
fn a_speaker_starts_stops_and_ends() {
    let folder: Vec<u16> = std::env::temp_dir()
        .join("edgeplus-boundary-test-none")
        .as_os_str()
        .encode_wide()
        .collect();
    let network = NetworkCalls {
        context: null_mut(),
        load: refuse_load,
        connect: refuse_socket,
        send_text: refuse_text,
        ask_last_organization: refuse_cookie,
        cancel: ignore_cancel,
    };
    let parts = SpeakerParts {
        listener: ignore_report,
        context: null_mut(),
        network: &raw const network,
        voices_listener: ignore_voices,
        voices_context: null_mut(),
        edge_voices_listener: ignore_change,
        edge_voices_context: null_mut(),
        outputs_listener: ignore_change,
        outputs_context: null_mut(),
        edge_version: null(),
        edge_version_length: 0,
        data_folder: folder.as_ptr(),
        data_folder_length: folder.len(),
    };
    // SAFETY: no function touches its arguments, and the speaker is freed once.
    unsafe {
        let speaker = split_speaker_new(&parts);
        let handle = speaker.as_deref().unwrap();
        split_speaker_stop(handle);
        let event = NetworkEventView {
            id: ExchangeId(1),
            kind: NetworkEventKind::Ended as i32,
            status: 0,
            bytes: null(),
            length: 0,
        };
        split_speaker_take_network_event(handle, &event);
        for service in Service::ALL {
            split_speaker_read_voices(handle, service as i32, PROFILE);
            split_speaker_read_voices_in(handle, service as i32, PROFILE, null(), 0);
            split_speaker_end_voices(handle, service as i32);
            // Nobody could be asked, so none is listed.
            assert_eq!(table_of(handle, service), NO_VOICES);
        }
        assert_eq!(edge_details_of(handle), NO_DETAILS);
        assert_eq!(output_of(handle), AudioOutput::default().id());
        assert!(!split_choose_audio_output(handle, null(), 0));
        split_use_chosen_audio_output(handle, false);
        assert_eq!(output_of(handle), AudioOutput::default().id());
        for service in Service::ALL {
            assert!(!split_is_signed_out(handle, service as i32, PROFILE));
        }
        split_speaker_forget_voices(handle, PROFILE);
        split_speaker_free(speaker);
        split_speaker_free(None);
    }
}
