//! The DLL's log, which its C++ writes. Neither a text being spoken nor Google's key goes into it.

use std::fmt;
use std::sync::{Mutex, PoisonError};

/// Takes one line of the log: UTF-8 of `length` bytes, not terminated, good during the call. Called
/// from any thread.
pub type LogCallback = unsafe extern "C" fn(message: *const u8, length: usize);

static CALLBACK: Mutex<Option<LogCallback>> = Mutex::new(None);

/// Sends the lines to come to `callback`; none drops them.
///
/// # Safety
/// `callback` must take any line [`LogCallback`] describes, from any thread, until it is replaced.
pub unsafe fn set_log_callback(callback: Option<LogCallback>) {
    *CALLBACK.lock().unwrap_or_else(PoisonError::into_inner) = callback;
}

/// Writes one line.
pub fn write(line: fmt::Arguments<'_>) {
    let callback = *CALLBACK.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(callback) = callback else {
        return;
    };
    let line = line.to_string();
    // SAFETY: the setter vouched for the callback, and `line` outlives the call.
    unsafe { callback(line.as_ptr(), line.len()) };
}
