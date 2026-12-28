//! Words of a service that says nothing about when it says them.

use super::*;
use crate::speech::recording::UntimedWord;

/// All words of `text`, said once `not_before` is over.
fn untimed(text: &str, start: usize, not_before: f64) -> Vec<UntimedWord> {
    let text = units(text);
    words_in(&text, 0..text.len())
        .into_iter()
        .map(|word| UntimedWord {
            place: TextRange {
                start: start + word.start,
                end: start + word.end,
            },
            not_before: SpeechSeconds(not_before),
        })
        .collect()
}

#[test]
fn finds_the_words_by_the_sound_alone() {
    let mut timing = Timing::new(&units(TEXT), 1.0);
    timing.add_untimed_words(&untimed(TEXT, 0, 0.0));
    assert_eq!(
        timing.until_next(SpeechSeconds(0.0)),
        None,
        "only news can tell"
    );
    timing.add_speech(&recording());
    timing.set_over(TextEnd::Whole);
    assert_places(&tell_all(&mut timing), &STARTS, 0.06);
}

#[test]
fn finds_them_while_the_sound_arrives() {
    let speech = recording();
    let mut timing = Timing::new(&units(TEXT), 1.0);
    timing.add_untimed_words(&untimed(TEXT, 0, 0.0));
    let mut told = Vec::new();
    // Two seconds ahead of the listener.
    let ahead = 2_000 * MILLISECOND;
    timing.add_speech(&speech[..ahead]);
    for (i, piece) in speech[ahead..].chunks(20 * MILLISECOND).enumerate() {
        let position = SpeechSeconds(0.02 * f64::from(u32::try_from(i).unwrap()));
        told.extend(std::iter::from_fn(|| timing.take_due_word(position)));
        timing.add_speech(piece);
    }
    timing.set_over(TextEnd::Whole);
    told.extend(tell_all(&mut timing));
    assert_places(&told, &STARTS, 0.08);
}

#[test]
fn the_words_of_a_request_wait_for_its_speech() {
    let text = [TEXT, TEXT].join(" ");
    let mut timing = Timing::new(&units(&text), 1.0);
    timing.add_untimed_words(&untimed(TEXT, 0, 0.0));
    timing.add_speech(&recording());
    timing.add_untimed_words(&untimed(TEXT, TEXT.len() + 1, 4.0));
    timing.add_speech(&recording());
    timing.set_over(TextEnd::Whole);
    let starts = [STARTS, STARTS.map(|start| start + 4.0)].concat();
    assert_places(&tell_all(&mut timing), &starts, 0.06);
}

#[test]
fn a_text_that_broke_off_tells_no_more_than_was_said() {
    let text = [TEXT; 8].join(" ");
    let mut timing = Timing::new(&units(&text), 1.0);
    timing.add_untimed_words(&untimed(&text, 0, 0.0));
    timing.add_speech(&recording());
    timing.set_over(TextEnd::BrokenOff);
    let told = tell_all(&mut timing);
    assert!((6..=9).contains(&told.len()), "{}", told.len());
    assert_places(&told[..5], &STARTS[..5], 0.08);
}

#[test]
fn no_sound_no_words() {
    let mut timing = Timing::new(&units(TEXT), 1.0);
    timing.add_untimed_words(&untimed(TEXT, 0, 0.0));
    timing.set_over(TextEnd::Whole);
    assert_eq!(tell_all(&mut timing), []);
}

#[test]
fn long_speech_is_followed_to_its_end() {
    const TIMES: u32 = 15;
    let text = [TEXT; 15].join(" ");
    let mut timing = Timing::new(&units(&text), 1.0);
    timing.add_untimed_words(&untimed(&text, 0, 0.0));
    for _ in 0..TIMES {
        timing.add_speech(&recording());
    }
    timing.set_over(TextEnd::Whole);
    let starts: Vec<f64> = (0..TIMES)
        .flat_map(|i| STARTS.map(|start| start + 4.0 * f64::from(i)))
        .collect();
    assert_places(&tell_all(&mut timing), &starts, 0.08);
}
