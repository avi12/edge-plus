//! `WinHTTP`'s handles.

use crate::event::{Event, EventReset};
use std::ffi::c_void;
use std::io;
use std::ptr::{self, NonNull};
use windows_sys::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_ASYNC, WINHTTP_OPTION_UNLOAD_NOTIFY_EVENT,
    WINHTTP_STATUS_CALLBACK, WinHttpCloseHandle, WinHttpOpen, WinHttpSetOption,
    WinHttpSetStatusCallback,
};

/// A handle of `WinHTTP`, closed when dropped.
pub(super) struct InternetHandle(NonNull<c_void>);

impl InternetHandle {
    /// # Safety
    /// `handle` must be null, or just opened and owned by nobody else.
    pub(super) unsafe fn from_opened(handle: *mut c_void) -> io::Result<Self> {
        NonNull::new(handle)
            .map(Self)
            .ok_or_else(io::Error::last_os_error)
    }

    pub(super) fn as_ptr(&self) -> *mut c_void {
        self.0.as_ptr()
    }

    /// Sets an option whose value is a `Value`.
    ///
    /// # Safety
    /// `option` must take a `Value`.
    pub(super) unsafe fn set_option<Value>(&self, option: u32, value: &Value) -> io::Result<()> {
        let size = u32::try_from(size_of::<Value>()).map_err(io::Error::other)?;
        // SAFETY: the handle is open, and `value` has `size` bytes, which are copied.
        let is_set =
            unsafe { WinHttpSetOption(self.as_ptr(), option, ptr::from_ref(value).cast(), size) };
        succeeded(is_set)
    }
}

impl Drop for InternetHandle {
    fn drop(&mut self) {
        // SAFETY: open until here, closed once, and no call on it is running: only the thread that
        // owns it uses it.
        unsafe { WinHttpCloseHandle(self.as_ptr()) };
    }
}

/// The result of a call that answers with a BOOL and leaves the reason behind.
pub(super) fn succeeded(answer: i32) -> io::Result<()> {
    if answer == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// A session that works in the background. Dropping it waits for the last call of its callback:
/// what the callback uses may go then, and this DLL may be unloaded. Its connections and requests
/// must be closed before, or that call never comes.
pub(super) struct Session {
    handle: Option<InternetHandle>,
    callbacks_ended: Event,
}

impl Session {
    /// `callback` hears of `statuses` only.
    pub(super) fn open(callback: WINHTTP_STATUS_CALLBACK, statuses: u32) -> io::Result<Self> {
        let callbacks_ended = Event::new(EventReset::Never)?;
        // SAFETY: every name is optional.
        let handle = unsafe {
            InternetHandle::from_opened(WinHttpOpen(
                ptr::null(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                ptr::null(),
                ptr::null(),
                WINHTTP_FLAG_ASYNC,
            ))
        }?;
        // SAFETY: the option takes the handle of an event, which outlives the session.
        unsafe {
            handle.set_option(
                WINHTTP_OPTION_UNLOAD_NOTIFY_EVENT,
                &callbacks_ended.handle(),
            )
        }?;
        // SAFETY: the session is open, and the callback is a function of this DLL, which stays
        // loaded until the session is dropped.
        let earlier = unsafe { WinHttpSetStatusCallback(handle.as_ptr(), callback, statuses, 0) };
        // WINHTTP_INVALID_STATUS_CALLBACK, which is -1.
        let has_failed = earlier.is_some_and(|earlier| earlier as usize == usize::MAX);
        if has_failed {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            handle: Some(handle),
            callbacks_ended,
        })
    }

    pub(super) fn as_ptr(&self) -> *mut c_void {
        self.handle
            .as_ref()
            .map_or(ptr::null_mut(), InternetHandle::as_ptr)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.handle = None;
        self.callbacks_ended.wait();
    }
}
