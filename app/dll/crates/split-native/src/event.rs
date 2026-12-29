//! A Windows event: one thread signals it, another sleeps until then.

use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::ptr;
use std::time::Duration;

use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
use windows_sys::Win32::System::Threading::{
    CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects, WaitForSingleObject,
};

/// Windows' `MAXIMUM_WAIT_OBJECTS`.
const MOST_EVENTS_AT_ONCE: usize = 64;

/// What ends the signal of an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EventReset {
    /// The first wait that sees it, which wakes one thread.
    Automatic,
    /// Nothing.
    Never,
}

/// An event, not signalled at first.
#[derive(Debug)]
pub(crate) struct Event(OwnedHandle);

impl Event {
    /// An error when Windows is out of handles.
    pub(crate) fn new(reset: EventReset) -> io::Result<Self> {
        let is_manual = i32::from(reset == EventReset::Never);
        // SAFETY: an event needs neither attributes nor a name.
        let handle = unsafe { CreateEventW(ptr::null(), is_manual, 0, ptr::null()) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: just created, and owned by nobody else.
        Ok(Self(unsafe { OwnedHandle::from_raw_handle(handle) }))
    }

    pub(crate) fn signal(&self) {
        // SAFETY: the handle is open as long as `self`. It can't fail for an event of ours.
        unsafe { SetEvent(self.handle()) };
    }

    pub(crate) fn wait(&self) {
        // SAFETY: as above.
        unsafe { WaitForSingleObject(self.handle(), INFINITE) };
    }

    /// Good as long as `self`.
    pub(crate) fn handle(&self) -> RawHandle {
        self.0.as_raw_handle()
    }
}

/// Sleeps until one of `events` is signalled, or for `patience`; None sleeps for as long as it
/// takes. True when it was the first one. Of several signalled ones the first is taken.
pub(crate) fn wait_for_any<const COUNT: usize>(
    events: [&Event; COUNT],
    patience: Option<Duration>,
) -> bool {
    const { assert!(COUNT <= MOST_EVENTS_AT_ONCE) };
    // The first can't fail; Windows would refuse the second.
    let count = u32::try_from(COUNT).unwrap_or(u32::MAX);
    let handles = events.map(Event::handle);
    let milliseconds = patience.map_or(INFINITE, |patience| {
        u32::try_from(patience.as_millis()).unwrap_or(INFINITE)
    });
    // SAFETY: the events are borrowed, so their handles are open during the wait, and there are as
    // many as the count says.
    let woken = unsafe { WaitForMultipleObjects(count, handles.as_ptr(), 0, milliseconds) };
    woken == WAIT_OBJECT_0
}
