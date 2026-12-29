//! The words of a text and their places in its sound, as far as either has arrived.
//!
//! Words are placed a stretch of speech at a time, and only when the next one to tell needs it:
//! what arrives between two looks costs nothing but the reading of its spectrum.

mod rough;
mod untimed;

use std::ops::Range;

use super::aligner::{FoundWord, SoundEnd, WordToFind, find_words};
use super::sound::Sound;
use super::text_words::Break;
use super::timed_word::{
    KnownTime, SYLLABLE_SECONDS, TimedWord, frame_at, seconds_of, spoken_seconds,
};
use crate::speech::SpokenWord;
use crate::speech::spectrum::{Features, Frame, FrameReader, features, heard_frames};

/// The most speech looked at together, in seconds.
const STRETCH_SECONDS: f64 = 12.0;
/// A stretch ends with a sentence if that leaves it at least this long.
const SHORTEST_STRETCH_SECONDS: f64 = 6.0;
/// How far a word is from its rough time at most: Google's were 0.9 s early to 0.8 s late.
const MOST_EARLY_SECONDS: f64 = 2.0;
const MOST_LATE_SECONDS: f64 = 2.5;
/// How much later than its rough time a word mostly is.
const ROUGHLY_LATE_SECONDS: f64 = 0.2;
/// A place this long before the end of the known words stays, whatever follows them.
const WORDS_AHEAD_SECONDS: f64 = 2.5;
/// And this long before the end of the known sound.
const SOUND_AHEAD_SECONDS: f64 = 1.0;
/// Less sound than this says nothing.
const LEAST_SOUND_FRAMES: usize = 20;
/// From where a sentence ends by the service's times into the pause that follows it.
const INTO_PAUSE_SECONDS: f64 = 0.3;
/// Every recording ends with a pause of at least this.
const LAST_PAUSE_SECONDS: f64 = 0.3;
/// A word that the service left out was said only if it takes this many frames.
const LEAST_WORD_FRAMES: usize = 3;
/// A closed mouth is silent for less than this.
const SHORTEST_SILENCE_FRAMES: usize = 8;
/// How much sound before a stretch is kept to know the voice by.
const KEPT_FRAMES: usize = 2_000;

/// Where a word is said.
pub(super) struct Place {
    pub(super) word: SpokenWord,
    /// False for a word that the service left out and that isn't in the sound either.
    pub(super) is_heard: bool,
}

/// Whether all words are there.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::speech) enum TextEnd {
    /// More may come.
    NotYet,
    /// All are, and all are said.
    Whole,
    /// The speech broke off, so the last ones aren't said.
    BrokenOff,
}

pub(super) struct Plan {
    words: Vec<TimedWord>,
    /// How many words have their final place.
    settled_count: usize,
    reader: FrameReader,
    frames: Vec<Frame>,
    /// How many frames before `frames` were dropped.
    dropped_count: usize,
    /// Whether the last frame there will be is there.
    is_speech_over: bool,
    text_end: TextEnd,
    /// Whether anything came since the last look.
    has_news: bool,
    /// The place after the last word looked for.
    looked_end: usize,
    /// The end of the sound looked at last for words without times.
    looked_frame: usize,
}

impl Plan {
    pub(super) fn new() -> Self {
        Self {
            words: Vec::new(),
            settled_count: 0,
            reader: FrameReader::new(),
            frames: Vec::new(),
            dropped_count: 0,
            is_speech_over: false,
            text_end: TextEnd::NotYet,
            has_news: false,
            looked_end: 0,
            looked_frame: 0,
        }
    }

    pub(super) fn add_word(&mut self, word: TimedWord) {
        self.words.push(word);
        self.has_news = true;
    }

    pub(super) fn add_speech(&mut self, speech: &[f32]) {
        self.reader.add(speech, &mut self.frames);
        self.has_news = true;
    }

    pub(super) fn end_speech(&mut self) {
        if self.is_speech_over {
            return;
        }
        self.reader.finish(&mut self.frames);
        self.is_speech_over = true;
        self.has_news = true;
    }

    pub(super) fn set_over(&mut self, end: TextEnd) {
        self.end_speech();
        self.text_end = end;
        self.has_news = true;
    }

    /// Whether there is sound left for a word of these sounds after the ones there are.
    pub(super) fn has_sound_for(&self, sounds: &[Sound]) -> bool {
        let Some(marked) = self
            .words
            .iter()
            .rposition(|word| word.rough_seconds().is_some())
        else {
            return false;
        };
        let after = self.words.iter().skip(marked);
        let said: f64 = after.map(|word| spoken_seconds(&word.sounds)).sum();
        self.rough_seconds_before(marked + 1) + said + spoken_seconds(sounds)
            <= seconds_of(self.frame_end()) - LAST_PAUSE_SECONDS
    }

    /// Where the word at `index` is said, as far as can be known by now.
    pub(super) fn place_of(&mut self, index: usize) -> Option<Place> {
        let is_place_open = index < self.words.len() && index >= self.settled_count;
        let is_untimed = self.words.get(index).is_some_and(TimedWord::is_untimed);
        if is_untimed {
            if is_place_open && self.is_look_due() {
                self.place_untimed();
            }
            self.words.get(index)?.found?;
        } else if is_place_open && self.is_beyond_speech(index) {
            // Nothing will ever tell more about these.
            self.place_roughly(index, self.words.len());
            self.settled_count = self.words.len();
        } else if is_place_open {
            let first = self.settled_count.saturating_sub(1);
            let end = self.end_of_stretch(first, index);
            if self.has_news || end > self.looked_end {
                self.place(first, end);
            }
        }
        let word = self.words.get(index)?;
        let is_too_short = word
            .found
            .is_some_and(|found| found.end - found.start < LEAST_WORD_FRAMES);
        Some(Place {
            word: word.word,
            is_heard: word.known != KnownTime::LeftOut || !is_too_short,
        })
    }

    fn is_over(&self) -> bool {
        self.text_end != TextEnd::NotYet
    }

    /// How much of the sound there is while more is to come. None when there never was any.
    pub(super) fn arrived_seconds(&self) -> Option<f64> {
        let is_arriving = !self.is_speech_over && !self.frames.is_empty();
        is_arriving.then(|| seconds_of(self.frame_end()))
    }

    /// Whether the word at `index` is in a part of the speech that couldn't be decoded.
    fn is_beyond_speech(&self, index: usize) -> bool {
        self.is_speech_over && self.rough_seconds_before(index + 1) >= seconds_of(self.frame_end())
    }

    fn frame_end(&self) -> usize {
        self.dropped_count + self.frames.len()
    }

    /// The rough time of the last marked word before `index`.
    fn rough_seconds_before(&self, index: usize) -> f64 {
        let mut before = self.words.iter().take(index).rev();
        before
            .find_map(TimedWord::rough_seconds)
            .unwrap_or_default()
    }

    fn rough_seconds_from(&self, index: usize) -> Option<f64> {
        self.words
            .iter()
            .skip(index)
            .find_map(TimedWord::rough_seconds)
    }

    /// Places the words from `first`, the last settled one if any, to before `end`.
    fn place(&mut self, first: usize, end: usize) {
        self.has_news = false;
        self.looked_end = end;
        let first_frame = if self.settled_count == 0 {
            0
        } else {
            let anchor = self.words.get(first).and_then(|word| word.found);
            anchor.map_or(0, |found| found.start)
        };
        let end_frame = self.end_frame(end);

        let known_end = self.frame_end().min(end_frame);
        let is_sound_known = known_end >= first_frame + LEAST_SOUND_FRAMES;
        let found = if is_sound_known {
            self.find(first..end, first_frame, end_frame)
        } else {
            None
        };
        let Some(found) = found else {
            self.place_roughly(self.settled_count, end);
            return;
        };

        let is_all = self.is_over() && end == self.words.len();
        let beyond_speech = (first..end).find(|index| self.is_beyond_speech(*index));
        let known_word_end = beyond_speech.unwrap_or(end);
        let settled_until = seconds_of(end_frame) - WORDS_AHEAD_SECONDS;
        let settled_until = settled_until.min(seconds_of(self.frame_end()) - SOUND_AHEAD_SECONDS);
        for ((index, word), found) in self.words.iter_mut().enumerate().skip(first).zip(&found) {
            if index < self.settled_count {
                continue;
            }
            word.place(*found);
            let is_settled = is_all || word.word.seconds.0 < settled_until;
            if is_settled && index < known_word_end {
                self.settled_count = index + 1;
            }
        }
        self.drop_heard_frames();
    }

    /// The place after the last word to look for.
    fn end_of_stretch(&self, first: usize, next: usize) -> usize {
        let start = self.words.get(first).map_or(0.0, |word| {
            let is_settled = first < self.settled_count;
            let rough_seconds = word.rough_seconds().filter(|_| !is_settled);
            rough_seconds.unwrap_or(word.word.seconds.0)
        });
        let is_beyond = |word: &TimedWord, seconds: f64| {
            word.rough_seconds()
                .is_some_and(|rough| rough > start + seconds)
        };
        let after_next = next + 1;
        let end = self
            .words
            .iter()
            .skip(after_next)
            .position(|word| is_beyond(word, STRETCH_SECONDS))
            .map(|count| after_next + count);
        let Some(end) = end else {
            return self.words.len();
        };
        let stretch = self.words.iter().enumerate().take(end + 1).skip(after_next);
        stretch
            .rev()
            .find(|(_, word)| {
                word.gap == Break::Sentence && is_beyond(word, SHORTEST_STRETCH_SECONDS)
            })
            .map_or(end, |(sentence, _)| sentence)
    }

    /// Where the sound of the words before `end` is over at the latest.
    fn end_frame(&self, end: usize) -> usize {
        let last_seconds = self.rough_seconds_before(end);
        let next_seconds = self.rough_seconds_from(end);
        let sound_end = self.frame_end();
        if self.is_over() && end == self.words.len() && sound_end > frame_at(last_seconds) {
            return sound_end;
        }
        let estimate = next_seconds.unwrap_or_else(|| {
            let unmarked = self.words.iter().take(end).rev();
            let mut seconds = last_seconds + SYLLABLE_SECONDS;
            for word in unmarked {
                seconds += spoken_seconds(&word.sounds);
                if word.rough_seconds().is_some() {
                    break;
                }
            }
            seconds
        });
        frame_at(estimate + INTO_PAUSE_SECONDS)
    }

    fn find(
        &self,
        range: Range<usize>,
        first_frame: usize,
        end_frame: usize,
    ) -> Option<Vec<FoundWord>> {
        let words = self.words.get(range.clone())?;
        let frame_count = end_frame.checked_sub(first_frame)?;

        let is_anchored = self.settled_count > 0;
        let mut to_find: Vec<WordToFind<'_>> = words
            .iter()
            .enumerate()
            .map(|(i, word)| WordToFind {
                sounds: &word.sounds,
                gap: word.gap,
                is_phrase_end: self
                    .words
                    .get(range.start + i + 1)
                    .is_none_or(|next| next.gap != Break::None),
                earliest: 0,
                latest: if is_anchored && i == 0 {
                    0
                } else {
                    frame_count
                },
                expected: word.rough_seconds().map(|rough| {
                    frame_at(rough + ROUGHLY_LATE_SECONDS).saturating_sub(first_frame)
                }),
            })
            .collect();
        let unlimited = to_find.clone();

        let mut earliest = 0;
        for (to_find, word) in to_find.iter_mut().zip(words).skip(usize::from(is_anchored)) {
            if let Some(rough) = word.rough_seconds() {
                let limit = frame_at(rough - MOST_EARLY_SECONDS).saturating_sub(first_frame);
                earliest = limit.max(earliest);
            }
            to_find.earliest = earliest.min(frame_count);
        }
        let mut latest = frame_count;
        for (to_find, word) in to_find.iter_mut().zip(words).rev() {
            if let Some(rough) = word.rough_seconds() {
                let limit = frame_at(rough + MOST_LATE_SECONDS).saturating_sub(first_frame);
                latest = limit.min(latest);
            }
            to_find.latest = latest.min(to_find.latest);
        }

        self.find_among(first_frame..end_frame, |known| {
            find_words(&to_find, known, frame_count, SoundEnd::BehindWords)
                .or_else(|| find_words(&unlimited, known, frame_count, SoundEnd::BehindWords))
        })
    }

    /// Has `find` look at those of `frames` that have arrived, counted from the start of the
    /// speech; the places it gives are counted from the first of them. The voice is known by all
    /// the frames that are kept from before, not only by these.
    fn find_among(
        &self,
        frames: Range<usize>,
        find: impl FnOnce(&[Features]) -> Option<Vec<FoundWord>>,
    ) -> Option<Vec<FoundWord>> {
        let known_end = frames.end.min(self.frame_end());
        let known_count = known_end.checked_sub(self.dropped_count)?;
        let skipped_count = frames.start.checked_sub(self.dropped_count)?;
        let kept = self.frames.get(..known_count)?;
        let known = features(kept);
        let is_heard = heard_frames(kept);
        let is_heard = is_heard.get(skipped_count..)?;

        let mut found = find(known.get(skipped_count..)?)?;
        for word in &mut found {
            word.start = after_silence(*word, is_heard);
            word.start += frames.start;
            word.end += frames.start;
        }
        Some(found)
    }

    fn drop_heard_frames(&mut self) {
        let settled = self.settled_count.checked_sub(1);
        let anchor = settled.and_then(|index| self.words.get(index)?.found);
        let Some(anchor) = anchor else {
            return;
        };
        let surplus = anchor
            .start
            .saturating_sub(self.dropped_count + KEPT_FRAMES)
            .min(self.frames.len());
        // Not a few at a time: what stays is moved.
        if surplus > KEPT_FRAMES {
            self.frames.drain(..surplus);
            self.dropped_count += surplus;
        }
    }
}

/// The start of a word without the silence that was taken for the closed lips of its p.
fn after_silence(word: FoundWord, is_heard: &[bool]) -> usize {
    let sound = is_heard.iter().take(word.end).skip(word.start);
    let quiet_count = sound.take_while(|is_heard| !**is_heard).count();
    if quiet_count < SHORTEST_SILENCE_FRAMES || word.start + quiet_count >= word.end {
        return word.start;
    }
    word.start + quiet_count
}
