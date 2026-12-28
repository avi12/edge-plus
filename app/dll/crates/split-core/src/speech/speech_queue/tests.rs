use super::*;
use crate::audio::sound_format::MP3_BYTES_PER_SECOND;
use crate::google::voices::VoiceId;

const VOICE: VoiceId = VoiceId::Nova;

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Two requests long.
fn long_text() -> String {
    "a".repeat(800)
}

fn asking(text: &str) -> Utterance<VoiceId> {
    Utterance {
        id: UtteranceId(1),
        text: utf16(text),
        voice: VOICE,
        settings: PlaybackSettings {
            rate: 1.0,
            volume: 1.0,
        },
    }
}

fn arrive(recording: &mut Recording<VoiceId>, seconds: usize) {
    recording.begin_part().unwrap();
    let bytes_per_second = usize::try_from(MP3_BYTES_PER_SECOND).unwrap();
    recording.add_sound(&vec![0; seconds * bytes_per_second]);
    recording.end_part(true);
}

impl SpeechQueue<VoiceId> {
    fn preload_text(&mut self, text: &str) {
        self.preload(utf16(text), VOICE);
    }

    fn said(&self) -> &CurrentSpeech<VoiceId> {
        self.current.as_ref().unwrap()
    }

    fn arrive_current(&mut self, seconds: usize) {
        arrive(&mut self.current_mut().unwrap().recording, seconds);
    }

    /// The part asked for next arrives.
    fn arrive_next(&mut self, seconds: usize) -> RecordingId {
        let next = self.next_to_fetch().unwrap();
        arrive(self.recording_mut(next).unwrap(), seconds);
        next
    }

    fn is_next(&mut self, text: &str) -> bool {
        let next = self.next_to_fetch().unwrap();
        self.recording_mut(next).unwrap().is_of(&utf16(text), VOICE)
    }
}

#[test]
fn what_is_being_said_comes_first() {
    let mut queue = SpeechQueue::default();
    assert_eq!(queue.next_to_fetch(), None);
    queue.speak(asking(&long_text()));
    queue.preload_text("next");
    let current = queue.said().recording_id;
    assert_eq!(queue.next_to_fetch(), Some(current));

    queue.arrive_current(34);
    assert_eq!(queue.next_to_fetch(), None, "no other text gets between");
    assert_eq!(queue.said().refill_at(), Some(SpeechSeconds(14.0)));
    queue.current_mut().unwrap().heard_seconds = SpeechSeconds(13.9);
    assert_eq!(queue.next_to_fetch(), None);
    queue.current_mut().unwrap().heard_seconds = SpeechSeconds(14.0);
    assert_eq!(queue.next_to_fetch(), Some(current));

    queue.arrive_current(20);
    assert_eq!(queue.said().refill_at(), None, "no part left");
    assert!(queue.is_next("next"));
    queue.arrive_next(1);
    assert_eq!(queue.next_to_fetch(), None, "all there");
}

#[test]
fn twice_as_fast_needs_twice_as_much() {
    let mut queue = SpeechQueue::default();
    queue.speak(Utterance {
        settings: PlaybackSettings {
            rate: 2.0,
            volume: 1.0,
        },
        ..asking(&long_text())
    });
    queue.arrive_current(60);
    assert_eq!(queue.said().refill_at(), Some(SpeechSeconds(20.0)));
}

#[test]
fn the_start_of_a_long_preloaded_text_is_enough() {
    let mut queue = SpeechQueue::default();
    queue.preload_text(&long_text());
    let preloaded = queue.arrive_next(20);
    assert_eq!(queue.next_to_fetch(), None);
    queue.speak(asking(&long_text()));
    assert_eq!(queue.said().recording_id, preloaded, "is taken over");
    assert_eq!(queue.next_to_fetch(), Some(preloaded), "goes on");
}

#[test]
fn keeps_at_most_two_preloaded_texts() {
    let mut queue = SpeechQueue::default();
    queue.preload_text("one");
    let one = queue.next_to_fetch().unwrap();
    queue.preload_text("one");
    queue.preload_text("two");
    assert_eq!(queue.next_to_fetch(), Some(one), "one text is kept once");
    queue.preload_text("three");
    assert!(!queue.holds(one), "the oldest goes");
    assert!(queue.is_next("two"));
}

#[test]
fn speaking_passes_over_the_texts_before() {
    let mut queue = SpeechQueue::default();
    queue.preload_text("one");
    queue.preload_text("two");
    let one = queue.next_to_fetch().unwrap();
    queue.speak(asking("two"));
    assert!(!queue.holds(one));
}

#[test]
fn another_voice_is_another_recording() {
    let mut queue = SpeechQueue::default();
    queue.preload_text("three");
    queue.speak(Utterance {
        voice: VoiceId::Lyra,
        ..asking("three")
    });
    assert_eq!(queue.said().recording.voice(), VoiceId::Lyra);
    queue.arrive_current(1);
    assert!(queue.is_next("three"), "and doesn't replace it");
}

/// The parts of a long paragraph are spoken one after the other, and at the start of each the
/// paragraph after it is preloaded again.
#[test]
fn preloading_again_moves_a_text_to_the_end() {
    let mut queue = SpeechQueue::default();
    queue.preload_text("part");
    queue.preload_text("next");
    queue.arrive_next(1);
    let next = queue.arrive_next(1);
    queue.speak(asking("part"));
    queue.preload_text("last part");
    queue.preload_text("next");
    assert!(queue.is_next("last part"), "comes in between");
    queue.speak(asking("last part"));
    assert!(queue.holds(next), "what comes after it stays");
}

#[test]
fn an_arriving_preload_makes_way() {
    let mut queue = SpeechQueue::default();
    queue.preload_text("there");
    let there = queue.arrive_next(1);
    queue.preload_text("arriving");
    let arriving = queue.next_to_fetch().unwrap();
    queue.recording_mut(arriving).unwrap().begin_part().unwrap();
    queue.speak(asking("elsewhere"));
    assert!(!queue.holds(arriving), "its request ends");
    assert!(queue.holds(there), "what is there costs nothing");
}

#[test]
fn stopping_asks_for_nothing_new_but_keeps_what_is_there() {
    let mut queue = SpeechQueue::default();
    queue.speak(asking("said"));
    queue.preload_text("one");
    queue.preload_text("two");
    queue.arrive_current(1);
    queue.arrive_next(1);
    queue.stop();
    assert!(queue.current_mut().is_none() && queue.next_to_fetch().is_none());
    queue.speak(asking("one"));
    assert!(queue.said().recording.is_over());
}

#[test]
fn stopping_while_a_preload_arrives() {
    let mut queue = SpeechQueue::default();
    queue.preload_text(&long_text());
    let preloaded = queue.next_to_fetch().unwrap();
    queue
        .recording_mut(preloaded)
        .unwrap()
        .begin_part()
        .unwrap();
    queue.stop();
    queue.recording_mut(preloaded).unwrap().end_part(true);
    assert!(queue.holds(preloaded), "what was asked for is kept");
    assert_eq!(queue.next_to_fetch(), None, "but not its next part");
    queue.speak(asking("elsewhere"));
    queue.arrive_current(1);
    assert_eq!(queue.next_to_fetch(), None, "nor when another text is said");
    queue.preload_text(&long_text());
    assert_eq!(queue.next_to_fetch(), Some(preloaded));
}

#[test]
fn a_failed_preload_is_asked_for_when_it_is_spoken() {
    let mut queue = SpeechQueue::default();
    queue.preload_text("one");
    let failed = queue.next_to_fetch().unwrap();
    let recording = queue.recording_mut(failed).unwrap();
    recording.begin_part().unwrap();
    recording.end_part(false);
    queue.forget_failed();
    queue.speak(asking("one"));
    assert_ne!(queue.said().recording_id, failed);
}

#[test]
fn unset_settings_are_normal() {
    let settings = |rate: f64, volume: f64| {
        let mut queue = SpeechQueue::default();
        queue.speak(Utterance {
            settings: PlaybackSettings { rate, volume },
            ..asking("one")
        });
        [queue.said().settings.rate, queue.said().settings.volume]
    };
    assert_eq!(settings(-1.0, -1.0), [1.0, 1.0]);
    assert_eq!(settings(0.0, 0.0), [1.0, 0.0], "silence is a volume");
}
