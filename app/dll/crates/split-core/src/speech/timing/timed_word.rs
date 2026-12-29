//! A word and where it is, in seconds and in frames.

use super::aligner::FoundWord;
use super::sound::{Sound, sounds_of};
use super::text_words::Break;
use crate::speech::spectrum::FRAMES_PER_SECOND;
use crate::speech::{SpeechSeconds, SpokenWord};

/// About how long a syllable lasts.
pub(super) const SYLLABLE_SECONDS: f64 = 0.2;
/// The models hear a word begin this much early after a pause, and within a phrase.
const LATE_AFTER_PAUSE_SECONDS: f64 = 0.012;
const LATE_IN_PHRASE_SECONDS: f64 = 0.033;

/// What is known of when a word is said before its sound was looked at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum KnownTime {
    /// The service's rough time.
    About(f64),
    /// Nothing: the service times words, but left this one out.
    LeftOut,
    /// Not before this, where the request it belongs to starts: the service times no words.
    NotBefore(f64),
}

/// A word of the text.
pub(super) struct TimedWord {
    pub(super) word: SpokenWord,
    pub(super) known: KnownTime,
    pub(super) gap: Break,
    pub(super) sounds: Vec<Sound>,
    pub(super) found: Option<FoundWord>,
}

impl TimedWord {
    pub(super) fn new(
        start: usize,
        length: usize,
        known: KnownTime,
        gap: Break,
        letters: &[u16],
    ) -> Self {
        Self {
            word: SpokenWord {
                start,
                length,
                seconds: SpeechSeconds(match known {
                    KnownTime::About(seconds) | KnownTime::NotBefore(seconds) => seconds,
                    KnownTime::LeftOut => 0.0,
                }),
            },
            known,
            gap,
            sounds: sounds_of(letters),
            found: None,
        }
    }

    /// The service's time.
    pub(super) fn rough_seconds(&self) -> Option<f64> {
        match self.known {
            KnownTime::About(seconds) => Some(seconds),
            KnownTime::LeftOut | KnownTime::NotBefore(_) => None,
        }
    }

    pub(super) fn is_untimed(&self) -> bool {
        matches!(self.known, KnownTime::NotBefore(_))
    }

    pub(super) fn place(&mut self, found: FoundWord) {
        let late = match self.gap {
            Break::None => LATE_IN_PHRASE_SECONDS,
            Break::Clause | Break::Sentence => LATE_AFTER_PAUSE_SECONDS,
        };
        self.word.seconds = SpeechSeconds(seconds_of(found.start) + late);
        self.found = Some(found);
    }
}

pub(super) fn seconds_of(frame: usize) -> f64 {
    u32::try_from(frame).map_or(f64::MAX, f64::from) / f64::from(FRAMES_PER_SECOND)
}

#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "std has no conversion; dropping the fraction is meant, and it saturates"
)]
pub(super) fn frame_at(seconds: f64) -> usize {
    (seconds * f64::from(FRAMES_PER_SECOND)) as usize
}

/// About how long a word of these sounds takes.
pub(super) fn spoken_seconds(sounds: &[Sound]) -> f64 {
    let vowel_count = sounds.iter().filter(|sound| sound.is_vowel()).count();
    let syllable_count = u32::try_from(vowel_count.max(1)).unwrap_or(u32::MAX);
    SYLLABLE_SECONDS * f64::from(syllable_count)
}
