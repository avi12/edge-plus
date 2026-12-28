//! Speech said faster or slower in the same pitch (WSOLA: it overlaps short windows of the
//! recording, each picked near its due place where it continues the sound before it best).

use std::f32::consts::PI;

use super::sample_math::{distance, end_of, to_real, to_whole};

/// The sound made at a time: 10 ms, half a window.
const BLOCK_SAMPLES: u16 = 240;
const BLOCK_LENGTH: usize = 240;
const BLOCK: i64 = 240;
const WINDOW: i64 = 2 * BLOCK;
const WINDOW_LENGTH: usize = 2 * BLOCK_LENGTH;
/// How far from its due place a window may be picked: 8 ms each way spans the pitch period of the
/// deepest voice, and bounds how far the sound strays.
const SEARCH_REACH: i64 = 192;
const COARSE_STEP: i64 = 4;
/// The fine search starts from the coarse one's last step.
const WHOLE_REACH: i64 = SEARCH_REACH + COARSE_STEP;
/// Keeps silence from dividing by zero, far below any audible energy.
const SILENT_ENERGY: f32 = 1e-6;
/// Speech is dropped in lumps this long, so that dropping it stays cheap.
const FORGET_LENGTH: usize = 24_000;

type Window = [f32; WINDOW_LENGTH];

struct Search {
    middle: i64,
    reach: i64,
    step: i64,
}

/// Makes sound of another speed out of speech, as the speech arrives.
#[derive(Debug)]
pub struct TimeStretch {
    rate: f64,
    fade_in: [f32; BLOCK_LENGTH],
    speech: Vec<f32>,
    /// The place in the speech where `speech` starts.
    forgotten: i64,
    /// The window the last block faded in; the first block continues the start.
    picked: i64,
    block_count: i64,
    is_finished: bool,
}

impl TimeStretch {
    /// `rate` 2 says twice as much speech in the same time.
    pub fn new(rate: f64) -> Self {
        let mut fade_in = [0.0; BLOCK_LENGTH];
        for (weight, i) in fade_in.iter_mut().zip(0..BLOCK_SAMPLES) {
            let progress = (f32::from(i) + 0.5) / f32::from(BLOCK_SAMPLES);
            *weight = 0.5 - 0.5 * (PI * progress).cos();
        }
        Self {
            rate,
            fade_in,
            speech: Vec::new(),
            forgotten: 0,
            picked: -BLOCK,
            block_count: 0,
            is_finished: false,
        }
    }

    /// More of the speech.
    pub fn push(&mut self, speech: &[f32]) {
        self.speech.extend_from_slice(speech);
    }

    /// No more speech comes: the rest can be said.
    pub const fn finish(&mut self) {
        self.is_finished = true;
    }

    /// Appends the next block to `stretched`. False when that takes more speech than has been
    /// pushed, or all of it is said.
    pub fn make_block(&mut self, stretched: &mut Vec<f32>) -> bool {
        let block_start = self.block_count * BLOCK;
        let due = self.due_start(self.block_count);
        let is_short_of_speech =
            !self.is_finished && due + WHOLE_REACH + WINDOW > self.speech_end();
        let is_all_said = self.is_finished && block_start >= self.stretched_end();
        if is_short_of_speech || is_all_said {
            return false;
        }
        let length = if self.is_finished {
            distance(block_start, self.stretched_end())
        } else {
            BLOCK_LENGTH
        };
        let continuation = self.picked + BLOCK;
        let wanted = self.window_at(continuation);
        let next = self.pick_window(due, continuation, &wanted);
        let picked = self.window_at(next);
        let faded = self
            .fade_in
            .iter()
            .zip(wanted.iter().zip(&picked))
            .map(|(weight, (former, new))| (1.0 - weight) * former + weight * new);
        stretched.extend(faded.take(length));
        self.picked = next;
        self.block_count += 1;
        let next_due = self.due_start(self.block_count);
        self.forget_speech_before((next + BLOCK).min(next_due - WHOLE_REACH));
        true
    }

    /// Where a block's window belongs. Its middle, not its start, keeps time.
    fn due_start(&self, block_index: i64) -> i64 {
        let middle = to_real((block_index + 1) * BLOCK);
        to_whole((middle * self.rate).round()) - BLOCK
    }

    fn speech_end(&self) -> i64 {
        end_of(self.forgotten, self.speech.len())
    }

    fn stretched_end(&self) -> i64 {
        to_whole((to_real(self.speech_end()) / self.rate).ceil())
    }

    /// Silence surrounds the speech.
    fn window_at(&self, start: i64) -> Window {
        let mut window = [0.0; WINDOW_LENGTH];
        let silence = distance(start, self.forgotten);
        let first = distance(self.forgotten, start);
        let spoken = self.speech.get(first..).unwrap_or_default();
        for (sample, &said) in window.iter_mut().skip(silence).zip(spoken) {
            *sample = said;
        }
        window
    }

    fn pick_window(&self, due: i64, continuation: i64, wanted: &Window) -> i64 {
        let is_continuation_near_enough = (continuation - due).abs() <= SEARCH_REACH;
        if is_continuation_near_enough {
            return continuation;
        }
        let coarse = Search {
            middle: due,
            reach: SEARCH_REACH,
            step: COARSE_STEP,
        };
        let fine = Search {
            middle: self.best_start(wanted, &coarse),
            reach: COARSE_STEP - 1,
            step: 1,
        };
        self.best_start(wanted, &fine)
    }

    /// The start, of those searched, whose window resembles `wanted` most; the middle one where
    /// all are alike, as in silence.
    fn best_start(&self, wanted: &Window, search: &Search) -> i64 {
        let mut best = search.middle;
        let mut best_likeness = likeness(wanted, &self.window_at(best));
        let mut start = search.middle - search.reach;
        while start <= search.middle + search.reach {
            let found = likeness(wanted, &self.window_at(start));
            if found > best_likeness {
                best = start;
                best_likeness = found;
            }
            start += search.step;
        }
        best
    }

    fn forget_speech_before(&mut self, sample: i64) {
        let count = distance(self.forgotten, sample).min(self.speech.len());
        if count >= FORGET_LENGTH {
            self.speech.drain(..count);
            self.forgotten = end_of(self.forgotten, count);
        }
    }
}

fn likeness(wanted: &Window, candidate: &Window) -> f32 {
    let mut product = 0.0;
    let mut energy = SILENT_ENERGY;
    for (former, new) in wanted.iter().zip(candidate) {
        product += former * new;
        energy += new * new;
    }
    product / energy.sqrt()
}

#[cfg(test)]
mod tests;
