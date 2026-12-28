//! Memory that C++ hands over for the length of a call.

use std::slice;

/// The values at `start` as Rust's own, so that nothing of C++'s outlives the call. Null gives none,
/// whatever the length.
///
/// # Safety
/// `start` must be null, or aligned for `Value` and hold `length` initialized values that nobody
/// writes during the call.
pub(crate) unsafe fn copy_foreign<Value: Copy>(start: *const Value, length: usize) -> Vec<Value> {
    if start.is_null() {
        return Vec::new();
    }
    // SAFETY: not null, and the caller vouches for the rest.
    unsafe { slice::from_raw_parts(start, length) }.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::null;

    #[test]
    fn what_is_there_is_copied_and_null_is_nothing() {
        let units = [7_u16, 8, 9];
        // SAFETY: the array has that length, and null needs none.
        let (copied, none) = unsafe {
            (
                copy_foreign(units.as_ptr(), 2),
                copy_foreign(null::<u16>(), 2),
            )
        };
        assert_eq!(copied, [7, 8]);
        assert_eq!(none, Vec::<u16>::new());
    }
}
