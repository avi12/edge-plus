//! Polling, for what Windows and Edge give no event for: a watcher's thread
//! (runs `first` once, then `poll` every interval until it is stopped) and a
//! bounded wait on the calling thread.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Checks `is_done` every `interval` for up to `timeout`; false when it never
/// came true.
pub(crate) fn wait_until(
    timeout: Duration,
    interval: Duration,
    mut is_done: impl FnMut() -> bool,
) -> bool {
    let polls = timeout
        .as_millis()
        .checked_div(interval.as_millis())
        .unwrap_or_default();
    for _ in 0..polls {
        if is_done() {
            return true;
        }
        thread::sleep(interval);
    }
    false
}

pub(crate) struct PollThread {
    stop: Sender<()>,
    thread: Option<JoinHandle<()>>,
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
        Self { stop, thread }
    }

    /// Waits for a poll in progress (an injection can take seconds).
    pub(crate) fn stop(&mut self) {
        let _ = self.stop.send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for PollThread {
    fn drop(&mut self) {
        self.stop();
    }
}
