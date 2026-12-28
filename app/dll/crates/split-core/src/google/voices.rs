//! What Google's speech service has of a voice. Which voices there are only Gemini's own list says
//! ([`GoogleVoices`](super::voice_list::GoogleVoices)): none is written here.

use serde::{Deserialize, Serialize};

use super::text_chunks::MAX_CHUNK_LENGTH;
use crate::audio::sound_format::SoundFormat;
use crate::speech::voice::Voice;
use crate::voice_lists::service_voice_id::ServiceVoiceId;

/// Whose voice it sounds like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gender {
    /// A woman's.
    Female,
    /// A man's.
    Male,
}

impl Gender {
    /// The word the services name it by, as a list shows it.
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::Female => "Female",
            Self::Male => "Male",
        }
    }
}

/// What a voice can read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Languages {
    /// Every language the service knows.
    Any,
    /// The service swaps in another voice when the text is in another language.
    EnglishOnly,
}

/// The id Google's service knows a voice by, as its server names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub struct GoogleVoiceId(ServiceVoiceId);

impl GoogleVoiceId {
    /// None for what can't be an id.
    pub fn new(id: &str) -> Option<Self> {
        ServiceVoiceId::new(id).map(Self)
    }

    /// As the service writes it.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl Voice for GoogleVoiceId {
    fn sound_format(self) -> SoundFormat {
        SoundFormat::Mp3
    }

    fn longest_request(self) -> usize {
        MAX_CHUNK_LENGTH
    }
}

/// The speaker's tests need voices that are constants.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VoiceId {
    /// One voice.
    Nova,
    /// Another.
    Lyra,
}

#[cfg(test)]
impl Voice for VoiceId {
    fn sound_format(self) -> SoundFormat {
        SoundFormat::Mp3
    }

    fn longest_request(self) -> usize {
        MAX_CHUNK_LENGTH
    }
}
