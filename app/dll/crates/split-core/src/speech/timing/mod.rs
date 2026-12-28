//! When each word of a text is really said.
//!
//! Google doesn't time its words by the sound: it spreads those of a sentence evenly over it and
//! the pause before it, up to 0.9 s off, and leaves out about one word in twenty, mostly beside a
//! quotation mark. So the words are looked for in the sound itself, which arrives long before it is
//! heard, and the words left out are told too. Measured on 14 texts of 7 languages, none of which
//! the models were made from: Google's own times light the wrong word 59% of the time, holding
//! words back in silences 35%, this 8%. The words of a service that gives no times at all are found
//! by the sound alone: see `plan/untimed.rs`.

mod aligner;
mod plan;
mod sound;
mod sound_model;
mod spectrum;
#[cfg(test)]
mod tests;
mod text_words;
mod timed_word;

use std::time::Duration;

use super::recording::UntimedWord;
use super::{SpeechSeconds, SpokenWord};
use plan::Plan;
pub(super) use plan::TextEnd;
use sound::sounds_of;
use text_words::{Break, break_of, is_opening_sign, words_in};
use timed_word::{KnownTime, TimedWord};

/// A word is told this early rather than after another short sleep.
const EARLIEST: Duration = Duration::from_millis(5);
/// In seconds of speech.
const LONGEST_WAIT_FOR_SOUND: f64 = 1.0;

/// The words of one utterance and the places in its sound where they are said.
///
/// A word's place is final once enough of the sound and the words after it is known. One that is
/// due before that is told at the best guess so far and never again: no word is told twice and
/// none after a later one.
pub(super) struct Timing {
    text: Vec<u16>,
    rate: f64,
    plan: Plan,
    /// Up to where the text is in the plan, in UTF-16 units.
    text_end: usize,
    /// The place in the plan of the next word to tell.
    next: usize,
    /// What was known of the word added last.
    last_known: Option<KnownTime>,
}

impl Timing {
    /// For `text` heard at `rate` times normal speed.
    pub(super) fn new(text: &[u16], rate: f64) -> Self {
        Self {
            text: text.to_vec(),
            rate,
            plan: Plan::new(),
            text_end: 0,
            next: 0,
            last_known: None,
        }
    }

    /// The words that follow those added before, at the service's rough times.
    pub(super) fn add_words(&mut self, words: &[SpokenWord]) {
        for word in words {
            let range = word.start..word.start.saturating_add(word.length);
            if self.text.get(range).is_some_and(is_opening_sign) {
                continue;
            }
            for skipped in words_in(&self.text, self.text_end..word.start) {
                self.add_word(skipped.start, skipped.len(), KnownTime::LeftOut);
            }
            self.add_word(word.start, word.length, KnownTime::About(word.seconds.0));
        }
    }

    /// Words that the service gives no times for. All of the text that is asked for together comes
    /// at once.
    pub(super) fn add_untimed_words(&mut self, words: &[UntimedWord]) {
        for word in words {
            let known = KnownTime::NotBefore(word.not_before.0);
            for skipped in words_in(&self.text, self.text_end..word.place.start) {
                self.add_word(skipped.start, skipped.len(), known);
            }
            let length = word.place.end.saturating_sub(word.place.start);
            self.add_word(word.place.start, length, known);
        }
    }

    /// The decoded speech, 24 kHz mono, that follows what was added before.
    pub(super) fn add_speech(&mut self, speech: &[f32]) {
        self.plan.add_speech(speech);
    }

    /// No speech is added any more, though words may be: it is over, or it can't be decoded.
    pub(super) fn end_speech(&mut self) {
        self.plan.end_speech();
    }

    /// Nothing more arrives.
    pub(super) fn set_over(&mut self, end: TextEnd) {
        // A text that broke off has words left that nobody says.
        for word in words_in(&self.text, self.text_end..self.text.len()) {
            let sounds = sounds_of(self.text.get(word.clone()).unwrap_or_default());
            if !self.plan.has_sound_for(&sounds) {
                break;
            }
            self.add_word(word.start, word.len(), KnownTime::LeftOut);
        }
        self.plan.set_over(end);
    }

    /// The next word that the listener, `position` seconds into the speech, has reached.
    pub(super) fn take_due_word(&mut self, position: SpeechSeconds) -> Option<SpokenWord> {
        let word = self.next_word()?;
        if self.due_at(&word) > position.after(EARLIEST, self.rate) {
            return None;
        }
        self.next += 1;
        Some(word)
    }

    /// How long until the listener gets to the next word. None when only news can tell.
    pub(super) fn until_next(&mut self, position: SpeechSeconds) -> Option<Duration> {
        let word = self.next_word()?;
        let sleep = self.due_at(&word).listening_time_from(position, self.rate);
        Some(sleep.unwrap_or_default())
    }

    /// A place beyond the sound that has arrived is a guess, and nobody can be there yet. Unless the
    /// sound can't be decoded any more: then the word isn't held back for long.
    fn due_at(&self, word: &SpokenWord) -> SpeechSeconds {
        match self.plan.arrived_seconds() {
            Some(arrived) if word.seconds.0 > arrived => {
                SpeechSeconds(word.seconds.0.max(arrived + LONGEST_WAIT_FOR_SOUND))
            }
            _ => word.seconds,
        }
    }

    fn add_word(&mut self, start: usize, length: usize, known: KnownTime) {
        let end = start.saturating_add(length);
        let gap = self.text.get(self.text_end..start).unwrap_or_default();
        let letters = self.text.get(start..end).unwrap_or_default();
        // The speech of a request starts with a silence of its own.
        let is_request_start =
            matches!(known, KnownTime::NotBefore(_)) && self.last_known != Some(known);
        self.last_known = Some(known);
        let gap = if is_request_start {
            Break::Sentence
        } else {
            break_of(gap)
        };
        self.plan
            .add_word(TimedWord::new(start, length, known, gap, letters));
        self.text_end = self.text_end.max(end);
    }

    fn next_word(&mut self) -> Option<SpokenWord> {
        loop {
            let place = self.plan.place_of(self.next)?;
            if place.is_heard {
                return Some(place.word);
            }
            self.next += 1;
        }
    }
}
