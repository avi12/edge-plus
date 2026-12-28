//! Words told on time, whatever arrives when.

mod untimed;

use std::f32::consts::TAU;
use std::time::Duration;

use super::*;
use crate::google::words::TextRange;

const RATE: f32 = 24_000.0;
const MILLISECOND: usize = 24;

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Each word of `text` at its rough time.
fn marks(text: &str, said: &[(&str, f64)]) -> Vec<SpokenWord> {
    let text = units(text);
    let mut from = 0;
    said.iter()
        .map(|(word, seconds)| {
            let word = units(word);
            let is_here = |rest: &[u16]| rest.starts_with(&word);
            let start = (from..text.len()).find(|&i| is_here(&text[i..])).unwrap();
            from = start + word.len();
            SpokenWord {
                start,
                length: word.len(),
                seconds: SpeechSeconds(*seconds),
            }
        })
        .collect()
}

/// A steady noise: each sample unrelated to the one before.
fn hiss(milliseconds: usize) -> Vec<f32> {
    let mut state = 1_u32;
    (0..milliseconds * MILLISECOND)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let sample = u16::try_from(state >> 16).unwrap();
            0.1 * (f32::from(sample) / 32_768.0 - 1.0)
        })
        .collect()
}

/// An "a": a voice of 120 Hz whose overtones are loudest around 700 and 1,200 Hz.
fn vowel(milliseconds: usize) -> Vec<f32> {
    let count = u16::try_from(milliseconds * MILLISECOND).unwrap();
    let overtones = [
        (240.0, 0.05),
        (720.0, 0.12),
        (1_200.0, 0.1),
        (2_400.0, 0.04),
    ];
    (0..count)
        .map(|i| {
            let turn = TAU * f32::from(i) / RATE;
            overtones
                .iter()
                .map(|(hertz, loudness)| loudness * (hertz * turn).sin())
                .sum()
        })
        .collect()
}

fn silence(milliseconds: usize) -> Vec<f32> {
    vec![0.0; milliseconds * MILLISECOND]
}

/// "Sa" as a rough voice would say it, 300 ms long.
fn syllable() -> Vec<f32> {
    [hiss(120), vowel(180)].concat()
}

/// A recording of [`TEXT`] and where its words start.
const TEXT: &str = "sa sa, sa sa. sa sa sa.";
const STARTS: [f64; 7] = [0.5, 0.8, 1.5, 1.8, 2.8, 3.1, 3.4];

fn recording() -> Vec<f32> {
    [
        silence(500),
        syllable(),
        syllable(),
        silence(400),
        syllable(),
        syllable(),
        silence(700),
        syllable(),
        syllable(),
        syllable(),
        silence(300),
    ]
    .concat()
}

/// The way Google times it: evenly over each sentence and the pause before it.
fn rough_words() -> Vec<SpokenWord> {
    let rough = [0.35, 0.7, 1.4, 1.75, 2.6, 2.95, 3.3];
    marks(TEXT, &rough.map(|seconds| ("sa", seconds)))
}

/// Tells every word on a clock of its own.
fn tell_all(timing: &mut Timing) -> Vec<SpokenWord> {
    let mut position = 0.0;
    let mut told = Vec::new();
    loop {
        while let Some(word) = timing.take_due_word(SpeechSeconds(position)) {
            assert!(word.seconds.0 <= position + 0.0051, "isn't early");
            told.push(word);
        }
        let Some(sleep) = timing.until_next(SpeechSeconds(position)) else {
            return told;
        };
        assert!(sleep > Duration::ZERO, "never looks twice at once");
        position += sleep.as_secs_f64();
    }
}

fn assert_places(told: &[SpokenWord], expected: &[f64], tolerance: f64) {
    let places: Vec<f64> = told.iter().map(|word| word.seconds.0).collect();
    assert_eq!(places.len(), expected.len(), "{places:?}");
    for (place, expected) in places.iter().zip(expected) {
        assert!((place - expected).abs() < tolerance, "{places:?}");
    }
}

#[test]
fn finds_the_words_in_the_sound() {
    let mut timing = Timing::new(&units(TEXT), 1.0);
    timing.add_words(&rough_words());
    timing.add_speech(&recording());
    timing.set_over(TextEnd::Whole);
    assert_places(&tell_all(&mut timing), &STARTS, 0.06);
}

#[test]
fn pieces_do_not_matter() {
    for piece in [576, 5_000] {
        let mut timing = Timing::new(&units(TEXT), 1.0);
        let speech = recording();
        for (i, piece) in speech.chunks(piece).enumerate() {
            timing.add_speech(piece);
            if i == 3 {
                timing.add_words(&rough_words());
            }
        }
        timing.set_over(TextEnd::Whole);
        assert_places(&tell_all(&mut timing), &STARTS, 0.06);
    }
}

#[test]
fn tells_a_word_left_out() {
    let mut words = rough_words();
    words.remove(5);
    words.remove(3);
    words.pop();
    let mut timing = Timing::new(&units(TEXT), 1.0);
    timing.add_words(&words);
    timing.add_speech(&recording());
    timing.set_over(TextEnd::Whole);
    let told = tell_all(&mut timing);
    assert_places(&told, &STARTS, 0.06);
    assert_eq!(told.last().map(|word| word.start), Some(20));
}

#[test]
fn places_words_before_their_sentence_is_whole() {
    let speech = recording();
    let mut timing = Timing::new(&units(TEXT), 1.0);
    timing.add_words(&rough_words()[..4]);
    timing.add_speech(&speech[..1_700 * MILLISECOND]);
    let mut told = Vec::new();
    while let Some(word) = timing.take_due_word(SpeechSeconds(1.6)) {
        told.push(word);
    }
    assert_places(&told, &STARTS[..3], 0.08);
    assert_eq!(timing.take_due_word(SpeechSeconds(1.7)), None);
    // Its sound isn't there, and if it doesn't come the word can't wait for ever.
    assert!(timing.until_next(SpeechSeconds(1.7)).unwrap() > Duration::from_millis(900));
    assert!(timing.take_due_word(SpeechSeconds(2.75)).is_some());

    timing.add_words(&rough_words()[4..]);
    timing.add_speech(&speech[1_700 * MILLISECOND..]);
    timing.set_over(TextEnd::Whole);
    assert_places(&tell_all(&mut timing), &STARTS[4..], 0.06);
}

#[test]
fn tells_no_word_in_a_silence() {
    // Nothing in the text says that the voice stops here, and a t is silent too, but not so long.
    let text = "one two";
    for pause in [200, 400] {
        let mut timing = Timing::new(&units(text), 1.0);
        timing.add_words(&marks(text, &[("one", 0.0), ("two", 0.5)]));
        let speech = [vowel(425), silence(pause), vowel(375), silence(200)].concat();
        timing.add_speech(&speech);
        timing.set_over(TextEnd::Whole);
        let second = tell_all(&mut timing)[1].seconds.0;
        let voice = f64::from(u32::try_from(425 + pause).unwrap()) / 1000.0;
        assert!((second - voice).abs() < 0.06, "{second} for {voice}");
    }
}

#[test]
fn keeps_the_rough_times_without_sound() {
    let mut words = rough_words();
    words.remove(1);
    let mut timing = Timing::new(&units(TEXT), 1.0);
    timing.add_words(&words);
    timing.set_over(TextEnd::Whole);
    let between = f64::midpoint(0.35, 1.4);
    assert_places(
        &tell_all(&mut timing),
        &[0.35, between, 1.4, 1.75, 2.6, 2.95, 3.3],
        0.000_1,
    );
}

#[test]
fn a_text_that_broke_off_ends_with_its_sound() {
    let text = format!("{TEXT} One more sentence that nobody ever said.");
    let mut timing = Timing::new(&units(&text), 1.0);
    timing.add_words(&rough_words());
    timing.add_speech(&recording());
    timing.set_over(TextEnd::Whole);
    assert_places(&tell_all(&mut timing), &STARTS, 0.06);
}

#[test]
fn skips_a_mark_on_a_sign() {
    let text = "¿Falta mucho?";
    let mut timing = Timing::new(&units(text), 1.0);
    timing.add_words(&marks(text, &[("¿", 0.2), ("mucho", 0.6)]));
    timing.set_over(TextEnd::Whole);
    let told: Vec<_> = tell_all(&mut timing)
        .iter()
        .map(|word| word.start)
        .collect();
    assert_eq!(told, [1, 7]);
}

#[test]
fn tells_a_sign_that_is_said() {
    for (text, sign) in [("one & two", "&"), ("one % two", "%"), ("one 😀 two", "😀")] {
        let mut timing = Timing::new(&units(text), 1.0);
        timing.add_words(&marks(text, &[("one", 0.0), (sign, 0.4), ("two", 0.8)]));
        timing.set_over(TextEnd::Whole);
        assert_places(&tell_all(&mut timing), &[0.0, 0.4, 0.8], 0.000_1);
    }
}

#[test]
fn a_word_left_out_stays_where_it_was_guessed() {
    let text = "one two three four five";
    let mut timing = Timing::new(&units(text), 1.0);
    timing.end_speech();
    let words = [("two", 1.0), ("three", 1.5), ("four", 2.0), ("five", 2.5)];
    for word in marks(text, &words) {
        timing.add_words(&[word]);
        assert_eq!(
            timing.until_next(SpeechSeconds(0.0)),
            Some(Duration::from_millis(500))
        );
    }
}

#[test]
fn keeps_the_rough_times_behind_sound_that_broke_off() {
    let text = [TEXT; 3].join(" ");
    let words: Vec<_> = (0..3)
        .flat_map(|_| rough_words())
        .enumerate()
        .map(|(i, word)| SpokenWord {
            start: word.start + i / STARTS.len() * (TEXT.len() + 1),
            seconds: word.seconds
                + SpeechSeconds(4.0 * f64::from(u8::try_from(i / STARTS.len()).unwrap())),
            ..word
        })
        .collect();
    let mut timing = Timing::new(&units(&text), 1.0);
    timing.add_speech(&recording());
    timing.end_speech();
    // More words arrive, but no sound to look for them in.
    for words in words.chunks(5) {
        timing.add_words(words);
    }
    timing.set_over(TextEnd::Whole);
    let told = tell_all(&mut timing);
    assert_eq!(told.len(), words.len());
    assert_places(&told[..STARTS.len()], &STARTS, 0.06);
    let rough: Vec<f64> = words.iter().map(|word| word.seconds.0).collect();
    assert_places(&told[STARTS.len()..], &rough[STARTS.len()..], 0.000_1);
}

#[test]
fn finds_the_words_around_a_very_long_one() {
    let number = "7".repeat(120);
    let text = format!("sa {number} sa");
    let long_word = [hiss(120), vowel(180)].concat().repeat(60);
    let speech = [
        silence(500),
        syllable(),
        silence(300),
        long_word,
        silence(300),
        syllable(),
        silence(300),
    ];
    let mut timing = Timing::new(&units(&text), 1.0);
    let rough = [("sa", 0.4), (number.as_str(), 0.7), ("sa", 18.7)];
    timing.add_words(&marks(&text, &rough));
    timing.add_speech(&speech.concat());
    timing.set_over(TextEnd::Whole);
    assert_places(&tell_all(&mut timing), &[0.5, 1.1, 19.4], 0.06);
}

#[test]
fn a_late_word_is_told_at_once() {
    let mut timing = Timing::new(&units("one"), 1.0);
    assert_eq!(timing.take_due_word(SpeechSeconds(1.5)), None);
    assert_eq!(
        timing.until_next(SpeechSeconds(1.5)),
        None,
        "only news can tell"
    );
    timing.add_words(&marks("one", &[("one", 0.9)]));
    assert_eq!(timing.until_next(SpeechSeconds(1.5)), Some(Duration::ZERO));
    assert!(timing.take_due_word(SpeechSeconds(1.5)).is_some());
    assert_eq!(timing.until_next(SpeechSeconds(1.5)), None);
}

#[test]
fn sleeps_in_the_listeners_time() {
    let mut timing = Timing::new(&units("one"), 2.0);
    timing.add_words(&marks("one", &[("one", 6.0)]));
    assert_eq!(
        timing.until_next(SpeechSeconds(4.0)),
        Some(Duration::from_secs(1))
    );
    assert_eq!(timing.take_due_word(SpeechSeconds(5.98)), None);
    // 10 ms of speech are 5 ms at twice the speed.
    assert!(timing.take_due_word(SpeechSeconds(5.991)).is_some());
}

#[test]
fn long_speech_is_placed_in_stretches() {
    const TIMES: u32 = 30;
    let text = [TEXT; 30].join(" ");
    let speech = recording();
    let mut words = Vec::new();
    let mut starts = Vec::new();
    for i in 0..TIMES {
        let from = f64::from(i) * 4.0;
        let unit = usize::try_from(i).unwrap() * (TEXT.len() + 1);
        words.extend(rough_words().into_iter().map(|word| SpokenWord {
            start: word.start + unit,
            length: word.length,
            seconds: word.seconds + SpeechSeconds(from),
        }));
        starts.extend(STARTS.map(|start| start + from));
    }
    let mut timing = Timing::new(&units(&text), 1.0);
    timing.add_words(&words);
    for _ in 0..TIMES {
        timing.add_speech(&speech);
    }
    timing.set_over(TextEnd::Whole);
    assert_places(&tell_all(&mut timing), &starts, 0.08);
}
