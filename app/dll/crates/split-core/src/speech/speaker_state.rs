//! What the speaker's callers, the thread that fetches and the thread that tells about the speech
//! share, behind one lock. Nobody calls out or waits for anything but the others' next word while
//! holding it.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, ThreadId};
use std::time::Duration;

use super::SpeechSeconds;
use super::SpokenWord;
use super::recording::{ArrivedSpeech, Recording};
use super::speech_queue::{PlaybackEnd, RecordingId, SpeechId, SpeechQueue};
use super::utterance::{PlaybackSettings, SpeechEvent, Utterance, UtteranceId};
use super::voice::Voice;
use crate::audio::sound_format::SoundFormat;
use crate::google::text_chunks::TextChunk;
use crate::google::words::TextRange;
use crate::stop::{StopSource, StopToken};

/// One request to make.
pub(super) struct PartToFetch<V> {
    pub(super) part: TextChunk,
    pub(super) voice: V,
    /// Stopped when nobody wants the recording any more.
    pub(super) stop: StopToken,
}

/// An utterance nobody follows yet.
pub(super) struct SpeechToSay {
    pub(super) id: SpeechId,
    pub(super) utterance_id: UtteranceId,
    pub(super) text: Arc<[u16]>,
    pub(super) settings: PlaybackSettings,
    pub(super) format: SoundFormat,
}

/// What the telling thread finds out about the utterance it follows.
pub(super) struct SpeechNews {
    /// Which news this is, to wait for the ones after it.
    pub(super) number: u64,
    pub(super) arrived: ArrivedSpeech,
    pub(super) arrived_seconds: SpeechSeconds,
    /// Whether nothing more will arrive.
    pub(super) is_over: bool,
    /// Where more has to be asked for.
    pub(super) refill_at: Option<SpeechSeconds>,
    pub(super) has_failed: bool,
    pub(super) is_paused: bool,
    pub(super) end: PlaybackEnd,
}

pub(super) struct SpeakerState<V> {
    shared: Mutex<Shared<V>>,
    part_wanted: Condvar,
    news_came: Condvar,
    told: Condvar,
}

struct Shared<V> {
    queue: SpeechQueue<V>,
    news_number: u64,
    is_closed: bool,
    fetching: Option<Fetching>,
    /// The thread that is calling the listener.
    teller: Option<ThreadId>,
}

/// The recording whose part is being fetched, and what ends that.
struct Fetching {
    recording: RecordingId,
    stop: StopSource,
}

/// The listener is being called until this is dropped.
#[must_use = "callers wait for the listener only while this lives"]
pub(super) struct Telling<'state, V: Voice>(&'state SpeakerState<V>);

impl<V: Voice> Drop for Telling<'_, V> {
    fn drop(&mut self) {
        self.0.lock().teller = None;
        self.0.told.notify_all();
    }
}

impl<V> Default for SpeakerState<V> {
    fn default() -> Self {
        Self {
            shared: Mutex::new(Shared {
                queue: SpeechQueue::default(),
                news_number: 0,
                is_closed: false,
                fetching: None,
                teller: None,
            }),
            part_wanted: Condvar::new(),
            news_came: Condvar::new(),
            told: Condvar::new(),
        }
    }
}

impl<V: Voice> Shared<V> {
    fn begin_part(&mut self) -> Option<PartToFetch<V>> {
        let id = self.queue.next_to_fetch()?;
        let recording = self.queue.recording_mut(id)?;
        let part = recording.begin_part()?;
        let voice = recording.voice();
        let source = StopSource::new();
        let stop = source.token();
        self.fetching = Some(Fetching {
            recording: id,
            stop: source,
        });
        Some(PartToFetch { part, voice, stop })
    }

    fn begin_speech(&mut self) -> Option<SpeechToSay> {
        let current = self.queue.current_mut()?;
        if current.is_begun {
            return None;
        }
        current.is_begun = true;
        Some(SpeechToSay {
            id: current.id,
            utterance_id: current.utterance_id,
            text: Arc::clone(current.recording.text()),
            settings: current.settings,
            format: current.recording.voice().sound_format(),
        })
    }

    /// What ends the request nobody wants any more.
    fn unwanted_fetch(&self) -> Option<StopSource> {
        let fetching = self.fetching.as_ref()?;
        (!self.queue.holds(fetching.recording)).then(|| fetching.stop.clone())
    }

    /// False when the utterance was stopped or replaced.
    fn take_turn(&mut self, id: SpeechId) -> bool {
        let is_still_said = self.queue.said_mut(id).is_some();
        if is_still_said {
            self.teller = Some(thread::current().id());
        }
        is_still_said
    }
}

/// The callers' side.
impl<V: Voice> SpeakerState<V> {
    pub(super) fn speak(&self, utterance: Utterance<V>) {
        self.change(|shared| shared.queue.speak(utterance));
        self.wait_until_told();
    }

    pub(super) fn preload(&self, text: Vec<u16>, voice: V) {
        self.change(|shared| shared.queue.preload(text, voice));
    }

    pub(super) fn stop(&self) {
        self.change(|shared| shared.queue.stop());
        self.wait_until_told();
    }

    pub(super) fn set_paused(&self, is_paused: bool) {
        self.change(|shared| {
            if let Some(current) = shared.queue.current_mut() {
                current.is_paused = is_paused;
            }
        });
    }

    /// Drops everything and ends both threads.
    pub(super) fn close(&self) {
        self.change(|shared| {
            shared.is_closed = true;
            shared.queue.clear();
        });
    }
}

/// The fetching thread's side.
impl<V: Voice> SpeakerState<V> {
    /// None once the state is closed.
    pub(super) fn wait_for_part(&self) -> Option<PartToFetch<V>> {
        self.wait_for(&self.part_wanted, Shared::begin_part)
    }

    /// Of the part being fetched, as are the three below.
    pub(super) fn add_sound(&self, sound: &[u8]) {
        self.change_fetched(|recording| recording.add_sound(sound));
    }

    pub(super) fn add_word(&self, word: SpokenWord) {
        self.change_fetched(|recording| recording.add_word(word));
    }

    pub(super) fn add_untimed_words(&self, words: &[TextRange]) {
        self.change_fetched(|recording| recording.add_untimed_words(words));
    }

    pub(super) fn end_part(&self, is_complete: bool) {
        {
            let mut shared = self.lock();
            if let Some(fetching) = shared.fetching.take()
                && let Some(recording) = shared.queue.recording_mut(fetching.recording)
            {
                recording.end_part(is_complete);
            }
            shared.queue.forget_failed();
            shared.news_number += 1;
        }
        self.news_came.notify_all();
    }
}

/// The telling thread's side.
impl<V: Voice> SpeakerState<V> {
    /// The next utterance nobody follows yet; None once the state is closed.
    pub(super) fn wait_for_speech(&self) -> Option<SpeechToSay> {
        self.wait_for(&self.news_came, Shared::begin_speech)
    }

    /// None once the utterance was stopped or replaced.
    pub(super) fn take_news(&self, id: SpeechId) -> Option<SpeechNews> {
        let mut shared = self.lock();
        let number = shared.news_number;
        let speech = shared.queue.said_mut(id)?;
        Some(SpeechNews {
            number,
            arrived: speech.recording.take(),
            arrived_seconds: speech.recording.seconds_arrived(),
            is_over: speech.recording.is_over(),
            refill_at: speech.refill_at(),
            has_failed: speech.recording.has_failed(),
            is_paused: speech.is_paused,
            end: speech.end,
        })
    }

    pub(super) fn report_heard(&self, id: SpeechId, seconds: SpeechSeconds) {
        let is_part_wanted = {
            let mut shared = self.lock();
            if let Some(speech) = shared.queue.said_mut(id) {
                speech.heard_seconds = seconds;
            }
            shared.queue.next_to_fetch().is_some()
        };
        if is_part_wanted {
            self.part_wanted.notify_one();
        }
    }

    pub(super) fn report_end(&self, id: SpeechId, end: PlaybackEnd) {
        {
            let mut shared = self.lock();
            let Some(speech) = shared.queue.said_mut(id) else {
                return;
            };
            speech.end = end;
            shared.news_number += 1;
        }
        self.news_came.notify_all();
    }

    /// Returns at news after `number`, or once `at_most` is over.
    pub(super) fn wait_for_news(&self, number: u64, at_most: Option<Duration>) {
        let is_no_news = |shared: &mut Shared<V>| shared.news_number == number;
        let shared = self.lock();
        // Whatever ended the wait, the caller looks at where things stand.
        match at_most {
            Some(at_most) => drop(
                self.news_came
                    .wait_timeout_while(shared, at_most, is_no_news),
            ),
            None => drop(self.news_came.wait_while(shared, is_no_news)),
        }
    }

    /// None when the utterance was stopped or replaced: then nothing may be told about it. After
    /// the last event nothing is being said any more.
    pub(super) fn begin_telling(&self, id: SpeechId, event: SpeechEvent) -> Option<Telling<'_, V>> {
        let is_still_said = if event.is_last() {
            self.change(|shared| {
                let is_still_said = shared.take_turn(id);
                if is_still_said {
                    shared.queue.finish_current();
                }
                is_still_said
            })
        } else {
            self.lock().take_turn(id)
        };
        // Lazily: a `Telling` made and dropped here would end one that isn't there.
        is_still_said.then(|| Telling(self))
    }
}

impl<V: Voice> SpeakerState<V> {
    fn lock(&self) -> MutexGuard<'_, Shared<V>> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change<T>(&self, edit: impl FnOnce(&mut Shared<V>) -> T) -> T {
        let (result, unwanted) = {
            let mut shared = self.lock();
            let result = edit(&mut shared);
            shared.news_number += 1;
            (result, shared.unwanted_fetch())
        };
        // Out of the lock: a stop runs the callbacks of what it ends.
        if let Some(unwanted) = unwanted {
            unwanted.stop();
        }
        self.news_came.notify_all();
        self.part_wanted.notify_one();
        result
    }

    fn change_fetched(&self, edit: impl FnOnce(&mut Recording<V>)) {
        {
            let mut shared = self.lock();
            let Some(id) = shared.fetching.as_ref().map(|fetching| fetching.recording) else {
                return;
            };
            if let Some(recording) = shared.queue.recording_mut(id) {
                edit(recording);
            }
            if !shared.queue.is_being_said(id) {
                return;
            }
            shared.news_number += 1;
        }
        self.news_came.notify_all();
    }

    /// Sleeps until `take` finds something; None once the state is closed.
    fn wait_for<T>(
        &self,
        signal: &Condvar,
        take: impl Fn(&mut Shared<V>) -> Option<T>,
    ) -> Option<T> {
        let mut shared = self.lock();
        while !shared.is_closed {
            let found = take(&mut shared);
            if found.is_some() {
                return found;
            }
            shared = signal.wait(shared).unwrap_or_else(PoisonError::into_inner);
        }
        None
    }

    /// With this, no event of a stopped utterance comes after `stop` returned. A listener that
    /// calls the speaker doesn't wait for itself.
    fn wait_until_told(&self) {
        let this_thread = thread::current().id();
        let is_other_telling =
            |shared: &mut Shared<V>| shared.teller.is_some_and(|teller| teller != this_thread);
        drop(self.told.wait_while(self.lock(), is_other_telling));
    }
}
