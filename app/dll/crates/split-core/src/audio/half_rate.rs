//! Sound at half as many samples a second: Opus decodes to 48,000, everything here is made for
//! 24,000.

use std::f32::consts::PI;

/// How far the filter looks to either side. Odd, so that both ends of it count.
const REACH: usize = 31;
const TAP_COUNT: usize = 2 * REACH + 1;

/// Drops every other sample, after what half as many can't carry: it would be heard as other tones.
#[derive(Debug)]
pub struct HalfRate {
    taps: Box<[f32]>,
    /// The samples the next one is made from, and those behind them.
    pending: Vec<f32>,
}

impl Default for HalfRate {
    fn default() -> Self {
        Self {
            taps: low_pass().into(),
            // The first sample is made from itself, those behind it and silence.
            pending: vec![0.0; REACH],
        }
    }
}

impl HalfRate {
    /// Adds the half of `sound`, which follows what was added before, to `half`. The last samples
    /// wait for those that follow them.
    pub fn add(&mut self, sound: &[f32], half: &mut Vec<f32>) {
        self.pending.extend_from_slice(sound);
        let windows = self.pending.windows(TAP_COUNT).step_by(2);
        let made_count = windows.len();
        half.extend(windows.map(|window| {
            let products = window
                .iter()
                .zip(&self.taps)
                .map(|(sample, tap)| sample * tap);
            products.sum::<f32>()
        }));
        self.pending.drain(..2 * made_count);
    }

    /// Adds the samples that waited.
    pub fn finish(&mut self, half: &mut Vec<f32>) {
        self.add(&[0.0; REACH], half);
    }
}

/// A sinc that ends below the 12 kHz that 24,000 samples carry, under a Blackman window.
fn low_pass() -> [f32; TAP_COUNT] {
    /// As a share of the samples a second: 11.3 kHz of 48.
    const CUTOFF: f32 = 0.235;
    const MIDDLE: f32 = 31.0;
    let mut taps = [0.0; TAP_COUNT];
    for (place, tap) in (0_u8..).map(f32::from).zip(&mut taps) {
        let turn = PI * place / MIDDLE;
        let window = 0.42 - 0.5 * turn.cos() + 0.08 * (2.0 * turn).cos();
        let from_middle = PI * (place - MIDDLE);
        let is_middle = from_middle.abs() < f32::EPSILON;
        let sinc = if is_middle {
            2.0 * CUTOFF
        } else {
            (2.0 * CUTOFF * from_middle).sin() / from_middle
        };
        *tap = window * sinc;
    }
    let sum: f32 = taps.iter().sum();
    taps.map(|tap| tap / sum)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hertz: f32, rate: f32, count: u16) -> Vec<f32> {
        (0..count)
            .map(|i| (2.0 * PI * hertz * f32::from(i) / rate).sin())
            .collect()
    }

    fn halved(sound: &[f32], piece: usize) -> Vec<f32> {
        let mut half_rate = HalfRate::default();
        let mut half = Vec::new();
        for piece in sound.chunks(piece) {
            half_rate.add(piece, &mut half);
        }
        half_rate.finish(&mut half);
        half
    }

    #[test]
    fn a_voice_stays_as_it_is_and_in_its_place() {
        for hertz in [200.0, 3_000.0, 9_000.0] {
            let half = halved(&tone(hertz, 48_000.0, 9_600), 960);
            let expected = tone(hertz, 24_000.0, 4_800);
            assert_eq!(half.len(), expected.len());
            // The tone begins and ends at once, which is not a voice.
            for (sample, expected) in half.iter().zip(&expected).skip(20).take(4_760) {
                assert!(
                    (sample - expected).abs() < 0.01,
                    "{hertz}: {sample} {expected}"
                );
            }
        }
    }

    #[test]
    fn what_is_too_high_is_silent() {
        let half = halved(&tone(15_000.0, 48_000.0, 9_600), 960);
        assert!(
            half.iter()
                .skip(20)
                .take(4_760)
                .all(|sample| sample.abs() < 0.001)
        );
    }

    #[test]
    fn pieces_do_not_matter() {
        let sound = tone(440.0, 48_000.0, 4_001);
        let whole = halved(&sound, sound.len());
        for piece in [1, 7, 960] {
            assert_eq!(halved(&sound, piece), whole, "pieces of {piece}");
        }
    }
}
