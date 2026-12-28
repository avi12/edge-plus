//! Places words that the service gives no times for. What the sound says is all there is to go by,
//! so every moment of it has to be explained: the words are laid along it from the last one whose
//! place is final, as many as were said by the end of what has arrived.
//!
//! Measured on 26 recordings of 8 languages whose word times are known: the wrong word is lit 7% of
//! the time, 8% when the sound is never more than two seconds ahead of the listener.

use std::ops::Range;

use super::super::aligner::{FoundWord, SoundEnd, WordToFind, find_words, usual_seconds};
use super::super::spectrum::{features, heard_frames};
use super::super::text_words::Break;
use super::super::timed_word::{KnownTime, TimedWord, frame_at, seconds_of};
use super::{LEAST_SOUND_FRAMES, Plan, TextEnd, after_silence};

/// The most sound looked at together: 20 seconds.
const MOST_FRAMES: usize = 2_000;
/// How much new sound is worth another look.
const NEWS_FRAMES: usize = 25;
/// A place this long before the end of the sound looked at stays, whatever follows. With less than
/// 4 s a long pause can put words in the wrong sentence for good; more changes nothing.
const AHEAD_SECONDS: f64 = 4.0;
/// How long the fastest and the slowest voice take, beside what the models expect.
const FASTEST: f64 = 0.4;
const SLOWEST: f64 = 2.0;

/// The longest a voice waits before a word.
const fn longest_pause_seconds(gap: Break) -> f64 {
    match gap {
        Break::None => 0.2,
        Break::Clause => 1.0,
        Break::Sentence => 2.5,
    }
}

/// The sound to explain, in frames from the start of the speech.
struct Window {
    frames: Range<usize>,
    end: SoundEnd,
}

impl Plan {
    /// Whether enough arrived since the last look at the sound to look again.
    pub(super) fn is_look_due(&self) -> bool {
        let is_sound_new = self.frame_end() >= self.looked_frame + NEWS_FRAMES;
        self.has_news && (self.is_speech_over || is_sound_new)
    }

    /// Places the words from the last settled one on, as far as the sound goes.
    pub(super) fn place_untimed(&mut self) {
        self.has_news = false;
        let first = self.settled_count.saturating_sub(1);
        let anchor = self.words.get(first).and_then(|word| word.found);
        let first_frame = anchor
            .filter(|_| self.settled_count > 0)
            .map_or(0, |anchor| anchor.start);
        let sound_end = self.frame_end();
        let end_frame = sound_end.min(first_frame + MOST_FRAMES);
        self.looked_frame = end_frame;
        if end_frame < first_frame + LEAST_SOUND_FRAMES {
            return;
        }

        let (end, is_all_in_reach) = self.end_in_reach(first, end_frame - first_frame);
        let is_whole = self.text_end == TextEnd::Whole;
        let is_text_end = is_whole && end_frame == sound_end && is_all_in_reach;
        let window = Window {
            frames: first_frame..end_frame,
            end: if is_text_end {
                SoundEnd::BehindWords
            } else {
                SoundEnd::AmongWords
            },
        };
        let Some(found) = self.find_untimed(first..end, &window) else {
            return;
        };

        let settled_before = self.settled_count;
        let settled_until = seconds_of(end_frame) - AHEAD_SECONDS;
        let words = self.words.iter_mut().enumerate().skip(first);
        for ((index, word), found) in words.zip(&found) {
            if index < settled_before {
                continue;
            }
            word.place(*found);
            if is_text_end || word.word.seconds.0 < settled_until {
                self.settled_count = index + 1;
            }
        }
        // There is more to see behind the window once it can move on.
        self.has_news = end_frame < sound_end && self.settled_count > settled_before;
        self.drop_heard_frames();
    }

    /// The place after the last word that even the fastest voice gets to in `frame_count` frames
    /// from the word at `first`, and whether it gets to the end of the last one. More words would
    /// only take time.
    fn end_in_reach(&self, first: usize, frame_count: usize) -> (usize, bool) {
        let window_seconds = seconds_of(frame_count);
        let mut least_seconds = 0.0;
        for (index, word) in self.words.iter().enumerate().skip(first) {
            if least_seconds > window_seconds {
                return (index, false);
            }
            least_seconds += FASTEST * usual_seconds(&word.sounds);
        }
        (self.words.len(), least_seconds <= window_seconds)
    }

    fn find_untimed(&self, range: Range<usize>, window: &Window) -> Option<Vec<FoundWord>> {
        let first_frame = window.frames.start;
        let skipped_count = first_frame.checked_sub(self.dropped_count)?;
        let known_count = window.frames.end.checked_sub(self.dropped_count)?;
        let frames = self.frames.get(..known_count)?;
        let known = features(frames);
        let known = known.get(skipped_count..)?;
        let is_heard = heard_frames(frames);
        let is_heard = is_heard.get(skipped_count..)?;

        let to_find = self.untimed_to_find(range, &window.frames)?;
        let mut found = find_words(&to_find, known, window.frames.len(), window.end)?;
        for word in &mut found {
            word.start = after_silence(*word, is_heard);
            word.start += first_frame;
            word.end += first_frame;
        }
        Some(found)
    }

    fn untimed_to_find(
        &self,
        range: Range<usize>,
        frames: &Range<usize>,
    ) -> Option<Vec<WordToFind<'_>>> {
        let next_words = self.words.get(range.start + 1..).unwrap_or_default();
        let next_gaps = next_words.iter().map(|word| Some(word.gap));
        let next_gaps = next_gaps.chain(std::iter::repeat(None));
        let words = self.words.get(range)?;
        let mut to_find: Vec<WordToFind<'_>> = words
            .iter()
            .zip(next_gaps)
            .map(|(word, next_gap)| WordToFind {
                sounds: &word.sounds,
                gap: word.gap,
                is_phrase_end: next_gap != Some(Break::None),
                earliest: request_frame(word).saturating_sub(frames.start),
                latest: frames.len(),
                expected: None,
            })
            .collect();

        // The words of a request are said before the speech of the next one starts.
        let mut next_request = frames.len();
        let mut request = frames.len();
        for word in to_find.iter_mut().rev() {
            if word.earliest < request {
                next_request = request;
                request = word.earliest;
            }
            word.latest = next_request;
        }
        limit_by_pace(&mut to_find, frames.len());
        let is_anchored = self.settled_count > 0;
        if is_anchored && let Some(anchor) = to_find.first_mut() {
            (anchor.earliest, anchor.latest) = (0, 0);
        }
        Some(to_find)
    }
}

/// Keeps each word where a voice between the fastest and the slowest can be by then, which spares
/// most of the work and changes no result.
fn limit_by_pace(words: &mut [WordToFind<'_>], frame_count: usize) {
    let mut request = 0;
    let (mut soonest, mut slowest) = (0.0, 0.0);
    for word in words {
        // A request starts on time, however long the one before it took.
        if word.earliest > request {
            request = word.earliest;
            soonest = seconds_of(request);
            slowest = soonest;
        }
        slowest += longest_pause_seconds(word.gap);
        word.earliest = word.earliest.max(frame_at(soonest)).min(frame_count);
        word.latest = word.latest.min(frame_at(slowest)).max(word.earliest);
        let usual = usual_seconds(word.sounds);
        soonest += FASTEST * usual;
        slowest += SLOWEST * usual;
    }
}

/// Where the speech of the word's request starts.
fn request_frame(word: &TimedWord) -> usize {
    match word.known {
        KnownTime::NotBefore(seconds) => frame_at(seconds),
        KnownTime::About(_) | KnownTime::LeftOut => 0,
    }
}
