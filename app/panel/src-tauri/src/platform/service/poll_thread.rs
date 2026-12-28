//! Polling, for what Windows and Edge give no event for: a watcher's thread
//! (runs `first` once, then `poll` every interval until it is stopped) and a
//! bounded wait on the calling thread.

use std::sync::Mutex;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::platform::locking::lock;

/// Checks `is_done` every `interval` for up to `timeout`; false when it never
/// came true.
pub(crate) fn wait_until(
    timeout: Duration,
    interval: Duration,
    mut is_done: impl FnMut() -> bool,
) -> bool {
    poll_for(timeout, interval, || is_done().then_some(())).is_some()
}

/// The first value `poll` gives, asking every `interval` for up to `timeout`;
/// None when it gave none in time.
pub(crate) fn poll_for<T>(
    timeout: Duration,
    interval: Duration,
    mut poll: impl FnMut() -> Option<T>,
) -> Option<T> {
    let polls = timeout
        .as_millis()
        .checked_div(interval.as_millis())
        .unwrap_or_default();
    for _ in 0..polls {
        if let Some(value) = poll() {
            return Some(value);
        }
        thread::sleep(interval);
    }
    None
}

pub(crate) struct PollThread {
    stop: Sender<()>,
    /// None once it was stopped.
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl PollThread {
    pub(crate) fn start(
        name: &str,
        interval: Duration,
        first: impl FnOnce() + Send + 'static,
        poll: impl Fn() + Send + 'static,
    ) -> Self {
        let (stop, stopped) = mpsc::channel::<()>();
        let thread = thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                first();
                while let Err(RecvTimeoutError::Timeout) = stopped.recv_timeout(interval) {
                    poll();
                }
            })
            .ok();
        Self {
            stop,
            thread: Mutex::new(thread),
        }
    }

    /// Waits for a poll in progress (an injection can take seconds); later calls
    /// do nothing. The lock is held while it waits, so a second caller at the
    /// same time waits too instead of ending the process mid-poll.
    pub(crate) fn stop(&self) {
        let _ = self.stop.send(());
        let mut running = lock(&self.thread);
        if let Some(thread) = running.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for PollThread {
    fn drop(&mut self) {
        self.stop();
    }
}
