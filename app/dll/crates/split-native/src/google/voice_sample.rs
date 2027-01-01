//! What a voice of Google's sounds like, for what Google doesn't say of it. The text is Edge+'s own,
//! never one of the user's.

use split_core::google::voices::GoogleVoiceId;
use split_core::google::words::TextRange;
use split_core::speech::SpokenWord;
use split_core::speech::backend::{SpeechDecoder, SpeechSink};
use split_core::stop::StopToken;
use split_core::voice_lists::SpokenSample;

use super::client::{SpeechRequest, SynthesisResult, synthesize};
use crate::audio::decoding::mp3_decoder::Mp3Decoder;

/// `text` as `voice` says it. Blocks until it is said. None when it can't be, or not to its end.
pub(crate) fn speech_of(
    voice: GoogleVoiceId,
    text: &str,
    stop: &StopToken,
) -> Option<SpokenSample> {
    let text: Vec<u16> = text.encode_utf16().collect();
    let request = SpeechRequest { text: &text, voice };
    let mut sample = Sample {
        decoder: Mp3Decoder::create()?,
        spoken: SpokenSample::default(),
        is_whole: true,
    };
    let result = synthesize(&request, &mut sample, stop);
    let is_whole = result == SynthesisResult::Finished
        && sample.is_whole
        && sample.decoder.finish(&mut sample.spoken.sound);
    is_whole.then_some(sample.spoken)
}

struct Sample {
    decoder: Mp3Decoder,
    spoken: SpokenSample,
    /// Whether everything so far could be decoded.
    is_whole: bool,
}

impl SpeechSink for Sample {
    fn add_audio(&mut self, sound: &[u8]) {
        self.is_whole &= self.decoder.decode(sound, &mut self.spoken.sound);
    }

    fn add_gender(&mut self, gender: &str) {
        self.spoken.gender = Some(gender.to_owned());
    }

    fn add_word(&mut self, _word: SpokenWord) {}

    fn add_untimed_words(&mut self, _words: &[TextRange]) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use split_core::speech::accent::{ACCENT_TEXT, english_of_speech};
    use split_core::stop::StopSource;
    use split_core::voice_lists::EnglishLocale;

    #[test]
    #[ignore = "asks Google"]
    fn the_accent_of_googles_voices_is_heard() {
        let stop = StopSource::new().token();
        for (id, english) in [
            ("E22", EnglishLocale::Britain),
            ("capella", EnglishLocale::Britain),
            ("E20", EnglishLocale::UnitedStates),
            ("E5", EnglishLocale::UnitedStates),
            ("nova", EnglishLocale::UnitedStates),
            // An American whose sound lies between the two.
            ("orbit", EnglishLocale::Unstated),
        ] {
            let voice = GoogleVoiceId::new(id).unwrap();
            let speech = speech_of(voice, ACCENT_TEXT, &stop).unwrap();
            assert_eq!(english_of_speech(&speech.sound), english, "{id}");
            assert!(speech.gender.is_some(), "{id}");
        }
    }
}
