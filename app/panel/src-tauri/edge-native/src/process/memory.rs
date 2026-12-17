//! The windowless listener only watches Edge, so the pages startup touched go
//! back to Windows.

use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};

// (-1, -1) tells SetProcessWorkingSetSize to empty the working set.
const TRIM_ALL: usize = usize::MAX;

/// SetProcessWorkingSetSize(-1, -1).
pub fn trim_working_set() {
    // SAFETY: takes no arguments; the pseudo handle it returns needs no closing.
    let current = unsafe { GetCurrentProcess() };
    // SAFETY: the pseudo handle is valid for the life of this process.
    unsafe {
        SetProcessWorkingSetSize(current, TRIM_ALL, TRIM_ALL);
    }
}

#[cfg(test)]
mod tests {
    use crate::process::memory::*;

    #[test]
    fn trims_without_panicking() {
        trim_working_set();
    }
}
