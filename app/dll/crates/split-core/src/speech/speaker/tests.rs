//! With a network and a sound device the test steers: what the listener is told, what is asked of
//! the network, and that nothing of a stopped utterance is told or left running.

mod fake_backend;
mod listeners;

use std::sync::{Condvar, Mutex};
use std::thread;
use std::time::Duration;

use super::super::utterance::{PlaybackSettings, SpeechEvent, UtteranceId};
use super::*;
use crate::google::voices::VoiceId;
use fake_backend::{EVERYTHING, FakeBackend, PATIENCE, World};

const VOICE: VoiceId = VoiceId::Nova;

/// What the listener was told, for the test's own thread.
#[derive(Default)]
struct Diary {
    told: Mutex<Vec<SpeechReport>>,
    changed: Condvar,
}

impl Diary {
    fn write(&self, told: SpeechReport) {
        self.told.lock().unwrap().push(told);
        self.changed.notify_all();
    }

    fn read(&self) -> Vec<SpeechReport> {
        self.told.lock().unwrap().clone()
    }

    fn assert_soon(&self, expected: SpeechReport) {
        let (told, waited) = self
            .changed
            .wait_timeout_while(self.told.lock().unwrap(), PATIENCE, |told| {
                !told.contains(&expected)
            })
            .unwrap();
        assert!(!waited.timed_out(), "{expected:?} is not in {told:?}");
    }
}

struct Scene {
    world: Arc<World>,
    diary: Arc<Diary>,
    speaker: Speaker<FakeBackend>,
}

impl Scene {
    fn new() -> Self {
        let (world, diary) = (World::new(), Arc::<Diary>::default());
        let pages = Arc::clone(&diary);
        let speaker = Speaker::new(
            move |report| pages.write(*report),
            FakeBackend(Arc::clone(&world)),
        )
        .unwrap();
        Self {
            world,
            diary,
            speaker,
        }
    }

    fn speak(&self, id: i32, text: &str) {
        self.speaker.speak(asking(id, text));
    }

    fn preload(&self, text: &str) {
        self.speaker.preload(utf16(text), VOICE);
    }

    fn hold_network(&self, is_held: bool) {
        self.world.change(|shared| shared.is_network_held = is_held);
    }
}

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn asking(id: i32, text: &str) -> Utterance<VoiceId> {
    Utterance {
        id: UtteranceId(id),
        text: utf16(text),
        voice: VOICE,
        settings: PlaybackSettings {
            rate: 1.0,
            volume: 1.0,
        },
    }
}

fn report(id: i32, event: SpeechEvent) -> SpeechReport {
    SpeechReport {
        utterance: UtteranceId(id),
        event,
        text_index: 0,
        text_length: 0,
    }
}

fn start(id: i32) -> SpeechReport {
    report(id, SpeechEvent::Start)
}

fn word(id: i32, start: usize, length: usize) -> SpeechReport {
    SpeechReport {
        text_index: start,
        text_length: length,
        ..report(id, SpeechEvent::Word)
    }
}

fn end(id: i32, text_length: usize) -> SpeechReport {
    SpeechReport {
        text_index: text_length,
        ..report(id, SpeechEvent::End)
    }
}

fn error(id: i32) -> SpeechReport {
    report(id, SpeechEvent::Error)
}

fn no_sound(id: i32) -> SpeechReport {
    report(id, SpeechEvent::NoSound)
}

#[test]
fn tells_everything_once_and_in_order() {
    let scene = Scene::new();
    scene.speak(1, "One two");
    scene.diary.assert_soon(end(1, 7));
    assert_eq!(
        scene.diary.read(),
        [start(1), word(1, 0, 3), word(1, 4, 3), end(1, 7)]
    );
}

#[test]
fn tells_the_words_without_a_decoder() {
    let scene = Scene::new();
    scene.world.change(|shared| shared.is_decoder_there = false);
    scene.world.hear_until(0.1);
    scene.speak(1, "One two");
    scene.diary.assert_soon(word(1, 0, 3));
    assert_eq!(scene.diary.read().len(), 2, "the second isn't heard yet");
    scene.world.hear_until(0.55);
    scene.diary.assert_soon(word(1, 4, 3));
}

/// A Microsoft voice reads on after an error, but not where there is no sound to be had.
#[test]
fn sound_that_can_not_be_decoded_is_an_error() {
    let scene = Scene::new();
    scene
        .world
        .change(|shared| shared.is_sound_undecodable = true);
    scene.speak(1, "One two");
    scene.diary.assert_soon(error(1));

    let scene = Scene::new();
    scene.world.change(|shared| {
        shared.is_device_there = false;
        shared.is_decoder_there = false;
    });
    scene.speak(1, "One two");
    scene.diary.assert_soon(error(1));
}

#[test]
fn says_the_parts_in_one_piece() {
    let scene = Scene::new();
    // One word to a request.
    let text = format!("{} {}", "a".repeat(400), "b".repeat(400));
    scene.world.hear_until(0.7);
    scene.speak(1, &text);
    // Asked for early.
    scene.world.assert_requested(2);
    scene.diary.assert_soon(word(1, 401, 400));
    scene.world.hear_until(EVERYTHING);
    scene.diary.assert_soon(end(1, 801));
    // So without a gap.
    assert_eq!(scene.world.read().players_made, 1);
}

#[test]
fn tells_a_word_when_it_is_heard() {
    let scene = Scene::new();
    scene.world.hear_until(0.0);
    scene.speak(1, "One two");
    scene.world.assert_requested(1);
    assert!(scene.diary.read().is_empty(), "nothing is heard yet");
    scene.world.hear_until(0.1);
    scene.diary.assert_soon(word(1, 0, 3));
    assert_eq!(scene.diary.read().len(), 2, "the second isn't heard yet");
    scene.world.hear_until(0.6);
    scene.diary.assert_soon(word(1, 4, 3));
}

#[test]
fn tells_no_word_in_a_silence() {
    let scene = Scene::new();
    // The second word is due at 0.5, but its voice comes at 0.8.
    scene.world.change(|shared| shared.late_bytes = 2400);
    scene.world.hear_until(0.7);
    scene.speak(1, "One two");
    scene.diary.assert_soon(word(1, 0, 3));
    thread::sleep(Duration::from_millis(50));
    assert_eq!(scene.diary.read().len(), 2, "waits for its sound");
    scene.world.hear_until(0.9);
    scene.diary.assert_soon(word(1, 4, 3));
}

#[test]
fn pauses_and_resumes() {
    let scene = Scene::new();
    scene.world.hear_until(0.1);
    // A pause before it means nothing.
    scene.speaker.pause();
    scene.speak(1, "One two");
    scene.diary.assert_soon(word(1, 0, 3));
    scene.speaker.pause();
    scene.world.assert_soon("paused", |shared| shared.is_paused);
    scene.speaker.resume();
    scene
        .world
        .assert_soon("resumed", |shared| !shared.is_paused);
    scene.world.hear_until(EVERYTHING);
    scene.diary.assert_soon(end(1, 7));
}

#[test]
fn stops_at_once() {
    let scene = Scene::new();
    scene.hold_network(true);
    scene.world.hear_until(0.1);
    scene.speak(1, "One two");
    scene.diary.assert_soon(word(1, 0, 3));
    scene.speaker.stop();
    let told_count = scene.diary.read().len();
    scene.world.hear_until(EVERYTHING);
    scene.hold_network(false);
    scene.speak(2, "Three");
    scene.diary.assert_soon(end(2, 5));
    assert_eq!(scene.diary.read().len(), told_count + 3, "no more of it");
    scene.speaker.stop();
    scene.speaker.stop();
}

#[test]
fn replaces_what_is_said() {
    let scene = Scene::new();
    scene.hold_network(true);
    scene.speak(1, "One two");
    scene.diary.assert_soon(word(1, 0, 3));
    scene.speak(2, "Three");
    // The old request ends.
    scene.world.assert_requested(2);
    scene.hold_network(false);
    scene.diary.assert_soon(end(2, 5));
    assert_eq!(
        scene.diary.read(),
        [start(1), word(1, 0, 3), start(2), word(2, 0, 5), end(2, 5)]
    );
}

#[test]
fn says_a_preloaded_text() {
    let scene = Scene::new();
    scene.world.hear_until(0.1);
    scene.speak(1, "One");
    scene.preload("Two");
    scene.world.assert_requested(2);
    scene.world.hear_until(EVERYTHING);
    // The first undisturbed.
    scene.diary.assert_soon(end(1, 3));
    scene.speak(2, "Two");
    scene.diary.assert_soon(end(2, 3));
    assert_eq!(scene.world.read().requests, ["One", "Two"]);
}

#[test]
fn says_a_preloaded_text_still_arriving() {
    let scene = Scene::new();
    scene.hold_network(true);
    scene.preload("One two");
    scene.world.assert_requested(1);
    scene.speak(1, "One two");
    scene.diary.assert_soon(word(1, 0, 3));
    scene.hold_network(false);
    scene.diary.assert_soon(end(1, 7));
    assert_eq!(scene.world.read().requests.len(), 1);
}

#[test]
fn drops_a_preloaded_text() {
    let scene = Scene::new();
    scene.hold_network(true);
    scene.preload("One two");
    scene.world.assert_requested(1);
    scene.speak(1, "Three");
    // The first request ends.
    scene.world.assert_requested(2);
    scene.hold_network(false);
    scene.diary.assert_soon(end(1, 5));
}

#[test]
fn a_text_that_breaks_off_is_an_error_after_what_there_was() {
    let scene = Scene::new();
    scene.world.change(|shared| shared.broken = Some("One two"));
    scene.speak(1, "One two");
    scene.diary.assert_soon(error(1));
    assert_eq!(scene.diary.read(), [start(1), word(1, 0, 3), error(1)]);
    assert_eq!(scene.world.read().requests.len(), 1, "no second try");
}

#[test]
fn a_panicking_fetch_is_an_error_and_the_next_text_is_said() {
    let scene = Scene::new();
    scene.world.change(|shared| shared.panicking = Some("One"));
    scene.speak(1, "One");
    scene.diary.assert_soon(error(1));
    scene.speak(2, "Two");
    scene.diary.assert_soon(end(2, 3));
}

#[test]
fn tells_when_it_cannot_play() {
    let scene = Scene::new();
    scene.world.hear_until(0.1);
    scene.speak(1, "One two");
    scene.diary.assert_soon(word(1, 0, 3));
    scene.world.change(|shared| shared.is_device_there = false);
    scene.diary.assert_soon(no_sound(1));
    scene.speak(2, "Three");
    scene.diary.assert_soon(no_sound(2));
}

#[test]
fn ends_while_fetching() {
    let scene = Scene::new();
    scene.hold_network(true);
    scene.speak(1, "One two");
    scene.preload("Three");
    scene.diary.assert_soon(word(1, 0, 3));
    drop(scene.speaker);
    assert_eq!(scene.world.read().players_left, 0);
    assert_eq!(Arc::strong_count(&scene.world), 1, "its threads are gone");
}
