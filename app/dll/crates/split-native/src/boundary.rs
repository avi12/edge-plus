//! The C functions the DLL's C++ calls. Their C++ side is `src/voices/edge/engine/speech_engine.g.h`,
//! which the build script writes.
//!
//! A panic must not unwind into C++, so each of them ends in a line of the log instead.

pub mod outputs;
pub mod profile_voices;
pub mod speaking;
pub mod voice_box;

use std::ffi::{OsString, c_void};
use std::os::windows::ffi::OsStringExt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;

use split_core::online_voices::Service;
use split_core::service_network::boundary::NetworkEventView;
use split_core::service_network::edge_network::ServiceNetwork;
use split_core::service_network::exchange::Arrivals;
use split_core::speech::speaker::Speaker;
use split_core::speech::speaker_parts::SpeakerParts;
use split_core::speech::utterance::SpeechReport;
use split_core::voice_lists::VoicesNews;

use crate::audio::audio_outputs::AudioOutputs;
use crate::audio::output_watch::OutputWatch;
use crate::edge_voices::EdgeVoiceDetails;
use crate::foreign_memory::copy_foreign;
use crate::log::{self, LogCallback};
use crate::online_voices::OnlineBackend;
use crate::service_network::edge_calls::{EdgeCalls, read_event};
use crate::voice_lists::AllVoiceLists;

/// What C++ holds of a speaker.
#[derive(Debug)]
pub struct SpeakerHandle {
    /// Before the lists it shares: they are this handle's alone once its threads are gone.
    speaker: Speaker<OnlineBackend>,
    voice_lists: Arc<AllVoiceLists>,
    edge_voices: EdgeVoiceDetails,
    outputs: Arc<AudioOutputs>,
    _output_watch: OutputWatch,
    arrivals: Arrivals,
    /// After the threads that ask through it: the accounts it remembers are wiped with it.
    network: ServiceNetwork,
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
    // SAFETY: the caller vouches for the functions and their context, and that they are there.
    let calls = unsafe { EdgeCalls::new(*parts.network) };
    let arrivals = Arrivals::default();
    let network = ServiceNetwork::new(calls, arrivals.clone());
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
    let tell_of_voices = move |news: VoicesNews, service: Service| {
        // SAFETY: the caller vouched for both.
        unsafe { voices_listener(voices_context.pointer(), news, service) };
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
    let voice_lists = Arc::new(AllVoiceLists::new(&network, &data_folder, tell_of_voices));
    let backend = OnlineBackend::new(&network, Arc::clone(&outputs), &voice_lists);
    let speaker = caught("starting", move || Speaker::new(tell, backend).ok()).flatten()?;
    Some(Box::new(SpeakerHandle {
        speaker,
        voice_lists,
        edge_voices,
        outputs,
        _output_watch: output_watch,
        arrivals,
        network,
    }))
}

/// Hands over what happened to a request, a connection or a question that a function of
/// [`SpeakerParts::network`] took. Returns at once.
///
/// # Safety
/// `speaker` must come from [`split_speaker_new`] and not be freed yet, and `event` must hold bytes of
/// its length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn split_speaker_take_network_event(
    speaker: &SpeakerHandle,
    event: &NetworkEventView,
) {
    caught("reading", || {
        // SAFETY: the caller vouches for the bytes and their length.
        speaker
            .arrivals
            .take(event.id, unsafe { read_event(event) });
    });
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
mod tests;
