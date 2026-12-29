//! Which English a voice speaks, by its sound: some services say it of no voice, or not of all.
//!
//! In "her" and "bird" America says an R and Britain doesn't. An R pulls the third resonance of the
//! mouth from about 2,700 Hz down onto the second, below 2,000 Hz, and leaves the band where it was
//! nearly empty. So a text full of such words is as good as a label. Measured on 41 voices whose
//! English is known, 13 of Google's and 28 of Microsoft's: none of Britain's, Australia's, New
//! Zealand's or South Africa's comes below -2.7, none of the United States' or Canada's above -3.8.
//! What is told apart is only whether the R is said: Australia's English is taken for Britain's.

use std::ops::Range;

use super::spectrum::{BAND_COUNT, Frame, FrameReader, HOP_SAMPLES, frames_within};
use crate::voice_lists::EnglishLocale;

/// What a voice has to say to be told by: every vowel that carries stress stands before an R.
pub const ACCENT_TEXT: &str = "Her nurse heard her. Bert heard her nurse murmur the first word. \
    Her first bird heard thirty girls work.";

/// 150 to 1,100 Hz, where a vowel is loudest.
const VOWEL_BANDS: Range<usize> = 0..3;
/// 1,100 to 2,300 Hz: the second resonance, and the third when it is pulled down.
const SECOND_RESONANCE_BANDS: Range<usize> = 3..5;
/// 2,300 to 3,300 Hz: the third resonance of a vowel without an R.
const THIRD_RESONANCE_BANDS: Range<usize> = 5..6;
/// From 3,300 Hz on, where an S or a T is loudest.
const HISS_BANDS: Range<usize> = 6..BAND_COUNT;

/// Only the stressed vowels are this near the voice at its loudest, as a logarithm.
const VOWEL_RANGE: f32 = 3.0;
/// The least energy of a vowel. That of silence is a hundredth of it, that of speech a hundred times.
const LEAST_VOWEL_ENERGY: f32 = 1.0;
/// The fewest frames of vowels to judge by, a second of them. The text has more than two.
const FEWEST_FRAMES: usize = 100;

/// From here on the R is not said: the logarithm of the third band's share.
const LEAST_WITHOUT_R: f32 = -3.0;
/// Up to here it is. What lies between is not told.
const MOST_WITH_R: f32 = -4.0;

/// The English of a voice that said [`ACCENT_TEXT`] as `speech`.
pub fn english_of_speech(speech: &[f32]) -> EnglishLocale {
    let mut reader = FrameReader::new();
    let mut frames = Vec::with_capacity(speech.len() / HOP_SAMPLES);
    reader.add(speech, &mut frames);
    reader.finish(&mut frames);
    let mut shares: Vec<f32> = frames_within(&frames, VOWEL_RANGE)
        .filter(|frame| is_vowel(frame))
        .map(third_resonance_share)
        .collect();
    if shares.len() < FEWEST_FRAMES {
        return EnglishLocale::Unstated;
    }
    let middle = shares.len() / 2;
    let (_, share, _) = shares.select_nth_unstable_by(middle, f32::total_cmp);
    match *share {
        LEAST_WITHOUT_R.. => EnglishLocale::Britain,
        ..=MOST_WITH_R => EnglishLocale::UnitedStates,
        _ => EnglishLocale::Unstated,
    }
}

fn is_vowel(frame: &Frame) -> bool {
    let energy = frame.energy_in(VOWEL_BANDS);
    energy > LEAST_VOWEL_ENERGY && energy > frame.energy_in(HISS_BANDS)
}

fn third_resonance_share(frame: &Frame) -> f32 {
    (frame.energy_in(THIRD_RESONANCE_BANDS) / frame.energy_in(SECOND_RESONANCE_BANDS)).ln()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::sound_format::SAMPLES_PER_SECOND;
    use crate::speech::spectrum::real_of;
    use std::f32::consts::TAU;

    /// Two seconds of one vowel of a voice as deep as `pitch`, with the third of its resonances at
    /// `third_hertz`.
    fn vowel(pitch: f32, third_hertz: f32) -> Vec<f32> {
        const RESONANCE_WIDTH: f32 = 60.0;
        let resonances = [(500.0, 1.0), (1_500.0, 0.3), (third_hertz, 0.2)];
        let strength = |hertz: f32| -> f32 {
            let of_one = |(middle, height): (f32, f32)| {
                height / (1.0 + ((hertz - middle) / RESONANCE_WIDTH).powi(2))
            };
            resonances.into_iter().map(of_one).sum()
        };
        let harmonics: Vec<(f32, f32)> = (1_u8..30)
            .map(|i| f32::from(i) * pitch)
            .map(|hertz| (hertz, 0.1 * strength(hertz)))
            .collect();
        let sample_count = usize::try_from(2 * SAMPLES_PER_SECOND).unwrap();
        (0..sample_count)
            .map(|i| real_of(i) / 24_000.0)
            .map(|seconds| {
                let wave = |(hertz, height): &(f32, f32)| height * (TAU * hertz * seconds).sin();
                harmonics.iter().map(wave).sum()
            })
            .collect()
    }

    #[test]
    fn an_r_is_heard_in_deep_and_high_voices() {
        for pitch in [110.0, 210.0] {
            let with_r = english_of_speech(&vowel(pitch, 1_700.0));
            assert_eq!(with_r, EnglishLocale::UnitedStates, "{pitch} Hz");
            let without_r = english_of_speech(&vowel(pitch, 2_700.0));
            assert_eq!(without_r, EnglishLocale::Britain, "{pitch} Hz");
        }
    }

    #[test]
    fn too_little_speech_tells_nothing() {
        let speech = vowel(110.0, 2_700.0);
        let silence = vec![0.0; speech.len()];
        for speech in [&[][..], &speech[..12_000], &silence] {
            assert_eq!(english_of_speech(speech), EnglishLocale::Unstated);
        }
    }

    #[test]
    fn a_hiss_is_no_vowel() {
        let hiss: Vec<f32> = [0.1, 0.0, -0.1, 0.0].repeat(12_000);
        assert_eq!(english_of_speech(&hiss), EnglishLocale::Unstated);
    }
}
