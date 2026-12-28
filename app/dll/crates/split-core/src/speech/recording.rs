//! One text on its way to being speech. It is asked for part by part, and its sound and words wait
//! here until they are played.

use std::collections::VecDeque;
use std::sync::Arc;

use super::voice::Voice;
use super::{SpeechSeconds, SpokenWord};
use crate::audio::sound_format::SoundLength;
use crate::google::text_chunks::{TextChunk, split_text_starting_short};
use crate::google::words::TextRange;

/// A word that the service gives no time for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct UntimedWord {
    pub(super) place: TextRange,
    /// Where the speech of the part it belongs to starts.
    pub(super) not_before: SpeechSeconds,
}

/// All count from the start of the whole text.
#[derive(Default)]
pub(super) struct ArrivedSpeech {
    pub(super) sound: Vec<u8>,
    pub(super) words: Vec<SpokenWord>,
    pub(super) untimed_words: Vec<UntimedWord>,
}

pub(super) struct Recording<V> {
    text: Arc<[u16]>,
    voice: V,
    parts_left: VecDeque<TextChunk>,
    has_begun: bool,
    is_part_arriving: bool,
    has_failed: bool,
    part_start: usize,
    part_start_seconds: SpeechSeconds,
    length: SoundLength,
    arrived: ArrivedSpeech,
}

impl<V: Voice> Recording<V> {
    pub(super) fn new(text: Vec<u16>, voice: V) -> Self {
        Self {
            parts_left: split_text_starting_short(
                &text,
                voice.first_request(),
                voice.longest_request(),
            )
            .into(),
            text: text.into(),
            voice,
            has_begun: false,
            is_part_arriving: false,
            has_failed: false,
            part_start: 0,
            part_start_seconds: SpeechSeconds::default(),
            length: SoundLength::new(voice.sound_format()),
            arrived: ArrivedSpeech::default(),
        }
    }

    pub(super) fn is_of(&self, text: &[u16], voice: V) -> bool {
        self.voice == voice && *self.text == *text
    }

    pub(super) fn text(&self) -> &Arc<[u16]> {
        &self.text
    }

    pub(super) fn voice(&self) -> V {
        self.voice
    }

    /// Whether a part was ever asked for.
    pub(super) fn has_begun(&self) -> bool {
        self.has_begun
    }

    pub(super) fn has_part_left(&self) -> bool {
        !self.parts_left.is_empty() && !self.has_failed
    }

    pub(super) fn is_part_arriving(&self) -> bool {
        self.is_part_arriving
    }

    /// The next part, while one is left. What is added from now on is of this part.
    pub(super) fn begin_part(&mut self) -> Option<TextChunk> {
        let part = self.parts_left.pop_front()?;
        self.has_begun = true;
        self.is_part_arriving = true;
        self.part_start = part.start;
        self.part_start_seconds = self.seconds_arrived();
        Some(part)
    }

    pub(super) fn add_sound(&mut self, sound: &[u8]) {
        self.arrived.sound.extend_from_slice(sound);
        self.length.add(sound);
    }

    /// `word` counts from the start of its part.
    pub(super) fn add_word(&mut self, word: SpokenWord) {
        self.arrived.words.push(SpokenWord {
            start: self.part_start + word.start,
            length: word.length,
            seconds: self.part_start_seconds + word.seconds,
        });
    }

    /// All words of the part, counted from its start, before its sound.
    pub(super) fn add_untimed_words(&mut self, words: &[TextRange]) {
        let (start, not_before) = (self.part_start, self.part_start_seconds);
        let words = words.iter().map(|word| UntimedWord {
            place: TextRange {
                start: start + word.start,
                end: start + word.end,
            },
            not_before,
        });
        self.arrived.untimed_words.extend(words);
    }

    pub(super) fn end_part(&mut self, is_complete: bool) {
        self.is_part_arriving = false;
        self.has_failed = !is_complete;
    }

    pub(super) fn has_failed(&self) -> bool {
        self.has_failed
    }

    /// Whether nothing more will arrive.
    pub(super) fn is_over(&self) -> bool {
        !self.is_part_arriving && !self.has_part_left()
    }

    /// How much speech arrived, what was taken included.
    pub(super) fn seconds_arrived(&self) -> SpeechSeconds {
        SpeechSeconds(self.length.seconds())
    }

    /// What arrived since the last time.
    pub(super) fn take(&mut self) -> ArrivedSpeech {
        std::mem::take(&mut self.arrived)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::google::voices::VoiceId;

    const VOICE: VoiceId = VoiceId::Nova;
    const HALF_SECOND: [u8; 4000] = [0; 4000];

    fn utf16(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    fn recording_of(text: &str) -> Recording<VoiceId> {
        Recording::new(utf16(text), VOICE)
    }

    fn word(start: usize, length: usize, seconds: f64) -> SpokenWord {
        SpokenWord {
            start,
            length,
            seconds: SpeechSeconds(seconds),
        }
    }

    fn assert_seconds(SpeechSeconds(got): SpeechSeconds, want: f64) {
        assert!((got - want).abs() < 1e-9, "{got} is not {want}");
    }

    #[test]
    fn knows_its_text_and_voice() {
        let recording = recording_of("One two");
        assert!(recording.is_of(&utf16("One two"), VOICE));
        assert!(!recording.is_of(&utf16("One two"), VoiceId::Lyra));
        assert!(!recording.is_of(&utf16("One"), VOICE));
    }

    #[test]
    fn hands_one_part_over_once() {
        let mut recording = recording_of("One two");
        assert!(!recording.has_begun() && recording.has_part_left());
        assert!(!recording.is_over(), "a text not asked for isn't over");

        let part = recording.begin_part().unwrap();
        assert_eq!(part.text, utf16("One two"));
        assert_eq!(part.start, 0);
        assert!(recording.has_begun() && !recording.has_part_left());
        assert!(!recording.is_over(), "not over while it arrives");

        recording.add_sound(&HALF_SECOND);
        recording.add_word(word(4, 3, 0.25));
        assert_seconds(recording.seconds_arrived(), 0.5);
        recording.end_part(true);
        assert!(recording.is_over() && !recording.has_failed());

        let arrived = recording.take();
        assert_eq!(arrived.sound.len(), HALF_SECOND.len());
        assert_eq!(arrived.words.len(), 1);
        let rest = recording.take();
        assert!(rest.sound.is_empty() && rest.words.is_empty());
        assert_seconds(recording.seconds_arrived(), 0.5);
    }

    #[test]
    fn words_of_the_second_part_count_from_the_whole_text() {
        // Two sentences that don't fit one request.
        let mut recording = recording_of(&format!("{}. {}", "a".repeat(300), "b".repeat(300)));
        recording.begin_part().unwrap();
        recording.add_sound(&HALF_SECOND);
        recording.end_part(true);
        assert!(!recording.is_over() && recording.has_part_left());

        let part = recording.begin_part().unwrap();
        recording.add_word(word(1, 300, 0.1));
        recording.add_sound(&HALF_SECOND);
        recording.add_word(word(1, 300, 0.2));
        let words = recording.take().words;
        assert_eq!(words[0].start, part.start + 1);
        assert_seconds(words[0].seconds, 0.6);
        // Whatever arrived of its own part.
        assert_seconds(words[1].seconds, 0.7);
    }

    #[test]
    fn untimed_words_count_from_the_whole_text() {
        let mut recording = recording_of(&format!("{}. {}", "a".repeat(300), "b".repeat(300)));
        recording.begin_part().unwrap();
        recording.add_sound(&HALF_SECOND);
        recording.end_part(true);
        let part = recording.begin_part().unwrap();
        recording.add_untimed_words(&[TextRange { start: 1, end: 301 }]);
        let words = recording.take().untimed_words;
        assert_eq!(words[0].place.start, part.start + 1);
        assert_eq!(words[0].place.end, part.start + 301);
        assert_seconds(words[0].not_before, 0.5);
    }

    #[test]
    fn asks_for_no_more_after_a_failure() {
        let mut recording = recording_of(&"a".repeat(800));
        recording.begin_part().unwrap();
        recording.end_part(false);
        assert!(recording.has_failed());
        assert!(!recording.has_part_left() && recording.is_over());
    }

    #[test]
    fn a_blank_text_is_over_at_once() {
        let recording = recording_of(" \n ");
        assert!(!recording.has_part_left() && recording.is_over());
    }
}
