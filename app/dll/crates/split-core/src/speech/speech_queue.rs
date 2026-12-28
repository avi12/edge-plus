//! What is being said, what will be said next, and which of them needs its next part from the
//! network now.

use std::collections::VecDeque;
use std::time::Duration;

use super::SpeechSeconds;
use super::recording::Recording;
use super::utterance::{PlaybackSettings, Utterance, UtteranceId};
use super::voice::Voice;

#[cfg(test)]
mod tests;

const MOST_PRELOADED: usize = 2;

/// The sound to have ready. It outlasts the slowest answer, which the client gives 5 seconds.
const READY_SOUND: Duration = Duration::from_secs(20);

/// How the playing of an utterance came out.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum PlaybackEnd {
    NotYet,
    Heard,
    /// This computer stopped playing it.
    Lost,
}

/// Tells apart two recordings of the same text.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct RecordingId(u64);

/// Tells apart two utterances the caller gave the same id.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct SpeechId(u64);

/// The utterance being said.
pub(super) struct CurrentSpeech<V> {
    pub(super) id: SpeechId,
    pub(super) utterance_id: UtteranceId,
    pub(super) settings: PlaybackSettings,
    recording_id: RecordingId,
    pub(super) recording: Recording<V>,
    pub(super) is_begun: bool,
    pub(super) is_paused: bool,
    pub(super) heard_seconds: SpeechSeconds,
    pub(super) end: PlaybackEnd,
}

impl<V: Voice> CurrentSpeech<V> {
    /// How far into it the next part has to be asked for; None when no part is left.
    pub(super) fn refill_at(&self) -> Option<SpeechSeconds> {
        let ready = READY_SOUND.as_secs_f64() * self.settings.rate;
        self.recording
            .has_part_left()
            .then(|| SpeechSeconds(self.recording.seconds_arrived().0 - ready))
    }
}

struct Preloaded<V> {
    id: RecordingId,
    recording: Recording<V>,
    /// Not since the reader stopped.
    is_wanted: bool,
}

pub(super) struct SpeechQueue<V> {
    current: Option<CurrentSpeech<V>>,
    preloaded: VecDeque<Preloaded<V>>,
    last_id: u64,
}

impl<V> Default for SpeechQueue<V> {
    fn default() -> Self {
        Self {
            current: None,
            preloaded: VecDeque::new(),
            last_id: 0,
        }
    }
}

impl<V: Voice> SpeechQueue<V> {
    /// Replaces what is being said. A preloaded text is said from what is there of it; the ones
    /// before it were passed over. One whose part is just arriving makes way for a text that still
    /// has to be asked for.
    pub(super) fn speak(&mut self, utterance: Utterance<V>) {
        let (recording_id, recording) = self
            .take_preloaded(&utterance.text, utterance.voice)
            .unwrap_or_else(|| {
                let recording = Recording::new(utterance.text, utterance.voice);
                (RecordingId(self.new_id()), recording)
            });
        if recording.has_part_left() {
            self.preloaded
                .retain(|preloaded| !preloaded.recording.is_part_arriving());
        }
        let PlaybackSettings { rate, volume } = utterance.settings;
        let is_rate_set = rate > 0.0;
        let is_volume_set = volume >= 0.0;
        self.current = Some(CurrentSpeech {
            id: SpeechId(self.new_id()),
            utterance_id: utterance.id,
            settings: PlaybackSettings {
                rate: if is_rate_set { rate } else { 1.0 },
                volume: if is_volume_set { volume } else { 1.0 },
            },
            recording_id,
            recording,
            is_begun: false,
            is_paused: false,
            heard_seconds: SpeechSeconds::default(),
            end: PlaybackEnd::NotYet,
        });
    }

    /// The text will be said after the ones preloaded before it.
    pub(super) fn preload(&mut self, text: Vec<u16>, voice: V) {
        let known = self
            .find_preloaded(&text, voice)
            .and_then(|place| self.preloaded.remove(place));
        if let Some(known) = known {
            self.preloaded.push_back(Preloaded {
                is_wanted: true,
                ..known
            });
            return;
        }
        if self.preloaded.len() == MOST_PRELOADED {
            self.preloaded.pop_front();
        }
        let id = RecordingId(self.new_id());
        self.preloaded.push_back(Preloaded {
            id,
            recording: Recording::new(text, voice),
            is_wanted: true,
        });
    }

    /// Keeps what is there of the preloaded texts, for a reader who jumps to the next one or goes
    /// on, but asks for nothing more of them until they are preloaded or spoken again.
    pub(super) fn stop(&mut self) {
        self.current = None;
        self.preloaded
            .retain(|preloaded| preloaded.recording.has_begun());
        for preloaded in &mut self.preloaded {
            preloaded.is_wanted = false;
        }
    }

    pub(super) fn finish_current(&mut self) {
        self.current = None;
    }

    pub(super) fn clear(&mut self) {
        self.current = None;
        self.preloaded.clear();
    }

    /// A preloaded text that couldn't be read is asked for anew once it is spoken.
    pub(super) fn forget_failed(&mut self) {
        self.preloaded
            .retain(|preloaded| !preloaded.recording.has_failed());
    }

    pub(super) fn current_mut(&mut self) -> Option<&mut CurrentSpeech<V>> {
        self.current.as_mut()
    }

    /// The utterance `id`, as long as it is the one being said.
    pub(super) fn said_mut(&mut self, id: SpeechId) -> Option<&mut CurrentSpeech<V>> {
        self.current.as_mut().filter(|current| current.id == id)
    }

    pub(super) fn is_being_said(&self, id: RecordingId) -> bool {
        self.current
            .as_ref()
            .is_some_and(|current| current.recording_id == id)
    }

    /// Whether anybody still wants it.
    pub(super) fn holds(&self, id: RecordingId) -> bool {
        self.is_being_said(id) || self.preloaded.iter().any(|preloaded| preloaded.id == id)
    }

    /// None once nobody wants it any more.
    pub(super) fn recording_mut(&mut self, id: RecordingId) -> Option<&mut Recording<V>> {
        if let Some(current) = &mut self.current
            && current.recording_id == id
        {
            return Some(&mut current.recording);
        }
        self.preloaded
            .iter_mut()
            .find(|preloaded| preloaded.id == id)
            .map(|preloaded| &mut preloaded.recording)
    }

    /// None when nothing is needed. What is being said comes first: no other text is asked for
    /// until its last part has arrived.
    pub(super) fn next_to_fetch(&self) -> Option<RecordingId> {
        if let Some(current) = &self.current
            && let Some(refill_at) = current.refill_at()
        {
            let is_running_low = current.heard_seconds >= refill_at;
            return is_running_low.then_some(current.recording_id);
        }
        self.preloaded
            .iter()
            .find(|preloaded| {
                preloaded.is_wanted
                    && preloaded.recording.has_part_left()
                    && preloaded.recording.seconds_arrived().0 < READY_SOUND.as_secs_f64()
            })
            .map(|preloaded| preloaded.id)
    }

    fn new_id(&mut self) -> u64 {
        self.last_id += 1;
        self.last_id
    }

    fn find_preloaded(&self, text: &[u16], voice: V) -> Option<usize> {
        self.preloaded
            .iter()
            .position(|preloaded| preloaded.recording.is_of(text, voice))
    }

    fn take_preloaded(&mut self, text: &[u16], voice: V) -> Option<(RecordingId, Recording<V>)> {
        let place = self.find_preloaded(text, voice)?;
        let found = self.preloaded.drain(..=place).next_back()?;
        Some((found.id, found.recording))
    }
}
