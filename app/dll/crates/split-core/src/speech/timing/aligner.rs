//! Finds each word in the sound: of all ways to lay the letters of a text along it, with pauses
//! between words, the one that fits best what the letters sound like and how long they last.

mod way_back;

use std::collections::BTreeMap;

use super::sound::Sound;
use super::sound_model::{PAUSE_MEAN, PAUSE_PRECISION, SOUND_MODELS, SoundModel};
use super::text_words::Break;
use crate::speech::spectrum::{FRAMES_PER_SECOND, Features, real_of};
pub(super) use way_back::FoundWord;
use way_back::{Choices, WayEnd, WordChoices, trace, trace_partly};

/// The longest a letter lasts, in frames.
const LONGEST_SOUND: usize = 40;
/// Neighbouring frames say much the same, so each counts for this much of what it would alone.
/// Of 0.03 to 0.25 this did best on texts that the models weren't made from.
const FRAME_WEIGHT: f32 = 0.06;
/// Of the weight of a frame that is a pause. Half of this was as good, a quarter far worse.
const PAUSE_WEIGHT: f32 = 0.7;
const PAUSE_FRAME_COST: f32 = 0.02;
/// How much the lengths of the sounds count beside what they sound like.
const LENGTH_WEIGHT: f32 = 0.7;
/// Against leaving out a letter, beyond how often that happens.
const LEFT_OUT_COST: f32 = 2.0;
/// The end of a phrase is spoken slower, by this logarithm.
const PHRASE_END_STRETCH: f32 = 0.3;
/// The logarithm of the most that a voice is faster or slower than those of the models.
const MOST_STRETCH: f32 = 0.7;
/// Against a start one second from the expected one; four times that for two seconds. Weak, since
/// the service's times are, but it decides where the sound alone could be read in two ways. On half
/// of Google's recordings 1 to 6 did equally well, and no worse on the other half.
const AWAY_COST: f32 = 3.0;
const UNLIKELIEST: f32 = 1e-9;
/// The longest that the sounds of a word last on average, in frames.
const LONGEST_MEAN_SOUND: usize = 25;
/// How many sounds of a word are looked for one by one. What a hash or a long number has beyond
/// them is found as one stretch of any sound: the time each sound takes to find grows with the
/// recording, and the thread that does it also passes on pauses and stops.
const MOST_SOUNDS: usize = 32;

/// A word to find.
#[derive(Clone, Copy, Debug)]
pub(super) struct WordToFind<'words> {
    pub(super) sounds: &'words [Sound],
    /// What the text has before it.
    pub(super) gap: Break,
    pub(super) is_phrase_end: bool,
    /// The first and the last frame at which it can start.
    pub(super) earliest: usize,
    /// The last one.
    pub(super) latest: usize,
    /// About where it starts by what the service says.
    pub(super) expected: Option<usize>,
}

impl WordToFind<'_> {
    fn has_rest(&self) -> bool {
        self.sounds.len() > MOST_SOUNDS
    }
}

/// What the end of the sound looked at is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SoundEnd {
    /// All the words were said, and a pause follows them.
    BehindWords,
    /// It may lie anywhere in the text: as many words are found as were said by then.
    AmongWords,
}

/// How well each frame fits each sound, summed up from the first frame.
struct Scores {
    sounds: BTreeMap<Sound, Vec<f32>>,
    pause: Vec<f32>,
}

fn fit(features: &Features, mean: &Features, precision: &Features) -> f32 {
    let distance: f32 = features
        .iter()
        .zip(mean)
        .zip(precision)
        .map(|((feature, mean), precision)| (feature - mean) * (feature - mean) * precision)
        .sum();
    let width: f32 = precision.iter().map(|precision| precision.ln()).sum();
    0.5 * (width - distance)
}

/// One more than there are frames. A frame that has not arrived fits everything alike.
fn sum_up(frame_count: usize, scores: impl Iterator<Item = f32>) -> Vec<f32> {
    let mut sum = 0.0;
    let mut sums = Vec::with_capacity(frame_count + 1);
    sums.push(sum);
    for score in scores.chain(std::iter::repeat(0.0)).take(frame_count) {
        sum += score;
        sums.push(sum);
    }
    sums
}

impl Scores {
    fn new(words: &[WordToFind<'_>], features: &[Features], frame_count: usize) -> Self {
        let mut sounds = BTreeMap::new();
        let is_said = |sound: Sound| {
            words.iter().any(|word| {
                word.sounds.contains(&sound) || (sound == Sound::Unknown && word.has_rest())
            })
        };
        for model in &SOUND_MODELS {
            if is_said(model.sound) {
                let scores = features
                    .iter()
                    .map(|frame| FRAME_WEIGHT * fit(frame, &model.mean, &model.precision));
                sounds.insert(model.sound, sum_up(frame_count, scores));
            }
        }
        let pause = features.iter().map(|frame| {
            let fit = fit(frame, &PAUSE_MEAN, &PAUSE_PRECISION);
            FRAME_WEIGHT * PAUSE_WEIGHT * fit - PAUSE_FRAME_COST
        });
        Self {
            sounds,
            pause: sum_up(frame_count, pause),
        }
    }
}

/// How likely a sound is to last as many frames as its place, as a logarithm.
type Lengths = [f32; LONGEST_SOUND];

fn lengths_of(model: &SoundModel, stretch: f32) -> Lengths {
    let mean = model.frames_ln + stretch;
    let mut lengths = [0.0; LONGEST_SOUND];
    for (frames, length) in (0_u8..).zip(&mut lengths).skip(1) {
        let frames = f32::from(frames);
        let distance = frames.ln() - mean;
        *length = (-0.5 * distance * distance / model.frames_ln_variance).exp() / frames;
    }
    let sum: f32 = lengths.iter().sum();
    let heard_share = 1.0 - model.silent_share;
    for length in &mut lengths {
        *length = LENGTH_WEIGHT * (heard_share * *length / sum + UNLIKELIEST).ln();
    }
    if let Some(left_out) = lengths.first_mut() {
        *left_out = model.silent_share.max(1e-3).ln() - LEFT_OUT_COST;
    }
    lengths
}

fn model_of(sound: Sound) -> Option<&'static SoundModel> {
    SOUND_MODELS.iter().find(|model| model.sound == sound)
}

/// The sounds of a word, each with how much slower than usual it is spoken.
fn stretched_sounds(word: &WordToFind<'_>, stretch: f32) -> impl Iterator<Item = (Sound, f32)> {
    let last_vowel = word.sounds.iter().rposition(|sound| sound.is_vowel());
    let slow_from = if word.is_phrase_end {
        last_vowel.unwrap_or(0)
    } else {
        word.sounds.len()
    };
    (0..).zip(word.sounds).map(move |(i, sound)| {
        let phrase_end = if i >= slow_from {
            PHRASE_END_STRETCH
        } else {
            0.0
        };
        (*sound, stretch + phrase_end)
    })
}

/// What a pause and its absence cost in a gap of the text.
fn gap_costs(gap: Break) -> (f32, f32) {
    let pause_share: f32 = match gap {
        Break::None => 0.02,
        Break::Clause => 0.75,
        Break::Sentence => 0.95,
    };
    ((1.0 - pause_share).ln(), pause_share.ln())
}

fn away_cost(frames: usize) -> f32 {
    let seconds = real_of(frames) / f32::from(FRAMES_PER_SECOND);
    AWAY_COST * seconds * seconds
}

/// Goes on from the ways that end with the word before (`reached`, by frame) to those that end
/// with the pause before `word`.
fn pass_gap(reached: &mut [f32], word: &WordToFind<'_>, pause: &[f32]) -> Choices<usize> {
    let (no_pause_cost, pause_cost) = gap_costs(word.gap);
    let mut best = f32::NEG_INFINITY;
    let mut best_start = 0;
    let mut starts = Vec::with_capacity(reached.len());
    for (frame, (way, pause)) in reached.iter_mut().zip(pause).enumerate() {
        let from_here = *way - pause + pause_cost;
        if from_here > best {
            best = from_here;
            best_start = frame;
        }
        let without = *way + no_pause_cost;
        let with = best + pause;
        let is_pause = with > without;
        starts.push(if is_pause { best_start } else { frame });
        let away = word
            .expected
            .map_or(0.0, |place| away_cost(frame.abs_diff(place)));
        let can_start = (word.earliest..=word.latest).contains(&frame);
        *way = match (can_start, is_pause) {
            (false, _) => f32::NEG_INFINITY,
            (true, true) => with - away,
            (true, false) => without - away,
        };
    }
    Choices {
        first_frame: 0,
        by_frame: starts,
    }
}

/// Goes on with one more sound, whose frames are between `first_frame` and `last_frame`.
fn pass_sound(
    reached: &mut [f32],
    score: &[f32],
    lengths: &Lengths,
    first_frame: usize,
    last_frame: usize,
) -> Choices<u8> {
    // What a way is worth without the frames before it: the sound's own score comes on top.
    let before: Vec<f32> = reached
        .iter()
        .zip(score)
        .skip(first_frame)
        .map(|(way, score)| way - score)
        .collect();
    let mut choices = Vec::with_capacity(last_frame.saturating_sub(first_frame) + 1);
    let frames = reached.iter_mut().zip(score).skip(first_frame);
    for (end, (way, score)) in (1..).zip(frames).take(last_frame + 1 - first_frame) {
        let mut best = f32::NEG_INFINITY;
        let mut best_length = 0;
        let starts = before.iter().take(end).rev();
        for ((start, length), frames) in starts.zip(lengths).zip(0_u8..) {
            let total = start + length;
            if total > best {
                best = total;
                best_length = frames;
            }
        }
        *way = best + score;
        choices.push(best_length);
    }
    Choices {
        first_frame,
        by_frame: choices,
    }
}

/// Goes on with sounds of any kind and length between `first_frame` and `last_frame`.
fn pass_rest(
    reached: &mut [f32],
    score: &[f32],
    first_frame: usize,
    last_frame: usize,
) -> Choices<usize> {
    let mut best = f32::NEG_INFINITY;
    let mut best_start = first_frame;
    let mut starts = Vec::with_capacity(last_frame.saturating_sub(first_frame) + 1);
    let frames = (0..).zip(reached.iter_mut().zip(score));
    for (frame, (way, score)) in frames.take(last_frame + 1).skip(first_frame) {
        let from_here = *way - score;
        if from_here > best {
            best = from_here;
            best_start = frame;
        }
        *way = best + score;
        starts.push(best_start);
    }
    Choices {
        first_frame,
        by_frame: starts,
    }
}

/// Finds the words in the first `frame_count` frames, of which `features` may lack the last. The
/// first word starts where the frames do, or after a pause. None when the words don't fit where
/// they may be.
fn find_at_pace(
    words: &[WordToFind<'_>],
    scores: &Scores,
    frame_count: usize,
    stretch: f32,
    end: SoundEnd,
) -> Option<Vec<FoundWord>> {
    let mut way_end = WayEnd {
        score: f32::NEG_INFINITY,
        word_count: 0,
        sound_count: 0,
    };
    let mut reached = vec![f32::NEG_INFINITY; frame_count + 1];
    *reached.first_mut()? = 0.0;
    let mut choices = Vec::with_capacity(words.len());
    for (word_count, word) in words.iter().enumerate() {
        let pauses = pass_gap(&mut reached, word, &scores.pause);
        way_end.compare(&reached, word_count, 0);
        let longest = LONGEST_MEAN_SOUND * word.sounds.len().max(2);
        let last_frame = (word.latest + longest).min(frame_count);
        let first_frame = word.earliest.min(last_frame);
        let mut lengths = Vec::with_capacity(word.sounds.len().min(MOST_SOUNDS));
        let sounds = stretched_sounds(word, stretch).take(MOST_SOUNDS);
        for (sound_count, (sound, stretch)) in (1..).zip(sounds) {
            let score = scores.sounds.get(&sound)?;
            let likely = lengths_of(model_of(sound)?, stretch);
            lengths.push(pass_sound(
                &mut reached,
                score,
                &likely,
                first_frame,
                last_frame,
            ));
            if last_frame == frame_count {
                way_end.compare(&reached, word_count, sound_count);
            }
        }
        let rest = if word.has_rest() {
            let score = scores.sounds.get(&Sound::Unknown)?;
            Some(pass_rest(&mut reached, score, first_frame, last_frame))
        } else {
            None
        };
        for way in reached.iter_mut().skip(last_frame + 1) {
            *way = f32::NEG_INFINITY;
        }
        choices.push(WordChoices {
            pauses,
            lengths,
            rest,
        });
    }

    if end == SoundEnd::AmongWords {
        return trace_partly(&choices, way_end, frame_count);
    }
    // After the last word there is a pause.
    let (mut frame, best) = reached
        .iter()
        .zip(&scores.pause)
        .map(|(way, pause)| way - pause)
        .enumerate()
        .max_by(|(_, way), (_, other)| way.total_cmp(other))?;
    if best == f32::NEG_INFINITY {
        return None;
    }
    let mut found = trace(&choices, &mut frame)?;
    found.reverse();
    Some(found)
}

/// How much slower than the models the words are spoken where they were found.
fn stretch_of(words: &[WordToFind<'_>], found: &[FoundWord]) -> f32 {
    let expected: f32 = words
        .iter()
        .take(found.len())
        .flat_map(|word| stretched_sounds(word, 0.0))
        .filter_map(|(sound, stretch)| {
            let model = model_of(sound)?;
            Some((1.0 - model.silent_share) * (model.frames_ln + stretch).exp())
        })
        .sum();
    let heard: usize = found.iter().map(|word| word.end - word.start).sum();
    let heard = real_of(heard);
    if heard <= 0.0 || expected <= 0.0 {
        return 0.0;
    }
    (heard / expected).ln().clamp(-MOST_STRETCH, MOST_STRETCH)
}

/// Finds the words in the first `frame_count` frames, of which `features` may lack the last. None
/// when they don't fit where they may be.
pub(super) fn find_words(
    words: &[WordToFind<'_>],
    features: &[Features],
    frame_count: usize,
    end: SoundEnd,
) -> Option<Vec<FoundWord>> {
    let scores = Scores::new(words, features, frame_count);
    let found = find_at_pace(words, &scores, frame_count, 0.0, end)?;
    let stretch = stretch_of(words, &found);
    find_at_pace(words, &scores, frame_count, stretch, end).or(Some(found))
}

/// How long the models expect these sounds to last together.
pub(super) fn usual_seconds(sounds: &[Sound]) -> f64 {
    let frames: f32 = sounds
        .iter()
        .filter_map(|sound| model_of(*sound))
        .map(|model| (1.0 - model.silent_share) * model.frames_ln.exp())
        .sum();
    f64::from(frames) / f64::from(FRAMES_PER_SECOND)
}
