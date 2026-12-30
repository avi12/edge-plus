//! What the DLL's C++ gives a new speaker: the functions it is called back through, and what they
//! are called with. Laid out as C++ reads it.

use std::ffi::c_void;

use super::utterance::SpeechReport;
use crate::service_page::script_request::ScriptRequest;
use crate::voice_lists::VoicesNews;

/// Takes a report, good during the call, on the speaker's own thread. It has to return soon, must
/// not throw, and must not free the speaker.
pub type SpeechListener = unsafe extern "C" fn(context: *mut c_void, report: *const SpeechReport);

/// Told of the voices of some profile, on a thread of the voice lists' own or the speaker's. It has to
/// return soon and must not throw, wait for another thread, or free the speaker.
pub type VoicesListener = unsafe extern "C" fn(context: *mut c_void, news: VoicesNews);

/// Told on a thread of its own that more is known of the voices in Edge's own list. The same holds
/// for it.
pub type EdgeVoicesListener = unsafe extern "C" fn(context: *mut c_void);

/// Told on a thread of its own that the list of the playback devices is known, or is another one now.
/// The same holds for it.
pub type OutputsListener = unsafe extern "C" fn(context: *mut c_void);

/// Has C++ run a script. Called from any thread; copies the script and never waits. False when no
/// answer will come.
pub type AskPage = unsafe extern "C" fn(asked: *mut c_void, request: *const ScriptRequest) -> bool;

/// What C++ gives a new speaker. Every pointer and function stays good, from any thread, until it
/// is freed.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct SpeakerParts {
    /// Told how what is being said goes.
    pub listener: SpeechListener,
    /// What `listener` is called with.
    pub context: *mut c_void,
    /// Has a script run in a page.
    pub ask_page: AskPage,
    /// What `ask_page` is called with.
    pub pages: *mut c_void,
    /// Told what became of the voices of a profile.
    pub voices_listener: VoicesListener,
    /// What `voices_listener` is called with.
    pub voices_context: *mut c_void,
    /// Told that more is known of Edge's own voices.
    pub edge_voices_listener: EdgeVoicesListener,
    /// What `edge_voices_listener` is called with.
    pub edge_voices_context: *mut c_void,
    /// Told that the list of the playback devices changed.
    pub outputs_listener: OutputsListener,
    /// What `outputs_listener` is called with.
    pub outputs_context: *mut c_void,
    /// ASCII: the version of Edge whose voices are asked for.
    pub edge_version: *const u8,
    /// How many characters it has.
    pub edge_version_length: usize,
    /// UTF-16: Edge+'s data folder, which keeps the last list of each service's voices
    /// ([`voices_file_name`](crate::online_voices::Service::voices_file_name)) and the choice of a
    /// playback device ([`OUTPUT_FILE_NAME`](crate::audio::audio_output::OUTPUT_FILE_NAME)).
    pub data_folder: *const u16,
    /// How many units it has.
    pub data_folder_length: usize,
}
