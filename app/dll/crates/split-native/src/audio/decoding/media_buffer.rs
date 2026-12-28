//! The bytes the MP3 decoder reads and writes. It may keep a buffer past the call that hands it
//! over, so buffers are counted.
#![expect(
    clippy::inline_always,
    clippy::ref_as_ptr,
    reason = "the `implement` macro of `windows` writes both"
)]

use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicU32, Ordering};

use windows::Win32::Foundation::{E_INVALIDARG, E_POINTER};
use windows::Win32::Media::DxMediaObjects::{IMediaBuffer, IMediaBuffer_Impl};
use windows::core::{Error, Result, implement};

/// A buffer of a fixed size, of which the first `length` bytes mean something.
#[implement(IMediaBuffer)]
#[derive(Debug)]
pub(super) struct MediaBuffer {
    /// Cells, for the decoder writes through a pointer it got from a shared buffer.
    bytes: Box<[UnsafeCell<u8>]>,
    length: AtomicU32,
}

impl MediaBuffer {
    /// An empty buffer to decode into.
    pub(super) fn with_capacity(capacity: usize) -> Self {
        Self {
            bytes: (0..capacity).map(|_| UnsafeCell::new(0)).collect(),
            length: AtomicU32::new(0),
        }
    }

    /// A buffer full of `bytes`. None when there are more than it can count.
    pub(super) fn filled_with(bytes: &[u8]) -> Option<Self> {
        Some(Self {
            bytes: bytes.iter().copied().map(UnsafeCell::new).collect(),
            length: AtomicU32::new(u32::try_from(bytes.len()).ok()?),
        })
    }

    pub(super) fn clear(&self) {
        self.length.store(0, Ordering::Relaxed);
    }

    /// The bytes that mean something. Call it only while the decoder is not at work.
    pub(super) fn filled(&self) -> impl Iterator<Item = u8> {
        let length = usize::try_from(self.length.load(Ordering::Relaxed)).unwrap_or(0);
        // SAFETY: the cells live as long as `self`, and the decoder writes only during its calls,
        // which are made on the thread that reads here.
        self.bytes
            .iter()
            .take(length)
            .map(|byte| unsafe { *byte.get() })
    }

    fn capacity(&self) -> Result<u32> {
        u32::try_from(self.bytes.len()).map_err(|_| Error::from(E_INVALIDARG))
    }
}

impl IMediaBuffer_Impl for MediaBuffer_Impl {
    fn SetLength(&self, length: u32) -> Result<()> {
        if length > self.capacity()? {
            return Err(E_INVALIDARG.into());
        }
        self.length.store(length, Ordering::Relaxed);
        Ok(())
    }

    fn GetMaxLength(&self) -> Result<u32> {
        self.capacity()
    }

    fn GetBufferAndLength(&self, bytes: *mut *mut u8, length: *mut u32) -> Result<()> {
        if bytes.is_null() && length.is_null() {
            return Err(E_POINTER.into());
        }
        if !bytes.is_null() {
            let first = UnsafeCell::raw_get(self.bytes.as_ptr());
            // SAFETY: not null, and COM's contract is that it can be written.
            unsafe { bytes.write(first) };
        }
        if !length.is_null() {
            // SAFETY: as above.
            unsafe { length.write(self.length.load(Ordering::Relaxed)) };
        }
        Ok(())
    }
}
