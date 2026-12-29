//! What Microsoft's servers say of the voices in Edge's own list, for the rows of Read Aloud's voice
//! box. Read once while a speaker lives, and never written down.

mod server;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Instant;
use std::{fmt, mem};

use split_core::edge_voices::request::VoiceServer;
use split_core::edge_voices::{EdgeVoices, NO_DETAILS};
use split_core::stop::{StopSource, StopToken};

use crate::log;
use crate::voice_lists::PAUSE_AFTER_FAILURE;
use server::{ListFailure, list_of};

/// Blocks until a server sent its list, or a stop is asked for.
type Fetch = dyn Fn(VoiceServer, &StopToken) -> Result<Vec<u8>, ListFailure> + Send + Sync;

/// Told on a thread of its own that there are more details now.
type Listener = dyn Fn() + Send + Sync;

struct State {
    /// With the reading thread while there is one.
    voices: EdgeVoices,
    details: String,
    failed_at: Option<Instant>,
    reading: Option<JoinHandle<()>>,
}

impl State {
    fn should_read(&self) -> bool {
        let is_known = self.voices.missing().next().is_none();
        let is_being_read = self
            .reading
            .as_ref()
            .is_some_and(|reading| !reading.is_finished());
        let is_resting = self
            .failed_at
            .is_some_and(|since| since.elapsed() < PAUSE_AFTER_FAILURE);
        !is_known && !is_being_read && !is_resting
    }
}

struct Shared {
    fetch: Box<Fetch>,
    listener: Box<Listener>,
    state: Mutex<State>,
}

/// The details of Microsoft's voices. Dropping it ends what is being read and waits for its thread,
/// so not from the listener.
pub(crate) struct EdgeVoiceDetails {
    shared: Arc<Shared>,
    stopping: StopSource,
}

impl EdgeVoiceDetails {
    /// Asks as an Edge of `edge_version` does. `listener` is told each time there are more details.
    pub(crate) fn new(edge_version: String, listener: impl Fn() + Send + Sync + 'static) -> Self {
        Self::fetched_by(
            move |server, stop| list_of(server, &edge_version, stop),
            listener,
        )
    }

    fn fetched_by(
        fetch: impl Fn(VoiceServer, &StopToken) -> Result<Vec<u8>, ListFailure> + Send + Sync + 'static,
        listener: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Self {
            shared: Arc::new(Shared {
                fetch: Box::new(fetch),
                listener: Box::new(listener),
                state: Mutex::new(State {
                    voices: EdgeVoices::default(),
                    details: NO_DETAILS.to_owned(),
                    failed_at: None,
                    reading: None,
                }),
            }),
            stopping: StopSource::new(),
        }
    }

    /// Has the servers asked that have not answered yet, unless they are being asked or one of them
    /// failed a moment ago. Returns at once.
    pub(crate) fn read(&self) {
        let mut state = self.shared.state();
        if !state.should_read() {
            return;
        }
        let shared = Arc::clone(&self.shared);
        let stop = self.stopping.token();
        state.reading = thread::Builder::new()
            .spawn(move || shared.read(&stop))
            .ok();
    }

    /// What is known by now, as an object literal of a script.
    pub(crate) fn literal(&self) -> String {
        self.shared.state().details.clone()
    }
}

impl Drop for EdgeVoiceDetails {
    fn drop(&mut self) {
        self.stopping.stop();
        let reading = self.shared.state().reading.take();
        // One that panicked has nothing more to say.
        let _ended = reading.map(JoinHandle::join);
    }
}

impl fmt::Debug for EdgeVoiceDetails {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("EdgeVoiceDetails")
            .finish_non_exhaustive()
    }
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read(&self, stop: &StopToken) {
        let mut voices = mem::take(&mut self.state().voices);
        let asked: Vec<VoiceServer> = voices.missing().collect();
        for server in &asked {
            self.ask(*server, &mut voices, stop);
            if stop.is_stopped() {
                return;
            }
        }
        let missing_count = voices.missing().count();
        let details = voices.details_literal();
        {
            let mut state = self.state();
            state.voices = voices;
            state.details = details;
            state.failed_at = (missing_count > 0).then(Instant::now);
        }
        if missing_count < asked.len() {
            (self.listener)();
        }
    }

    fn ask(&self, server: VoiceServer, voices: &mut EdgeVoices, stop: &StopToken) {
        let begin = Instant::now();
        let answer = (self.fetch)(server, stop).and_then(|answer| {
            let has_voices = voices.take_answer(server, &answer);
            has_voices.then_some(()).ok_or(ListFailure::Unreadable)
        });
        match answer {
            Ok(()) => log::write(format_args!(
                "[voices] Microsoft's {server} list of voices: read after {} ms",
                begin.elapsed().as_millis()
            )),
            Err(ListFailure::Stopped | ListFailure::Unreached) => {}
            Err(failure) => log::write(format_args!(
                "[voices] Microsoft's {server} list of voices: {failure}"
            )),
        }
    }
}

#[cfg(test)]
mod tests;
