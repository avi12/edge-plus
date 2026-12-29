//! The sound as the word timing and the accent see it: how loud each of eight bands of it is, a
//! hundred times a second.

use std::f32::consts::TAU;
use std::ops::Range;

use crate::audio::sound_format::SAMPLES_PER_SECOND;

/// Frames in a second.
pub(super) const FRAMES_PER_SECOND: u16 = 100;
/// From one frame to the next.
pub(super) const HOP_SAMPLES: usize = 240;
/// The same as `SAMPLES_PER_SECOND`, as a number to calculate with.
const SAMPLE_RATE: f32 = 24_000.0;
const _: () = assert!(
    SAMPLES_PER_SECOND == 24_000,
    "the frames and models are for this"
);
/// What one frame looks at, a power of two.
const WINDOW_SAMPLES: usize = 512;
/// The first window starts this long before the sound, so that it lies around its frame.
const LEAD_SAMPLES: usize = (WINDOW_SAMPLES - HOP_SAMPLES) / 2;

pub(super) const BAND_COUNT: usize = 8;
/// Where the bands end, in Hz. Below the first is the hum that some voices have in their pauses.
const BAND_EDGES: [f32; BAND_COUNT + 1] = [
    150.0, 400.0, 700.0, 1100.0, 1600.0, 2300.0, 3300.0, 4800.0, 7500.0,
];
/// Added to every band: silence is as loud as this, not infinitely quiet.
const QUIETEST: f32 = 1e-3;

/// The bands, then how fast each is changing.
pub(super) const FEATURE_COUNT: usize = 2 * BAND_COUNT;
/// What the models are made for: see [`features`].
pub(super) type Features = [f32; FEATURE_COUNT];

/// 10 ms of sound: the logarithm of the energy in each band, and of all of it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    bands: [f32; BAND_COUNT],
    loudness: f32,
}

impl Frame {
    /// The energy in all of `bands` together.
    pub(super) fn energy_in(&self, bands: Range<usize>) -> f32 {
        let bands = self.bands.get(bands).unwrap_or_default();
        bands.iter().map(|band| band.exp()).sum()
    }
}

#[derive(Clone, Copy)]
struct Complex {
    real: f32,
    imaginary: f32,
}

/// Cuts sound into frames as it arrives, in pieces of any size.
pub(super) struct FrameReader {
    pending: Vec<f32>,
    window: Vec<f32>,
    /// The turns of the Fourier transform: half a circle in as many steps as half a window has.
    turns: Vec<Complex>,
    /// The band of each frequency of the transform; none for those outside all.
    bands: Vec<Option<usize>>,
    sample_count: usize,
    frame_count: usize,
}

/// `count` as a number to calculate with; the counts here are small.
pub(super) fn real_of(count: usize) -> f32 {
    u16::try_from(count).map_or(f32::MAX, f32::from)
}

impl FrameReader {
    pub(super) fn new() -> Self {
        let turn_of = |i: usize| TAU * real_of(i) / real_of(WINDOW_SAMPLES);
        let hertz_per_bin = SAMPLE_RATE / real_of(WINDOW_SAMPLES);
        let band_of = |i: usize| {
            let hertz = real_of(i) * hertz_per_bin;
            BAND_EDGES
                .windows(2)
                .position(|edges| matches!(edges, [low, high] if (*low..*high).contains(&hertz)))
        };
        Self {
            pending: vec![0.0; LEAD_SAMPLES],
            window: (0..WINDOW_SAMPLES)
                .map(|i| 0.5 - 0.5 * (TAU * real_of(i) / real_of(WINDOW_SAMPLES - 1)).cos())
                .collect(),
            turns: (0..WINDOW_SAMPLES / 2)
                .map(|i| Complex {
                    real: turn_of(i).cos(),
                    imaginary: -turn_of(i).sin(),
                })
                .collect(),
            bands: (0..WINDOW_SAMPLES / 2).map(band_of).collect(),
            sample_count: 0,
            frame_count: 0,
        }
    }

    /// Adds the frames of the speech that follows what was added before to `frames`.
    pub(super) fn add(&mut self, speech: &[f32], frames: &mut Vec<Frame>) {
        self.sample_count = self.sample_count.saturating_add(speech.len());
        self.pending.extend_from_slice(speech);
        self.read(frames);
    }

    /// Adds the last frames, whose windows go on after the sound.
    pub(super) fn finish(&mut self, frames: &mut Vec<Frame>) {
        let missing = (self.sample_count / HOP_SAMPLES).saturating_sub(self.frame_count);
        if missing == 0 {
            return;
        }
        let length = missing * HOP_SAMPLES + WINDOW_SAMPLES - HOP_SAMPLES;
        self.pending.resize(length, 0.0);
        self.read(frames);
    }

    fn read(&mut self, frames: &mut Vec<Frame>) {
        let mut read = 0;
        while let Some(samples) = self
            .pending
            .get(read..)
            .and_then(|rest| rest.get(..WINDOW_SAMPLES))
        {
            frames.push(self.frame_of(samples));
            self.frame_count += 1;
            read += HOP_SAMPLES;
        }
        self.pending.drain(..read);
    }

    fn frame_of(&self, samples: &[f32]) -> Frame {
        let mut wave: Vec<Complex> = samples
            .iter()
            .zip(&self.window)
            .map(|(sample, share)| Complex {
                real: sample * share,
                imaginary: 0.0,
            })
            .collect();
        self.transform(&mut wave);
        let mut energies = [QUIETEST; BAND_COUNT];
        for (bin, band) in wave.iter().zip(&self.bands) {
            if let Some(energy) = band.and_then(|band| energies.get_mut(band)) {
                *energy += bin.real * bin.real + bin.imaginary * bin.imaginary;
            }
        }
        Frame {
            bands: energies.map(f32::ln),
            loudness: energies.iter().sum::<f32>().ln(),
        }
    }

    /// The fast Fourier transform, in place.
    fn transform(&self, wave: &mut [Complex]) {
        let unused_bits = usize::BITS - WINDOW_SAMPLES.trailing_zeros();
        for i in 0..wave.len() {
            let mirrored = i.reverse_bits() >> unused_bits;
            if i < mirrored {
                wave.swap(i, mirrored);
            }
        }
        let mut half = 1;
        while half < wave.len() {
            let step = WINDOW_SAMPLES / 2 / half;
            for part in wave.chunks_exact_mut(2 * half) {
                let (evens, odds) = part.split_at_mut(half);
                let turns = self.turns.iter().step_by(step);
                for ((even, odd), turn) in evens.iter_mut().zip(odds).zip(turns) {
                    let real = odd.real * turn.real - odd.imaginary * turn.imaginary;
                    let imaginary = odd.real * turn.imaginary + odd.imaginary * turn.real;
                    *odd = Complex {
                        real: even.real - real,
                        imaginary: even.imaginary - imaginary,
                    };
                    even.real += real;
                    even.imaginary += imaginary;
                }
            }
            half *= 2;
        }
    }
}

/// How much quieter than the voice at its loudest a frame of speech can be, as a logarithm.
const SPEECH_RANGE: f32 = 7.0;
/// Nothing counts as quieter than this below the mean of the speech.
const LOWEST: f32 = -7.0;
/// One frame in twenty is louder than "loud".
const LOUD_ONE_IN: usize = 20;
/// From how far on either side the change is taken.
const CHANGE_FRAMES: usize = 2;

/// How loud the voice is at its loudest, clicks aside.
fn loudest_of(frames: &[Frame]) -> f32 {
    let mut loudness: Vec<f32> = frames.iter().map(|frame| frame.loudness).collect();
    if loudness.is_empty() {
        return 0.0;
    }
    let place = loudness.len() - loudness.len().div_ceil(LOUD_ONE_IN);
    *loudness.select_nth_unstable_by(place, f32::total_cmp).1
}

/// Whether anything of the voice is heard, for each frame.
pub(super) fn heard_frames(frames: &[Frame]) -> Vec<bool> {
    let quiet = loudest_of(frames) - SPEECH_RANGE;
    frames.iter().map(|frame| frame.loudness > quiet).collect()
}

/// The frames less than `range` quieter than the voice at its loudest, as a logarithm.
pub(super) fn frames_within(frames: &[Frame], range: f32) -> impl Iterator<Item = &Frame> {
    let quiet = loudest_of(frames) - range;
    frames.iter().filter(move |frame| frame.loudness > quiet)
}

/// The frames without what is the voice's own or the recording's: each band beside its mean over
/// the speech of `frames`.
pub(super) fn features(frames: &[Frame]) -> Vec<Features> {
    let is_heard = heard_frames(frames);
    let mut means = [0.0_f32; BAND_COUNT];
    let mut count = 0.0_f32;
    let heard = frames
        .iter()
        .zip(&is_heard)
        .filter(|(_, is_heard)| **is_heard);
    for (frame, _) in heard {
        count += 1.0;
        for (mean, band) in means.iter_mut().zip(frame.bands) {
            *mean += (band - *mean) / count;
        }
    }
    let levels: Vec<[f32; BAND_COUNT]> = frames
        .iter()
        .map(|frame| {
            let mut level = frame.bands;
            for (band, mean) in level.iter_mut().zip(means) {
                *band = (*band - mean).max(LOWEST);
            }
            level
        })
        .collect();

    let (Some(first), Some(last)) = (levels.first(), levels.last()) else {
        return Vec::new();
    };
    (0..levels.len())
        .zip(&levels)
        .map(|(i, level)| {
            let before = i.checked_sub(CHANGE_FRAMES).and_then(|i| levels.get(i));
            let after = levels.get(i + CHANGE_FRAMES).unwrap_or(last);
            let before = before.unwrap_or(first);
            let mut features = [0.0; FEATURE_COUNT];
            let changes = after
                .iter()
                .zip(before)
                .map(|(after, before)| after - before);
            for (feature, value) in features
                .iter_mut()
                .zip(level.iter().copied().chain(changes))
            {
                *feature = value;
            }
            features
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hertz: f32, loudness: f32, count: usize) -> Vec<f32> {
        (0..count)
            .map(|i| loudness * (TAU * hertz * real_of(i) / SAMPLE_RATE).sin())
            .collect()
    }

    fn frames_of(speech: &[f32], piece: usize) -> Vec<Frame> {
        let mut reader = FrameReader::new();
        let mut frames = Vec::new();
        for piece in speech.chunks(piece) {
            reader.add(piece, &mut frames);
        }
        reader.finish(&mut frames);
        frames
    }

    #[test]
    fn a_tone_is_loud_in_its_band() {
        for (hertz, band) in [(300.0, 0), (1000.0, 2), (6000.0, 7)] {
            let frames = frames_of(&tone(hertz, 0.2, 4_800), 4_800);
            assert_eq!(frames.len(), 20);
            let bands = frames[10].bands;
            let loudest = (0..BAND_COUNT).max_by(|&i, &j| bands[i].total_cmp(&bands[j]));
            assert_eq!(loudest, Some(band), "{hertz} Hz: {bands:?}");
        }
    }

    #[test]
    fn the_energy_is_that_of_the_samples() {
        // Parseval: a Hann window keeps 3/8 of the energy, half of it in the lower frequencies.
        let frames = frames_of(&tone(1000.0, 0.2, 4_800), 4_800);
        let expected: f32 = 0.2 * 0.2 / 2.0 * 512.0 * 0.375 * 512.0 / 2.0;
        assert!((frames[10].loudness - expected.ln()).abs() < 0.01);
    }

    #[test]
    fn pieces_do_not_matter() {
        let speech = tone(440.0, 0.2, 5_000);
        let whole = frames_of(&speech, speech.len());
        for piece in [1, 100, 576, 1_152] {
            let frames = frames_of(&speech, piece);
            assert_eq!(frames.len(), whole.len());
            for (frame, other) in frames.iter().zip(&whole) {
                let is_same = (frame.loudness - other.loudness).abs() < 1e-6;
                assert!(is_same, "pieces of {piece}");
            }
        }
    }

    #[test]
    fn a_hum_too_low_to_hear_is_silence() {
        let hum = frames_of(&tone(25.0, 0.02, 4_800), 4_800);
        let hiss = frames_of(&tone(5_000.0, 0.02, 4_800), 4_800);
        assert!(hum[10].loudness < hiss[10].loudness - SPEECH_RANGE);
    }

    /// Something in every band: each sample unrelated to the one before.
    fn noise(loudness: f32, count: usize) -> Vec<f32> {
        let mut state = 1_u32;
        (0..count)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let sample = u16::try_from(state >> 16).unwrap();
                loudness * (f32::from(sample) / 32_768.0 - 1.0)
            })
            .collect()
    }

    #[test]
    fn loudness_of_the_voice_does_not_matter() {
        let speak = |loudness: f32| {
            let mut speech = noise(loudness, 9_600);
            speech.extend(noise(loudness / 4.0, 9_600));
            features(&frames_of(&speech, 9_600))
        };
        let (loud, quiet) = (speak(0.4), speak(0.1));
        assert_eq!(loud.len(), 80);
        for (loud, quiet) in loud.iter().flatten().zip(quiet.iter().flatten()) {
            assert!((loud - quiet).abs() < 0.1, "{loud} {quiet}");
        }
        assert_eq!(features(&[]).len(), 0);
    }
}
