//! Listeners that do more than write down what they are told.

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::{OnceLock, mpsc};
use std::thread;
use std::time::Duration;

use super::fake_backend::{FakeBackend, PATIENCE, World};
use super::*;

#[test]
fn the_listener_may_call_the_speaker() {
    // Never dropped, which its own listener must not do.
    static SPEAKER: OnceLock<Speaker<FakeBackend>> = OnceLock::new();
    let diary = Arc::<Diary>::default();
    let pages = Arc::clone(&diary);
    let speaker = Speaker::new(
        move |report| {
            pages.write(*report);
            let speaker = SPEAKER.get().unwrap();
            if *report == word(1, 0, 3) {
                speaker.speak(asking(2, "Three"));
            }
            if *report == end(2, 5) {
                speaker.stop();
            }
        },
        FakeBackend(World::new()),
    )
    .unwrap();
    SPEAKER.get_or_init(|| speaker).speak(asking(1, "One two"));
    diary.assert_soon(end(2, 5));
    assert_eq!(
        diary.read(),
        [start(1), word(1, 0, 3), start(2), word(2, 0, 5), end(2, 5)]
    );
}

/// The next utterance is still said after a bug while telling one.
#[test]
fn a_panic_ends_only_its_utterance() {
    let diary = Arc::<Diary>::default();
    let pages = Arc::clone(&diary);
    let speaker = Speaker::new(
        move |report| {
            pages.write(*report);
            assert_ne!(*report, word(1, 0, 3), "a bug of the listener");
        },
        FakeBackend(World::new()),
    )
    .unwrap();
    speaker.speak(asking(1, "One two"));
    diary.assert_soon(error(1));
    speaker.speak(asking(2, "Three"));
    diary.assert_soon(end(2, 5));
    assert_eq!(diary.read()[..3], [start(1), word(1, 0, 3), error(1)]);
}

#[test]
fn stop_waits_for_a_call_under_way() {
    let (called, calls) = mpsc::channel();
    let is_call_over = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&is_call_over);
    let speaker = Speaker::new(
        move |_| {
            called.send(()).unwrap();
            thread::sleep(Duration::from_millis(50));
            flag.store(true, Ordering::SeqCst);
        },
        FakeBackend(World::new()),
    )
    .unwrap();
    speaker.speak(asking(1, "One two"));
    calls.recv_timeout(PATIENCE).unwrap();
    speaker.stop();
    assert!(is_call_over.load(Ordering::SeqCst));
}

/// Orders as fast as they can be given: what is told is of the utterance spoken last, whatever the
/// threads were doing.
#[test]
fn tells_nothing_of_an_old_utterance() {
    const ROUNDS: i32 = 3000;
    let world = World::new();
    let spoken_id = Arc::new(AtomicI32::new(0));
    let stray_count = Arc::new(AtomicU32::new(0));
    let (newest, strays) = (Arc::clone(&spoken_id), Arc::clone(&stray_count));
    let speaker = Speaker::new(
        move |report| {
            if report.utterance.0 < newest.load(Ordering::SeqCst) {
                strays.fetch_add(1, Ordering::SeqCst);
            }
        },
        FakeBackend(Arc::clone(&world)),
    )
    .unwrap();
    for i in 1..=ROUNDS {
        speaker.speak(asking(i, "One two three"));
        spoken_id.store(i, Ordering::SeqCst);
        if i % 3 == 0 {
            speaker.preload(utf16("One two three"), VOICE);
        }
        if i % 7 == 0 {
            speaker.pause();
            speaker.resume();
        }
        if i % 4 == 0 {
            speaker.stop();
            spoken_id.store(i + 1, Ordering::SeqCst);
        }
    }
    drop(speaker);
    assert_eq!(stray_count.load(Ordering::SeqCst), 0);
    assert_eq!(world.read().players_left, 0);
}
