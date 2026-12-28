//! Speaks texts with a backend's voices. Two threads live as long as the speaker does and sleep
//! while there is nothing to do: one fetches, one request at a time, the other plays and calls the
//! listener. No call waits for the network or for the sound.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::thread::{Builder, JoinHandle};
use std::{fmt, io};

use super::SpokenWord;
use super::backend::{SpeechBackend, SpeechSink};
use super::performance::perform;
use super::speaker_state::{PartToFetch, SpeakerState};
use super::utterance::{SpeechReport, Utterance};
use super::voice::Voice;
use crate::google::words::TextRange;

#[cfg(test)]
mod tests;

/// Says one text at a time. Dropping it silences it and waits for its threads, so its own listener
/// must not drop it.
pub struct Speaker<B: SpeechBackend> {
    backend: Arc<B>,
    state: Arc<SpeakerState<B::Voice>>,
    threads: Vec<JoinHandle<()>>,
}

impl<B: SpeechBackend> Speaker<B> {
    /// A speaker that tells `listener` what becomes of each utterance.
    ///
    /// The listener is called on the speaker's own thread. [`speak`](Self::speak) and
    /// [`stop`](Self::stop) wait for a call that is under way, so it has to return soon and must
    /// never wait for the thread those come from. It may call the speaker itself.
    ///
    /// # Errors
    /// When there is no thread to be had.
    pub fn new(
        listener: impl Fn(&SpeechReport) + Send + Sync + 'static,
        backend: B,
    ) -> io::Result<Self> {
        let mut speaker = Self {
            backend: Arc::new(backend),
            state: Arc::default(),
            threads: Vec::with_capacity(2),
        };
        speaker.start("speech fetching", fetch_parts)?;
        speaker.start("speech telling", move |backend, state| {
            while let Some(speech) = state.wait_for_speech() {
                perform(backend, state, &listener, &speech);
            }
        })?;
        Ok(speaker)
    }

    /// Replaces what is being said.
    pub fn speak(&self, utterance: Utterance<B::Voice>) {
        self.state.speak(utterance);
    }

    /// Fetches the start of a text that will be spoken later, once all of what is being said has
    /// arrived. The last two are kept.
    pub fn preload(&self, text: Vec<u16>, voice: B::Voice) {
        self.state.preload(text, voice);
    }

    /// After it returns, no event of what was being said comes any more.
    pub fn stop(&self) {
        self.state.stop();
    }

    /// Silences what is being said and keeps the place.
    pub fn pause(&self) {
        self.state.set_paused(true);
    }

    /// Goes on from where it was paused.
    pub fn resume(&self) {
        self.state.set_paused(false);
    }

    fn start(
        &mut self,
        name: &str,
        work: impl FnOnce(&B, &SpeakerState<B::Voice>) + Send + 'static,
    ) -> io::Result<()> {
        let (backend, state) = (Arc::clone(&self.backend), Arc::clone(&self.state));
        let thread = Builder::new()
            .name(name.to_owned())
            .spawn(move || work(&backend, &state))?;
        self.threads.push(thread);
        Ok(())
    }
}

impl<B: SpeechBackend> Drop for Speaker<B> {
    fn drop(&mut self) {
        self.state.close();
        for thread in self.threads.drain(..) {
            // A thread that panicked has ended too, and that is all this waits for.
            drop(thread.join());
        }
    }
}

impl<B: SpeechBackend> fmt::Debug for Speaker<B> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Speaker").finish_non_exhaustive()
    }
}

/// Hands what arrives to the recording it is of.
struct Arrivals<'state, V: Voice>(&'state SpeakerState<V>);

impl<V: Voice> SpeechSink for Arrivals<'_, V> {
    fn add_audio(&mut self, sound: &[u8]) {
        self.0.add_sound(sound);
    }

    fn add_word(&mut self, word: SpokenWord) {
        self.0.add_word(word);
    }

    fn add_untimed_words(&mut self, words: &[TextRange]) {
        self.0.add_untimed_words(words);
    }
}

fn fetch_parts<B: SpeechBackend>(backend: &B, state: &SpeakerState<B::Voice>) {
    while let Some(wanted) = state.wait_for_part() {
        state.end_part(fetch(backend, state, &wanted));
    }
}

/// A panic is a text that can't be read: the utterance has to end, and the next one still has to
/// be fetched.
fn fetch<B: SpeechBackend>(
    backend: &B,
    state: &SpeakerState<B::Voice>,
    wanted: &PartToFetch<B::Voice>,
) -> bool {
    catch_unwind(AssertUnwindSafe(|| {
        let mut sink = Arrivals(state);
        backend.fetch(&wanted.part.text, wanted.voice, &mut sink, &wanted.stop)
    }))
    .unwrap_or(false)
}
