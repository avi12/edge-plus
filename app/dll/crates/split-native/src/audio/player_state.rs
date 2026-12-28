//! What a player's callers and its playing thread tell each other: the recording and the orders one
//! way, the position and the outcome the other.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use split_core::audio::playback::{PlayerOrders, PlayerOutcome};
use split_core::audio::playback_clock::{HeardSound, PlaybackClock};
use split_core::speech::SpeechSeconds;
use split_core::stop::StopToken;

use crate::event::{Event, EventReset};

#[derive(Debug)]
struct Shared {
    arrived: Vec<u8>,
    orders: PlayerOrders,
    outcome: PlayerOutcome,
    clock: PlaybackClock,
}

#[derive(Debug)]
pub(super) struct PlayerState {
    wake: Event,
    shared: Mutex<Shared>,
    outcome_changed: Condvar,
}

/// The callers' side.
impl PlayerState {
    /// None when Windows is out of handles.
    pub(super) fn new(rate: f64) -> Option<Self> {
        Some(Self {
            wake: Event::new(EventReset::Automatic).ok()?,
            shared: Mutex::new(Shared {
                arrived: Vec::new(),
                orders: PlayerOrders::default(),
                outcome: PlayerOutcome::Preparing,
                clock: PlaybackClock::new(rate),
            }),
            outcome_changed: Condvar::new(),
        })
    }

    pub(super) fn append(&self, sound: &[u8]) {
        self.lock().arrived.extend_from_slice(sound);
        self.wake.signal();
    }

    /// Changes the orders, and wakes the playing thread for them.
    pub(super) fn order(&self, change: impl FnOnce(&mut PlayerOrders)) {
        change(&mut self.lock().orders);
        self.wake.signal();
    }

    pub(super) fn position(&self) -> SpeechSeconds {
        self.lock().clock.heard_speech(Instant::now())
    }

    /// Whether it can play.
    pub(super) fn wait_until_prepared(&self) -> bool {
        let shared = self
            .outcome_changed
            .wait_while(self.lock(), |shared| {
                shared.outcome == PlayerOutcome::Preparing
            })
            .unwrap_or_else(PoisonError::into_inner);
        shared.outcome == PlayerOutcome::Playing
    }

    /// Whether all was heard, once it was, it can't be, or `stop` asks to wait no longer.
    pub(super) fn wait_for_end(self: &Arc<Self>, stop: &StopToken) -> bool {
        // The callback runs under the stop's lock and takes ours, so ours must not be held while
        // asking the token anything: the callback leaves word here instead.
        let is_stopped = Arc::new(AtomicBool::new(false));
        let _callback = {
            let (state, is_stopped) = (Arc::clone(self), Arc::clone(&is_stopped));
            stop.on_stop(move || {
                let shared = state.lock();
                is_stopped.store(true, Ordering::Relaxed);
                drop(shared);
                state.outcome_changed.notify_all();
            })
        };
        let shared = self
            .outcome_changed
            .wait_while(self.lock(), |shared| {
                let is_over =
                    matches!(shared.outcome, PlayerOutcome::Heard | PlayerOutcome::Failed);
                !is_over && !is_stopped.load(Ordering::Relaxed)
            })
            .unwrap_or_else(PoisonError::into_inner);
        // The lock is let go before the callback is taken back, which waits for a running one.
        shared.outcome == PlayerOutcome::Heard
    }

    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The playing thread's side.
impl PlayerState {
    /// Signalled when there is something new to take.
    pub(super) const fn wake(&self) -> &Event {
        &self.wake
    }

    /// Adds what has arrived since to the end of `recording`.
    pub(super) fn take(&self, recording: &mut Vec<u8>) -> PlayerOrders {
        let mut shared = self.lock();
        recording.append(&mut shared.arrived);
        shared.orders
    }

    pub(super) fn report_heard(&self, heard: HeardSound) {
        self.lock().clock.report(heard);
    }

    pub(super) fn report_outcome(&self, outcome: PlayerOutcome) {
        self.lock().outcome = outcome;
        self.outcome_changed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use split_core::stop::StopSource;
    use std::thread;
    use std::time::Duration;

    fn playing() -> Arc<PlayerState> {
        let state = PlayerState::new(1.0).unwrap();
        state.report_outcome(PlayerOutcome::Playing);
        Arc::new(state)
    }

    #[test]
    fn a_wait_ends_with_the_outcome() {
        for (outcome, want) in [(PlayerOutcome::Heard, true), (PlayerOutcome::Failed, false)] {
            let state = playing();
            thread::scope(|scope| {
                let waiting = scope.spawn(|| state.wait_for_end(&StopSource::new().token()));
                state.report_outcome(outcome);
                assert_eq!(waiting.join().unwrap(), want);
            });
        }
    }

    /// Stops at every moment of the wait's start, so that a lost wake-up or two locks taken in the
    /// wrong order would hang it.
    #[test]
    fn a_stop_ends_a_wait() {
        for round in 0..500 {
            let (state, source) = (playing(), StopSource::new());
            let token = source.token();
            thread::scope(|scope| {
                let waiting = scope.spawn(|| state.wait_for_end(&token));
                thread::sleep(Duration::from_micros(round % 50));
                source.stop();
                assert!(!waiting.join().unwrap());
            });
            assert!(!state.wait_for_end(&token), "stopped before it began");
            state.report_outcome(PlayerOutcome::Heard);
            assert!(state.wait_for_end(&token), "what was heard was heard");
        }
    }

    #[test]
    fn what_arrives_is_taken_once_and_in_order() {
        let state = playing();
        let mut recording = vec![1];
        state.append(&[2, 3]);
        state.append(&[4]);
        state.order(|orders| orders.is_paused = true);
        assert!(state.take(&mut recording).is_paused);
        state.take(&mut recording);
        assert_eq!(recording, [1, 2, 3, 4]);
    }
}
