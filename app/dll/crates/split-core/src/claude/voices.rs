//! The voices of Claude's read-aloud. The service has no list of them, and says any text in some voice
//! when it doesn't know the one asked for.

use super::PAGE_SCRIPT;
use crate::audio::opus_packets::frame_packet;
use crate::audio::sound_format::SoundFormat;
use crate::google::voices::{Gender, Languages};
use crate::online_voices::Service;
use crate::service_page::failure::ServiceFailure;
use crate::service_page::messages::PageScript;
use crate::service_page::speech::{PageVoice, SoundFraming};
use crate::speech::voice::Voice;
use crate::voice_lists::{EnglishLocale, TableEntry};

/// claude.ai cuts its own texts here.
const LONGEST_REQUEST: usize = 800;

/// Names a voice of [`CLAUDE_VOICES`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[expect(missing_docs, reason = "each is the voice's own name")]
pub enum ClaudeVoiceId {
    Buttery,
    Airy,
    Mellow,
    Glassy,
    Rounded,
}

impl ClaudeVoiceId {
    /// None for an id that is no voice's: the service would read with some other.
    pub fn from_server_id(id: &str) -> Option<Self> {
        let mut voices = CLAUDE_VOICES.iter().map(|listed| listed.id);
        voices.find(|voice| voice.server_id() == id)
    }

    /// The id the service knows the voice by.
    pub const fn server_id(self) -> &'static str {
        match self {
            Self::Buttery => "buttery",
            Self::Airy => "airy",
            Self::Mellow => "mellow",
            Self::Glassy => "glassy",
            Self::Rounded => "rounded",
        }
    }

    /// What claude.ai shows.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Buttery => "Buttery",
            Self::Airy => "Airy",
            Self::Mellow => "Mellow",
            Self::Glassy => "Glassy",
            Self::Rounded => "Rounded",
        }
    }
}

impl Voice for ClaudeVoiceId {
    fn sound_format(self) -> SoundFormat {
        SoundFormat::OpusPackets
    }

    fn longest_request(self) -> usize {
        LONGEST_REQUEST
    }
}

impl PageVoice for ClaudeVoiceId {
    const SCRIPT: &'static PageScript = &PAGE_SCRIPT;
    type Framing = OpusFraming;

    fn requested_id(self) -> Option<String> {
        Some(self.server_id().to_owned())
    }
}

/// Each piece is a packet of Opus.
#[derive(Debug, Default)]
pub struct OpusFraming;

impl SoundFraming for OpusFraming {
    const FAILURE_WITHOUT_SOUND: ServiceFailure = ServiceFailure::Silent;

    fn take(&mut self, piece: &[u8], ready: &mut Vec<u8>) -> Result<(), ServiceFailure> {
        frame_packet(piece, ready);
        Ok(())
    }
}

/// One voice.
#[derive(Clone, Copy, Debug)]
pub struct ClaudeVoice {
    /// Which one it is.
    pub id: ClaudeVoiceId,
    /// Whose voice it sounds like; none as long as nobody knows. A voice that takes its place can
    /// then only be of the same language.
    pub gender: Option<Gender>,
    /// What it can read.
    pub languages: Languages,
}

/// All of them, in the order they are listed.
pub const CLAUDE_VOICES: [ClaudeVoice; 5] = [
    of_unknown_gender(ClaudeVoiceId::Buttery),
    of_unknown_gender(ClaudeVoiceId::Airy),
    of_unknown_gender(ClaudeVoiceId::Mellow),
    of_unknown_gender(ClaudeVoiceId::Glassy),
    of_unknown_gender(ClaudeVoiceId::Rounded),
];

const fn of_unknown_gender(id: ClaudeVoiceId) -> ClaudeVoice {
    ClaudeVoice {
        id,
        gender: None,
        languages: Languages::Any,
    }
}

impl From<ClaudeVoice> for TableEntry {
    fn from(voice: ClaudeVoice) -> Self {
        Self::new(
            Service::Claude,
            voice.id.server_id(),
            voice.id.name().to_owned(),
        )
        .with_gender(voice.gender)
        .with_languages(EnglishLocale::default(), voice.languages == Languages::Any)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn each_name_and_id_is_one_voice() {
        let names: HashSet<_> = CLAUDE_VOICES.iter().map(|voice| voice.id.name()).collect();
        let ids: HashSet<_> = CLAUDE_VOICES
            .iter()
            .map(|voice| voice.id.server_id())
            .collect();
        assert_eq!(names.len(), CLAUDE_VOICES.len());
        assert_eq!(ids.len(), CLAUDE_VOICES.len());
    }
}
