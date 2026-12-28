//! COM for as long as something of ours on a thread needs it.

use std::marker::PhantomData;

use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

/// Stays on the thread that made it. COM counts, so there may be several on one.
#[derive(Debug)]
pub(super) struct ComApartment {
    is_joined: bool,
    stays_on_its_thread: PhantomData<*const ()>,
}

impl ComApartment {
    pub(super) fn join() -> Self {
        // SAFETY: this thread's `CoUninitialize` for it is in `drop`, and the type can't leave it.
        let joined = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self {
            is_joined: joined.is_ok(),
            stays_on_its_thread: PhantomData,
        }
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        if self.is_joined {
            // SAFETY: ends the successful `CoInitializeEx` of `join`, on the same thread.
            unsafe { CoUninitialize() };
        }
    }
}
