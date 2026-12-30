//! What Claude's read-aloud has of a voice. Which voices there are
//! [`ClaudeVoices`](super::voice_list::ClaudeVoices) says. The service says any text in some voice
//! when it doesn't know the one asked for.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::{PATIENCE_AT_FIRST, speech_stream};
use crate::audio::opus_packets::frame_packet;
use crate::audio::sound_format::SoundFormat;
use crate::service_network::edge_network::ProfileNetwork;
use crate::service_network::exchange::patience::Patience;
use crate::service_network::failure::ServiceFailure;
use crate::service_network::speech::{ServiceVoice, SoundFraming, TakeSound};
use crate::speech::voice::Voice;
use crate::voice_lists::service_voice_id::ServiceVoiceId;

/// claude.ai cuts its own texts here.
const LONGEST_REQUEST: usize = 800;

/// The id Claude's service knows a voice by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub struct ClaudeVoiceId(ServiceVoiceId);

impl ClaudeVoiceId {
    /// None for what can't be an id.
    pub fn new(id: &str) -> Option<Self> {
        ServiceVoiceId::new(id).map(Self)
    }

    /// As the service writes it.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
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

impl ServiceVoice for ClaudeVoiceId {
    const PATIENCE_AT_FIRST: Duration = PATIENCE_AT_FIRST;
    type Framing = OpusFraming;

    fn say(
        self,
        text: &str,
        network: &ProfileNetwork,
        patience: Patience<'_>,
        take: &mut TakeSound<'_>,
    ) -> Result<(), ServiceFailure> {
        speech_stream::say(text, self, network, patience, take)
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
