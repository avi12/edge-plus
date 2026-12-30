//! The C functions the DLL's C++ calls. Their C++ side is `src/voices/edge/engine/speech_engine.g.h`,
//! which the build script writes.
//!
//! A panic must not unwind into C++, so each of them ends in a line of the log instead.

use std::ffi::{OsString, c_void};
use std::os::windows::ffi::OsStringExt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;

use split_core::audio::audio_output::AudioOutput;
use split_core::disconnected_accounts::AccountUse;
use split_core::online_voices::{OnlineVoice, Service};
use split_core::service_page::script_request::{ProfileId, ScriptAnswer};
use split_core::speech::speaker::Speaker;
use split_core::speech::speaker_parts::SpeakerParts;
use split_core::speech::utterance::{
    PlaybackSettings, SpeechReport, Utterance, UtteranceId, UtteranceView,
};
use split_core::voice_lists::language_code::LanguageCode;
use split_core::voice_providers::box_layout::{BoxLayout, ToldLayout};

use crate::audio::audio_outputs::AudioOutputs;
use crate::audio::output_watch::OutputWatch;
use crate::audio::windows_voice;
use crate::disconnected_accounts;
use crate::edge_voices::EdgeVoiceDetails;
use crate::foreign_memory::copy_foreign;
use crate::log::{self, LogCallback};
use crate::online_voices::OnlineBackend;
use crate::service_page::page_bridge::{PageBridge, SitePages};
use crate::voice_choice;
use crate::voice_lists::{self, AllVoiceLists};

/// What C++ holds of a speaker.
#[derive(Debug)]
pub struct SpeakerHandle {
    /// Before the lists it shares: they are this handle's alone once its threads are gone.
    speaker: Speaker<OnlineBackend<SitePages>>,
    /// Before the bridge it asks through, which has to outlive its threads.
    voice_lists: Arc<AllVoiceLists<SitePages>>,
    edge_voices: EdgeVoiceDetails,
    outputs: Arc<AudioOutputs>,
    _output_watch: OutputWatch,
    pages: PageBridge,
}

/// Takes a text, good during the call.
pub type TakeText = unsafe extern "C" fn(context: *mut c_void, text: *const u8, length: usize);

/// What the listeners are called with; C++ vouches that any thread may use it.
struct ListenerContext(*mut c_void);

// SAFETY: `split_speaker_new` asks for a listener and a context that any thread may use.
unsafe impl Send for ListenerContext {}
// SAFETY: as above.
unsafe impl Sync for ListenerContext {}

impl ListenerContext {
    fn pointer(&self) -> *mut c_void {
        self.0
    }
}

/// Sends the lines to come to `callback`; null drops them.
///
/// # Safety
/// `callback` must take any line [`LogCallback`] describes, from any thread, until it is replaced.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_set_log_callback(callback: Option<LogCallback>) {
    // SAFETY: the caller vouches for the callback.
    unsafe { log::set_log_callback(callback) };
}

/// A speaker built of `parts`. Null when Windows has no thread to give. [`split_speaker_free`]
/// ends it.
///
/// # Safety
/// Every function and pointer of `parts` must keep to what [`SpeakerParts`] says, and be good from
/// any thread until the speaker is freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_new(parts: &SpeakerParts) -> Option<Box<SpeakerHandle>> {
    // SAFETY: the caller vouches for the function and its context.
    let pages = unsafe { PageBridge::new(parts.ask_page, parts.pages) };
    let pages_of = |service: Service| pages.for_site(service.site());
    // SAFETY: the caller vouches for the path and its length.
    let data_folder = unsafe { copy_path(parts.data_folder, parts.data_folder_length) };
    let outputs = Arc::new(AudioOutputs::kept_in(&data_folder));
    let (listener, context) = (parts.listener, ListenerContext(parts.context));
    let tell = move |report: &SpeechReport| {
        // SAFETY: the caller vouched for both, and `report` outlives the call.
        unsafe { listener(context.pointer(), report) };
    };
    let voices_listener = parts.voices_listener;
    let voices_context = Arc::new(ListenerContext(parts.voices_context));
    let tell_of_voices = move |profile: ProfileId| {
        // SAFETY: the caller vouched for both.
        unsafe { voices_listener(voices_context.pointer(), profile) };
    };
    let edge_voices_listener = parts.edge_voices_listener;
    let edge_voices_context = ListenerContext(parts.edge_voices_context);
    let tell_of_edge_voices = move || {
        // SAFETY: the caller vouched for both.
        unsafe { edge_voices_listener(edge_voices_context.pointer()) };
    };
    // SAFETY: the caller vouches for the version and its length.
    let edge_version = unsafe { copy_foreign(parts.edge_version, parts.edge_version_length) };
    let edge_version = String::from_utf8(edge_version).unwrap_or_default();
    let edge_voices = EdgeVoiceDetails::new(edge_version, tell_of_edge_voices);
    let outputs_listener = parts.outputs_listener;
    let outputs_context = ListenerContext(parts.outputs_context);
    let tell_of_outputs = move || {
        // SAFETY: the caller vouched for both.
        unsafe { outputs_listener(outputs_context.pointer()) };
    };
    let output_watch = OutputWatch::start(Arc::clone(&outputs), tell_of_outputs).ok()?;
    let voice_lists = Arc::new(AllVoiceLists::new(pages_of, &data_folder, tell_of_voices));
    let backend = OnlineBackend::new(pages_of, Arc::clone(&outputs), &voice_lists);
    let speaker = caught("starting", move || Speaker::new(tell, backend).ok()).flatten()?;
    Some(Box::new(SpeakerHandle {
        speaker,
        voice_lists,
        edge_voices,
        outputs,
        _output_watch: output_watch,
        pages,
    }))
}

/// Hands over what became of a script `ask_page` took.
///
/// # Safety
/// `speaker` must come from [`split_speaker_new`] and not be freed yet, and `answer` must hold a
/// text of its length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_take_answer(speaker: &SpeakerHandle, answer: &ScriptAnswer) {
    // SAFETY: the caller vouches for the text and its length.
    caught("reading", || unsafe {
        speaker.pages.take_answer(answer);
    });
}

/// Replaces what is being said. False when the service can have no such voice: then nothing changes
/// and no report comes.
///
/// # Safety
/// `speaker` must come from [`split_speaker_new`] and not be freed yet, and `utterance` must hold a
/// text of its length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_speak(
    speaker: &SpeakerHandle,
    utterance: &UtteranceView,
) -> bool {
    let is_taken = caught("speaking", || {
        let Some(voice) = voice_of(utterance) else {
            log::write(format_args!("[voices] there is no such voice"));
            return false;
        };
        speaker.speaker.speak(Utterance {
            id: UtteranceId(utterance.utterance),
            // SAFETY: the caller vouches for the text and its length.
            text: unsafe { copy_foreign(utterance.text, utterance.text_length) },
            voice,
            settings: PlaybackSettings {
                rate: utterance.rate,
                volume: utterance.volume,
            },
        });
        true
    });
    is_taken.unwrap_or(false)
}

/// Fetches the start of a text that will be spoken later. Only its text and voice count.
///
/// # Safety
/// As for [`split_speaker_speak`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_preload(speaker: &SpeakerHandle, utterance: &UtteranceView) {
    caught("preloading", || {
        if let Some(voice) = voice_of(utterance) {
            // SAFETY: the caller vouches for the text and its length.
            let text = unsafe { copy_foreign(utterance.text, utterance.text_length) };
            speaker.speaker.preload(text, voice);
        }
    });
}

/// Has the voices of `profile` read from the service with the number `service`, unless they are known
/// or being read. Returns at once; the voices listener is told when they are there. Only when the
/// user switched the service on.
///
/// # Safety
/// `speaker` must come from [`split_speaker_new`] and not be freed yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_read_voices(
    speaker: &SpeakerHandle,
    service: i32,
    profile: ProfileId,
) {
    caught("reading voices", || {
        if let Some(service) = service_numbered(service) {
            speaker.voice_lists.read(service, profile);
        }
    });
}

/// Has the voices of `profile` read once more from the service with the number `service`, which lists
/// them by language, those for `language` with them. Nothing happens for a language it was asked for
/// before, or for what is none. Otherwise as [`split_speaker_read_voices`].
///
/// # Safety
/// As for [`split_speaker_read_voices`], and `language` must be null or hold `language_length`
/// UTF-16 units.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_read_voices_in(
    speaker: &SpeakerHandle,
    service: i32,
    profile: ProfileId,
    language: *const u16,
    language_length: usize,
) {
    caught("reading voices for a language", || {
        // SAFETY: the caller vouches for the length.
        let language = unsafe { copy_wide(language, language_length) };
        let language = language.to_str().and_then(LanguageCode::of_tag);
        if let (Some(service), Some(language)) = (service_numbered(service), language) {
            speaker.voice_lists.read_in(service, profile, language);
        }
    });
}

/// Forgets every service's voices of `profile`, which is going away.
///
/// # Safety
/// As for [`split_speaker_read_voices`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_forget_voices(speaker: &SpeakerHandle, profile: ProfileId) {
    caught("forgetting voices", || speaker.voice_lists.forget(profile));
}

/// Has the service asked again for the voices of `profile` when they are read next: its user is about
/// to sign in, or to become somebody else.
///
/// # Safety
/// As for [`split_speaker_read_voices`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_forget_account(
    speaker: &SpeakerHandle,
    service: i32,
    profile: ProfileId,
) {
    caught("forgetting an account's voices", || {
        if let Some(service) = service_numbered(service) {
            speaker.voice_lists.forget_account(service, profile);
        }
    });
}

/// Ends what is being read from the service and forgets its lists. The file that keeps the last one
/// stays until [`split_remove_voices`]. Not from the voices listener.
///
/// # Safety
/// As for [`split_speaker_read_voices`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_end_voices(speaker: &SpeakerHandle, service: i32) {
    caught("ending voices", || {
        if let Some(service) = service_numbered(service) {
            speaker.voice_lists.end(service);
        }
    });
}

/// Gives `take` the entries of the service's voices for `profile`, as the array of a JavaScript
/// table in plain ASCII: an empty one as long as none is known.
///
/// # Safety
/// As for [`split_speaker_read_voices`], and `take` must keep to what [`TakeText`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_voice_table(
    speaker: &SpeakerHandle,
    service: i32,
    profile: ProfileId,
    take: TakeText,
    context: *mut c_void,
) {
    caught("listing voices", || {
        let Some(service) = service_numbered(service) else {
            return;
        };
        let table = speaker.voice_lists.table_of(service, profile);
        // SAFETY: the caller vouches for `take` and its context.
        unsafe { take(context, table.as_ptr(), table.len()) };
    });
}

/// Has Microsoft's servers asked what they say of the voices in Edge's own list, unless that is known
/// or being read. Returns at once; the listener for it is told when there is more. Only when the user
/// switched a service on: without one the voice box is Edge's own.
///
/// # Safety
/// `speaker` must come from [`split_speaker_new`] and not be freed yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_read_edge_voices(speaker: &SpeakerHandle) {
    caught("reading Edge's voices", || speaker.edge_voices.read());
}

/// Gives `take` what is known of the voices in Edge's own list, by their names there, as an object
/// literal of a script in plain ASCII.
///
/// # Safety
/// As for [`split_speaker_read_edge_voices`], and `take` must keep to what [`TakeText`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_edge_voice_details(
    speaker: &SpeakerHandle,
    take: TakeText,
    context: *mut c_void,
) {
    caught("describing Edge's voices", || {
        let literal = speaker.edge_voices.literal();
        // SAFETY: the caller vouches for `take` and its context.
        unsafe { take(context, literal.as_ptr(), literal.len()) };
    });
}

/// Gives `take` the playback device that speech goes to, by the id Edge knows it by.
///
/// # Safety
/// `speaker` must come from [`split_speaker_new`] and not be freed yet, and `take` must keep to what
/// [`TakeText`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_audio_output(
    speaker: &SpeakerHandle,
    take: TakeText,
    context: *mut c_void,
) {
    caught("finding the audio output", || {
        let list = speaker.outputs.list();
        let id = list.in_use().id();
        // SAFETY: the caller vouches for `take` and its context.
        unsafe { take(context, id.as_ptr(), id.len()) };
    });
}

/// Gives `take` the playback devices there are and the one speech goes to, as a literal of the voice
/// box's script in plain ASCII.
///
/// # Safety
/// As for [`split_audio_output`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_audio_output_list(
    speaker: &SpeakerHandle,
    take: TakeText,
    context: *mut c_void,
) {
    caught("listing the audio outputs", || {
        if let Some(literal) = speaker.outputs.list().to_literal() {
            // SAFETY: the caller vouches for `take` and its context.
            unsafe { take(context, literal.as_ptr(), literal.len()) };
        }
    });
}

/// Has speech go to the playback device `id` names from now on, that of the services at once. Whether
/// it names one and is kept for the next time.
///
/// # Safety
/// `speaker` must come from [`split_speaker_new`] and not be freed yet, and `id` must be null or hold
/// `id_length` UTF-16 units.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_choose_audio_output(
    speaker: &SpeakerHandle,
    id: *const u16,
    id_length: usize,
) -> bool {
    caught("choosing the audio output", || {
        // SAFETY: the caller vouches for the length.
        let id = unsafe { copy_wide(id, id_length) };
        let output = id.to_str().and_then(AudioOutput::named);
        output.is_some_and(|output| speaker.outputs.choose(output))
    })
    .unwrap_or(false)
}

/// Has what the `ISpVoice` at `voice` says from now on heard from the playback device `id` names.
/// Whether it will.
///
/// # Safety
/// `voice` must be null or an `ISpVoice` that this thread may use, and `id` must hold `id_length`
/// bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_set_windows_voice_output(
    voice: *mut c_void,
    id: *const u8,
    id_length: usize,
) -> bool {
    caught("choosing the output of Windows' voices", || {
        // SAFETY: the caller vouches for the length.
        let id = unsafe { copy_foreign(id, id_length) };
        let output = str::from_utf8(&id).ok().and_then(AudioOutput::named);
        // SAFETY: the caller vouches for the voice.
        output.is_some_and(|output| unsafe { windows_voice::speak_to(voice, &output) }.is_ok())
    })
    .unwrap_or(false)
}

/// Deletes the last list of the service's voices from `folder`. A speaker that may still write it has
/// to be through with [`split_speaker_end_voices`] first.
///
/// # Safety
/// `folder` must be null or hold `folder_length` UTF-16 units.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_remove_voices(
    folder: *const u16,
    folder_length: usize,
    service: i32,
) {
    caught("deleting voices", || {
        // SAFETY: the caller vouches for the folder's length.
        let folder = unsafe { copy_path(folder, folder_length) };
        if let Some(service) = service_numbered(service) {
            voice_lists::remove_kept(&folder, service);
        }
    });
}

/// Gives `take` the voice last picked, as kept in `folder`, as a literal of the reader's script;
/// nothing is given when none was picked.
///
/// # Safety
/// `folder` must be null or hold `folder_length` UTF-16 units, and `take` must keep to what
/// [`TakeText`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_kept_voice(
    folder: *const u16,
    folder_length: usize,
    take: TakeText,
    context: *mut c_void,
) {
    caught("reading the picked voice", || {
        // SAFETY: the caller vouches for the folder's length.
        let folder = unsafe { copy_path(folder, folder_length) };
        let Some(literal) = voice_choice::kept_in(&folder).and_then(|kept| kept.to_literal())
        else {
            return;
        };
        // SAFETY: the caller vouches for `take` and its context.
        unsafe { take(context, literal.as_ptr(), literal.len()) };
    });
}

/// How much higher than Edge makes it a voice box is likely to be, before its script tells: by the
/// voice last picked, as kept in `folder`, and the services whose voices are `offered`, by their
/// numbers.
///
/// # Safety
/// `folder` must be null or hold `folder_length` UTF-16 units, and `offered` be null or hold
/// `offered_count` numbers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_likely_voice_box_growth(
    folder: *const u16,
    folder_length: usize,
    offered: *const i32,
    offered_count: usize,
    has_output_list: bool,
) -> i32 {
    caught("guessing the height of a voice box", || {
        // SAFETY: the caller vouches for the folder's length.
        let folder = unsafe { copy_path(folder, folder_length) };
        // SAFETY: the caller vouches for the count.
        let offered = unsafe { copy_foreign(offered, offered_count) };
        let offered: Vec<_> = offered.into_iter().filter_map(service_numbered).collect();
        let kept = voice_choice::kept_in(&folder).and_then(|kept| kept.voice.service());
        BoxLayout::likely(kept, &offered, has_output_list).growth()
    })
    .unwrap_or_default()
}

/// How much higher than Edge makes it a voice box is, as its script `told`. `take` is given the
/// box's name; nothing when it tells of no box.
///
/// # Safety
/// `told` must be null or hold `told_length` bytes, and `take` must keep to what [`TakeText`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_told_voice_box_growth(
    told: *const u8,
    told_length: usize,
    take: TakeText,
    context: *mut c_void,
) -> i32 {
    caught("reading the height of a voice box", || {
        // SAFETY: the caller vouches for the length.
        let told = unsafe { copy_foreign(told, told_length) };
        let Some(told) = str::from_utf8(&told).ok().and_then(ToldLayout::from_text) else {
            return 0;
        };
        // SAFETY: the caller vouches for `take` and its context.
        unsafe { take(context, told.box_name.as_ptr(), told.box_name.len()) };
        told.layout.growth()
    })
    .unwrap_or_default()
}

/// Whether the service may be asked with the user's sign-in, as kept in `folder`. When that can't be
/// told, it may not.
///
/// # Safety
/// `folder` must be null or hold `folder_length` UTF-16 units.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_is_account_connected(
    folder: *const u16,
    folder_length: usize,
    service: i32,
) -> bool {
    caught("telling whether an account is connected", || {
        // SAFETY: the caller vouches for the folder's length.
        let folder = unsafe { copy_path(folder, folder_length) };
        service_numbered(service).is_some_and(|service| {
            disconnected_accounts::use_kept_in(&folder, service) == AccountUse::Connected
        })
    })
    .unwrap_or(false)
}

/// Keeps in `folder` whether the service may be asked with the user's sign-in. Whether it is kept.
///
/// # Safety
/// `folder` must be null or hold `folder_length` UTF-16 units.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_set_account_connected(
    folder: *const u16,
    folder_length: usize,
    service: i32,
    is_connected: bool,
) -> bool {
    let wanted = if is_connected {
        AccountUse::Connected
    } else {
        AccountUse::Disconnected
    };
    caught("keeping whether an account is connected", || {
        // SAFETY: the caller vouches for the folder's length.
        let folder = unsafe { copy_path(folder, folder_length) };
        service_numbered(service)
            .is_some_and(|service| disconnected_accounts::keep_use_in(&folder, service, wanted))
    })
    .unwrap_or(false)
}

/// Keeps in `folder` the pick that a reader's script told. Whether it was one and is kept.
///
/// # Safety
/// `folder` and `told` must each be null or hold as many UTF-16 units as their length says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_keep_voice(
    folder: *const u16,
    folder_length: usize,
    told: *const u16,
    told_length: usize,
) -> bool {
    caught("keeping the picked voice", || {
        // SAFETY: the caller vouches for both lengths.
        let folder = unsafe { copy_path(folder, folder_length) };
        // SAFETY: as above.
        let told = unsafe { copy_wide(told, told_length) };
        told.to_str()
            .is_some_and(|told| voice_choice::keep_in(&folder, told))
    })
    .unwrap_or(false)
}

/// After it returns, no report about what was being said comes any more.
///
/// # Safety
/// `speaker` must come from [`split_speaker_new`] and not be freed yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_stop(speaker: &SpeakerHandle) {
    caught("stopping", || speaker.speaker.stop());
}

/// Silences what is being said and keeps the place.
///
/// # Safety
/// As for [`split_speaker_stop`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_pause(speaker: &SpeakerHandle) {
    caught("pausing", || speaker.speaker.pause());
}

/// Goes on from where it was paused.
///
/// # Safety
/// As for [`split_speaker_stop`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_resume(speaker: &SpeakerHandle) {
    caught("resuming", || speaker.speaker.resume());
}

/// Silences the speaker and waits for its threads. Null does nothing.
///
/// # Safety
/// `speaker` must come from [`split_speaker_new`] and is gone afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_free(speaker: Option<Box<SpeakerHandle>>) {
    caught("ending", move || drop(speaker));
}

/// None when `work` panicked. The panic's own words may quote a text, so they aren't logged.
fn caught<Outcome>(doing: &str, work: impl FnOnce() -> Outcome) -> Option<Outcome> {
    let outcome = catch_unwind(AssertUnwindSafe(work)).ok();
    if outcome.is_none() {
        log::write(format_args!("[voices] the speaker failed at {doing}"));
    }
    outcome
}

/// The service C++ means by `number`.
fn service_numbered(number: i32) -> Option<Service> {
    let mut services = Service::ALL.into_iter();
    services.find(|service| *service as i32 == number)
}

fn voice_of(utterance: &UtteranceView) -> Option<OnlineVoice> {
    let service = service_numbered(utterance.service)?;
    // SAFETY: C++ vouched for the text and its length when it made the view.
    let id = unsafe { copy_foreign(utterance.voice, utterance.voice_length) };
    OnlineVoice::named(service, str::from_utf8(&id).ok()?, utterance.profile)
}

/// # Safety
/// `units` must be null or hold `length` UTF-16 units.
unsafe fn copy_wide(units: *const u16, length: usize) -> OsString {
    // SAFETY: the caller vouches for it.
    let units = unsafe { copy_foreign(units, length) };
    OsString::from_wide(&units)
}

/// # Safety
/// As for [`copy_wide`].
unsafe fn copy_path(path: *const u16, length: usize) -> PathBuf {
    // SAFETY: the caller vouches for it.
    PathBuf::from(unsafe { copy_wide(path, length) })
}

#[cfg(test)]
mod tests {
    use split_core::edge_voices::NO_DETAILS;
    use split_core::voice_lists::NO_VOICES;

    use super::*;
    use split_core::service_page::script_request::ScriptRequest;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{null, null_mut};
    use std::slice;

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
    unsafe extern "C" fn ignore_voices(_context: *mut c_void, _profile: ProfileId) {}
    unsafe extern "C" fn ignore_change(_context: *mut c_void) {}
    unsafe extern "C" fn refuse(_pages: *mut c_void, _: *const ScriptRequest) -> bool {
        false
    }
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
        let parts = SpeakerParts {
            listener: ignore_report,
            context: null_mut(),
            ask_page: refuse,
            pages: null_mut(),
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
            for service in Service::ALL {
                split_speaker_forget_account(handle, service as i32, PROFILE);
            }
            split_speaker_forget_voices(handle, PROFILE);
            split_speaker_free(speaker);
            split_speaker_free(None);
        }
    }
}
