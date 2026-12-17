//! Taking a `std` mutex the one way the core does: a lock poisoned by a panic
//! is read past rather than turned into a second panic (the house rules forbid
//! `unwrap` on it). A value guarded here must stay usable if its holder
//! panicked mid-update. Holds no state of its own.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// The guard, poisoned or not.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
