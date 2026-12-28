//! Places words where the sound doesn't help.

use super::super::timed_word::{SYLLABLE_SECONDS, TimedWord};
use super::Plan;
use crate::speech::SpeechSeconds;

impl Plan {
    /// At the service's times. The words it left out are spread between their neighbours. The word
    /// before `first` has its place.
    pub(super) fn place_roughly(&mut self, first: usize, end: usize) {
        let placed = first.checked_sub(1).and_then(|index| self.words.get(index));
        let mut before = placed.map_or(0.0, |word| word.word.seconds.0);
        let next_seconds = self.rough_seconds_from(end);
        let count = end.saturating_sub(first);
        let mut left_out = Vec::new();
        for word in self.words.iter_mut().skip(first).take(count) {
            let Some(rough) = word.rough_seconds() else {
                left_out.push(word);
                continue;
            };
            let after = rough.max(before);
            spread(&mut left_out, before, after);
            word.word.seconds = SpeechSeconds(after);
            before = after;
        }
        let after = next_seconds.unwrap_or(before + SYLLABLE_SECONDS);
        spread(&mut left_out, before, after.max(before));
    }
}

/// Spreads `words` evenly over the time from `before` to `after`, neither of which is theirs.
fn spread(words: &mut Vec<&mut TimedWord>, before: f64, after: f64) {
    let count = u32::try_from(words.len()).unwrap_or(u32::MAX);
    let step = (after - before) / f64::from(count.saturating_add(1));
    let mut seconds = before;
    for word in words.drain(..) {
        seconds += step;
        word.word.seconds = SpeechSeconds(seconds);
    }
}
