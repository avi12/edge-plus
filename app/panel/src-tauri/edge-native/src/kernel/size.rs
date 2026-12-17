//! Lengths across the Win32 boundary: Rust counts in `usize`, Win32 takes and
//! reports `u32`. The one place those widths convert; it holds no handles.

// Every Windows target has a pointer at least 32 bits wide, so a u32 always
// fits a usize and the fallbacks below cannot be reached.
const _: () = assert!(size_of::<usize>() >= size_of::<u32>());

/// A `cb` / `dwSize` field: the byte size of the structure it sits in.
pub(crate) fn struct_size<T>() -> u32 {
    u32::try_from(size_of::<T>()).unwrap_or(u32::MAX)
}

/// A buffer's length as a Win32 size argument; a buffer that large is only
/// ever the fixed path buffers here, far below the limit.
pub(crate) fn to_win32(length: usize) -> u32 {
    u32::try_from(length).unwrap_or(u32::MAX)
}

/// A size Win32 reported, as a buffer length.
pub(crate) fn to_rust(length: u32) -> usize {
    usize::try_from(length).unwrap_or(usize::MAX)
}
