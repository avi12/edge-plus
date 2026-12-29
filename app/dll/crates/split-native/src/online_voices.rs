//! A speaker with the voices of every service.

use std::sync::Arc;

use split_core::audio::sound_format::SoundFormat;
use split_core::online_voices::{OnlineVoice, Service};
use split_core::service_page::page::ServicePages;
use split_core::speech::backend::{SpeechBackend, SpeechSink};
use split_core::speech::utterance::PlaybackSettings;
use split_core::stop::StopToken;

use crate::audio::audio_outputs::AudioOutputs;
use crate::audio::decoding::sound_decoder::SoundDecoder;
use crate::audio::player::Player;
use crate::google::client::{SpeechRequest, SynthesisResult, synthesize};
use crate::service_page::speech_service::SpeechService;
use crate::voice_lists::AllVoiceLists;

/// A text goes to the owner of the voice it is read with, and to nobody else, so only a voice the
/// user picked may bring it here.
#[derive(Debug)]
pub struct OnlineBackend<Pages: ServicePages> {
    claude: SpeechService<Pages>,
    chatgpt: SpeechService<Pages>,
    outputs: Arc<AudioOutputs>,
}

impl<Pages: ServicePages> OnlineBackend<Pages> {
    /// Reaches each service that speaks through its site by what `pages_of` gives for it. Google's
    /// speech needs no page: it is asked for directly. All of it plays to what is chosen of `outputs`.
    /// `voice_lists` lose the voices of an account that is signed out.
    pub fn new(
        pages_of: impl Fn(Service) -> Pages,
        outputs: Arc<AudioOutputs>,
        voice_lists: &Arc<AllVoiceLists<Pages>>,
    ) -> Self {
        let speaking =
            |service| SpeechService::new(service, pages_of(service), Arc::clone(voice_lists));
        Self {
            claude: speaking(Service::Claude),
            chatgpt: speaking(Service::Chatgpt),
            outputs,
        }
    }
}

impl<Pages: ServicePages> SpeechBackend for OnlineBackend<Pages> {
    type Voice = OnlineVoice;
    type Player = Player;
    type Decoder = SoundDecoder;

    fn fetch(
        &self,
        text: &[u16],
        voice: OnlineVoice,
        sink: &mut dyn SpeechSink,
        stop: &StopToken,
    ) -> bool {
        match voice {
            OnlineVoice::Google(voice) => {
                synthesize(&SpeechRequest { text, voice }, sink, stop) == SynthesisResult::Finished
            }
            OnlineVoice::Claude(voice) => self.claude.fetch(text, voice, sink, stop),
            OnlineVoice::Chatgpt(voice) => self.chatgpt.fetch(text, voice, sink, stop),
        }
    }

    fn create_player(&self, settings: &PlaybackSettings, format: SoundFormat) -> Option<Player> {
        Player::create(settings, format, Arc::clone(&self.outputs))
    }

    fn create_decoder(&self, format: SoundFormat) -> Option<SoundDecoder> {
        SoundDecoder::create(format)
    }
}

#[cfg(test)]
mod tests;
