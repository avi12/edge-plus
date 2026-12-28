//! Speech at another speed: its length, its pitch and where its sounds land.

use super::*;
use crate::audio::sample_math::FORGET_LENGTH;
use std::f32::consts::TAU;

const SAMPLE_RATE: f32 = 24_000.0;
const SPEEDS: [f64; 7] = [0.5, 0.8, 1.0, 1.25, 1.5, 2.0, 3.0];

fn real(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap())
}

fn tone(frequency: f32, count: usize) -> Vec<f32> {
    let step = frequency / SAMPLE_RATE;
    std::iter::successors(Some(0.0_f32), |turn| Some((turn + step).fract()))
        .map(|turn| 0.5 * (TAU * turn).sin())
        .take(count)
        .collect()
}

/// Pushes `speech` in pieces of `piece` samples, making sound as it goes.
fn stretched(speech: &[f32], rate: f64, piece: usize) -> Vec<f32> {
    let mut stretch = TimeStretch::new(rate);
    let mut sound = Vec::new();
    for part in speech.chunks(piece) {
        stretch.push(part);
        while stretch.make_block(&mut sound) {}
    }
    stretch.finish();
    while stretch.make_block(&mut sound) {}
    sound
}

fn frequency_of(sound: &[f32]) -> f64 {
    let crossings = sound
        .windows(2)
        .filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0)
        .count();
    real(crossings) * f64::from(SAMPLE_RATE) / real(sound.len())
}

#[test]
fn normal_speed_changes_nothing() {
    let speech = tone(220.0, 10_000);
    let sound = stretched(&speech, 1.0, 577);
    assert_eq!(sound.len(), speech.len());
    let is_same = sound
        .iter()
        .zip(&speech)
        .all(|(got, want)| (got - want).abs() < 1e-6);
    assert!(is_same, "normal speed keeps every sample");
}

#[test]
fn length_follows_speed() {
    let speech = tone(220.0, 50_001);
    for rate in SPEEDS {
        let got = real(stretched(&speech, rate, 1000).len());
        let want = (50_001.0 / rate).ceil();
        assert!((got - want).abs() < 0.5, "at {rate}: {got}, not {want}");
    }
}

#[test]
fn pitch_stays() {
    for frequency in [90.0_f32, 220.0, 700.0] {
        let speech = tone(frequency, 48_000);
        let want = f64::from(frequency);
        for rate in SPEEDS {
            let got = frequency_of(&stretched(&speech, rate, 1000));
            assert!((got - want).abs() < 0.02 * want, "{want} at {rate}: {got}");
        }
    }
}

/// A steady tone comes out as loud as it went in: no window cancels another.
#[test]
fn loudness_stays() {
    const STRETCH: usize = 480;
    let speech = tone(120.0, 48_000);
    for rate in SPEEDS {
        let sound = stretched(&speech, rate, 1000);
        for part in sound[STRETCH..sound.len() - STRETCH]
            .as_chunks::<STRETCH>()
            .0
        {
            let peak = part.iter().copied().fold(0.0, f32::max);
            assert!(peak > 0.45 && peak < 0.55, "at {rate}: {peak}");
        }
    }
}

/// The word highlight counts on this: a sound is where the speed puts it.
#[test]
fn sounds_land_on_time() {
    const BURST_START: usize = 30_000;
    let mut speech = vec![0.0; 60_000];
    let burst = tone(300.0, 1200);
    speech[BURST_START..BURST_START + burst.len()].copy_from_slice(&burst);
    for rate in SPEEDS {
        let sound = stretched(&speech, rate, 1000);
        let heard_at = sound.iter().position(|sample| sample.abs() > 0.25).unwrap();
        let error_ms = (real(heard_at) * rate - real(BURST_START)) / 24.0;
        assert!(error_ms.abs() < 20.0, "at {rate}: {error_ms} ms");
    }
}

#[test]
fn pieces_do_not_matter() {
    let speech = tone(150.0, 20_000);
    let at_once = stretched(&speech, 1.7, 20_000);
    for piece in [1, 113, 5000] {
        let is_same = stretched(&speech, 1.7, piece) == at_once;
        assert!(is_same, "in pieces of {piece}");
    }
}

#[test]
fn nothing_makes_nothing() {
    assert_eq!(stretched(&[], 2.0, 1), Vec::<f32>::new());
    assert_eq!(stretched(&[0.5], 2.0, 1).len(), 1, "one sample is enough");
}

#[test]
fn waits_for_speech() {
    let mut stretch = TimeStretch::new(1.0);
    let mut sound = Vec::new();
    assert!(!stretch.make_block(&mut sound), "waits for the first");
    stretch.push(&tone(220.0, 100));
    assert!(!stretch.make_block(&mut sound), "waits for a whole window");
    stretch.finish();
    assert!(stretch.make_block(&mut sound));
    assert_eq!(
        sound.len(),
        100,
        "says the last bit once nothing more comes"
    );
}

#[test]
fn said_speech_is_forgotten() {
    let mut stretch = TimeStretch::new(1.3);
    let mut sound = Vec::new();
    let second = tone(120.0, 24_000);
    for _ in 0..30 {
        stretch.push(&second);
        while stretch.make_block(&mut sound) {}
        assert!(stretch.speech.len() < 3 * FORGET_LENGTH);
    }
}
