//! Asking work on another thread to stop, and waking what it blocks on.

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::time::Duration;

type Callback = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct Shared {
    is_stopped: bool,
    next_id: u64,
    callbacks: Vec<(u64, Callback)>,
}

/// Asks for the stop that its tokens see.
#[derive(Clone, Default)]
pub struct StopSource(Arc<Mutex<Shared>>);

/// Tells whether a stop was asked for.
#[derive(Clone)]
pub struct StopToken(Arc<Mutex<Shared>>);

/// Keeps a callback registered. Once it is dropped the callback is not started any more. If the
/// callback is running on another thread, the drop waits for its end.
#[must_use = "the callback is taken back when this is dropped"]
pub struct StopCallback {
    shared: Arc<Mutex<Shared>>,
    id: u64,
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

impl StopSource {
    /// A source nobody has stopped.
    pub fn new() -> Self {
        Self::default()
    }

    /// A token of this source.
    pub fn token(&self) -> StopToken {
        StopToken(Arc::clone(&self.0))
    }

    /// Asks for the stop, once. The callbacks run on this thread, under the lock, so they must not
    /// touch this source, its tokens or their own [`StopCallback`].
    pub fn stop(&self) {
        let mut shared = lock(&self.0);
        shared.is_stopped = true;
        for (_, callback) in std::mem::take(&mut shared.callbacks) {
            callback();
        }
    }
}

impl StopToken {
    /// Whether a stop was asked for.
    pub fn is_stopped(&self) -> bool {
        lock(&self.0).is_stopped
    }

    /// Sleeps until a stop is asked for, `at_most` that long. Whether it was.
    pub fn wait(&self, at_most: Duration) -> bool {
        let (stopping, stopped) = mpsc::channel();
        let _callback = self.on_stop(move || {
            // The receiver lives longer than the callback.
            let _sent = stopping.send(());
        });
        stopped.recv_timeout(at_most).is_ok()
    }

    /// Runs `callback` when a stop is asked for, at once if it was already.
    pub fn on_stop(&self, callback: impl FnOnce() + Send + 'static) -> StopCallback {
        let mut shared = lock(&self.0);
        let id = shared.next_id;
        shared.next_id += 1;
        if shared.is_stopped {
            callback();
        } else {
            shared.callbacks.push((id, Box::new(callback)));
        }
        StopCallback {
            shared: Arc::clone(&self.0),
            id,
        }
    }
}

impl Drop for StopCallback {
    fn drop(&mut self) {
        lock(&self.shared)
            .callbacks
            .retain(|(id, _)| *id != self.id);
    }
}

impl fmt::Debug for StopToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StopToken")
            .field("is_stopped", &self.is_stopped())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn counting(count: &Arc<AtomicU32>) -> impl FnOnce() + Send + 'static {
        let count = Arc::clone(count);
        move || {
            count.fetch_add(1, Ordering::Relaxed);
        }
    }

    #[test]
    fn a_stop_runs_each_callback_once() {
        let (source, count) = (StopSource::new(), Arc::new(AtomicU32::new(0)));
        let _callback = source.token().on_stop(counting(&count));
        source.stop();
        source.stop();
        assert!(source.token().is_stopped());
        assert_eq!(count.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn a_late_callback_runs_at_once_and_a_dropped_one_never() {
        let (source, count) = (StopSource::new(), Arc::new(AtomicU32::new(0)));
        drop(source.token().on_stop(counting(&count)));
        source.stop();
        assert_eq!(count.load(Ordering::Relaxed), 0);
        let _late = source.token().on_stop(counting(&count));
        assert_eq!(count.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn a_wait_ends_with_the_stop() {
        let source = StopSource::new();
        assert!(!source.token().wait(Duration::from_millis(1)));
        std::thread::scope(|scope| {
            let waiting = scope.spawn(|| source.token().wait(Duration::from_secs(60)));
            source.stop();
            assert!(waiting.join().unwrap());
        });
        assert!(
            source.token().wait(Duration::from_secs(60)),
            "stopped before"
        );
    }
}
