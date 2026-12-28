//! The decoder for each way a recording comes.

use split_core::audio::sound_format::SoundFormat;
use split_core::speech::backend::SpeechDecoder;

use super::mp3_decoder::Mp3Decoder;
use super::opus_decoder::OpusDecoder;

/// Decodes one recording. Any thread can make one, and it stays there.
#[derive(Debug)]
pub enum SoundDecoder {
    /// Of an MP3.
    Mp3(Mp3Decoder),
    /// Of Opus packets.
    Opus(OpusDecoder),
}

impl SoundDecoder {
    /// None on a computer without it.
    pub fn create(format: SoundFormat) -> Option<Self> {
        match format {
            SoundFormat::Mp3 | SoundFormat::Mp3OfAnyBitRate => Mp3Decoder::create().map(Self::Mp3),
            SoundFormat::OpusPackets => OpusDecoder::create().map(Self::Opus),
        }
    }
}

impl SpeechDecoder for SoundDecoder {
    fn decode(&mut self, sound: &[u8], speech: &mut Vec<f32>) -> bool {
        match self {
            Self::Mp3(decoder) => decoder.decode(sound, speech),
            Self::Opus(decoder) => decoder.decode(sound, speech),
        }
    }

    fn finish(&mut self, speech: &mut Vec<f32>) -> bool {
        match self {
            Self::Mp3(decoder) => decoder.finish(speech),
            Self::Opus(decoder) => decoder.finish(speech),
        }
    }
}
