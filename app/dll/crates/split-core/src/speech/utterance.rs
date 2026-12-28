//! What is asked of the speaker, and what it tells about it.

use crate::service_page::script_request::ProfileId;

/// The caller's name for an utterance; it comes back with every report.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UtteranceId(pub i32);

/// How an utterance sounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaybackSettings {
    /// Speed. 1 is normal; zero and less mean that nobody set it.
    pub rate: f64,
    /// From 0 to 1. Less than zero means that nobody set it.
    pub volume: f64,
}

/// What the listener is told about an utterance.
#[repr(i32)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SpeechEvent {
    /// The sound began.
    Start = 1,
    /// A word is being heard now.
    Word,
    /// All of it was heard.
    End,
    /// The service can't read it any further. What had arrived was still said.
    Error,
    /// This computer can't play it, or not any further.
    NoSound,
}

impl SpeechEvent {
    /// Each of them.
    pub const ALL: [Self; 5] = [
        Self::Start,
        Self::Word,
        Self::End,
        Self::Error,
        Self::NoSound,
    ];

    /// Whether nothing more comes after it.
    pub(super) fn is_last(self) -> bool {
        match self {
            Self::Start | Self::Word => false,
            Self::End | Self::Error | Self::NoSound => true,
        }
    }
}

/// A text to say.
#[derive(Clone, Debug, PartialEq)]
pub struct Utterance<V> {
    /// Comes back with every report.
    pub id: UtteranceId,
    /// The text, in UTF-16.
    pub text: Vec<u16>,
    /// Whose voice says it.
    pub voice: V,
    /// How it sounds.
    pub settings: PlaybackSettings,
}

/// One call of the listener. The DLL's C++ reads it as it is.
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SpeechReport {
    /// Which utterance it is about.
    pub utterance: UtteranceId,
    /// What happened to it.
    pub event: SpeechEvent,
    /// Where in the utterance's text, in UTF-16 units: a word's first one, the text's own length
    /// at the end, else 0.
    pub text_index: usize,
    /// How many units the word has; 0 with the other events.
    pub text_length: usize,
}

pub(super) type Listener = dyn Fn(&SpeechReport) + Send + Sync;

/// An [`Utterance`] as the DLL's C++ hands it over.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct UtteranceView {
    /// UTF-16; good during the call.
    pub text: *const u16,
    /// How many units it has.
    pub text_length: usize,
    /// Whose voice says it: the number of a [`Service`](crate::online_voices::Service).
    pub service: i32,
    /// UTF-8, good during the call: the id the service knows the voice by.
    pub voice: *const u8,
    /// How many bytes it has.
    pub voice_length: usize,
    /// Comes back with every report.
    pub utterance: i32,
    /// See [`PlaybackSettings::rate`].
    pub rate: f64,
    /// See [`PlaybackSettings::volume`].
    pub volume: f64,
    /// Whose Edge profile it is read in.
    pub profile: ProfileId,
}
