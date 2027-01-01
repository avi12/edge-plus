//! What a speaker needs from outside: speech for a text, and something to play it with. A
//! service and Windows in Edge, fakes in the tests.

use super::utterance::PlaybackSettings;
use super::voice::Voice;
use super::{SpeechSeconds, SpokenWord};
use crate::audio::sound_format::SoundFormat;
use crate::google::words::TextRange;
use crate::stop::StopToken;

/// Takes the speech of a text as it arrives, on the thread that asked for it.
pub trait SpeechSink {
    /// Sound in the voice's [`SoundFormat`], split anywhere.
    fn add_audio(&mut self, sound: &[u8]);
    /// The next word of the text.
    fn add_word(&mut self, word: SpokenWord);
    /// All words of the text, from a service that doesn't say when it says them. They come before
    /// the sound.
    fn add_untimed_words(&mut self, words: &[TextRange]);
    /// The service's word for the gender of the voice, from one that says it with the sound.
    fn add_gender(&mut self, _gender: &str) {}
}

/// Plays one recording while it is still arriving. Dropping it silences it and waits for its thread.
pub trait SpeechPlayer: Send + Sync + 'static {
    /// More of the recording, split anywhere.
    fn append(&self, sound: &[u8]);
    /// Nothing more will be appended.
    fn finish_appending(&self);
    /// Silent at once; the place is kept.
    fn pause(&self);
    /// Goes on from where it was paused.
    fn resume(&self);
    /// How much of the speech was heard so far.
    fn position(&self) -> SpeechSeconds;
    /// Blocks until all of it was heard (true), or until it can't be: a stop request, a recording
    /// that can't be decoded, no playback device left.
    fn wait_for_end(&self, stop: &StopToken) -> bool;
}

/// Where speech comes from and what plays it.
pub trait SpeechBackend: Send + Sync + 'static {
    /// Who speaks. That it is a type keeps a text from every service but the picked voice's.
    type Voice: Voice;
    /// What plays the speech.
    type Player: SpeechPlayer;
    /// Decodes a recording ahead of its playing, so that its words can be placed.
    type Decoder: SpeechDecoder;

    /// Blocks until all of `text` (UTF-16) was handed to `sink`; false when it couldn't be.
    fn fetch(
        &self,
        text: &[u16],
        voice: Self::Voice,
        sink: &mut dyn SpeechSink,
        stop: &StopToken,
    ) -> bool;
    /// None when this computer can't play.
    fn create_player(
        &self,
        settings: &PlaybackSettings,
        format: SoundFormat,
    ) -> Option<Self::Player>;
    /// None when this computer has no decoder for it.
    fn create_decoder(&self, format: SoundFormat) -> Option<Self::Decoder>;
}

/// Turns a recording into samples, 24 kHz mono, from -1 to 1. Stays on the thread that made it.
pub trait SpeechDecoder {
    /// Adds the samples of `sound`, split anywhere, to `speech`. False when it can't be decoded.
    fn decode(&mut self, sound: &[u8], speech: &mut Vec<f32>) -> bool;
    /// Adds what the decoder still holds back. False when that fails.
    fn finish(&mut self, speech: &mut Vec<f32>) -> bool;
}
