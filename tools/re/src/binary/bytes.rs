//! Little-endian reads that fail instead of running past the end.

use crate::error::{Error, Result};

fn array_at<const SIZE: usize>(bytes: &[u8], position: usize) -> Result<[u8; SIZE]> {
    bytes
        .get(position..position + SIZE)
        .and_then(|slice| <[u8; SIZE]>::try_from(slice).ok())
        .ok_or_else(|| Error::new(format!("read at {position:#x} runs past the end")))
}

pub(crate) fn u16_at(bytes: &[u8], position: usize) -> Result<u16> {
    Ok(u16::from_le_bytes(array_at(bytes, position)?))
}

pub(crate) fn u32_at(bytes: &[u8], position: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(array_at(bytes, position)?))
}

/// The 32-bit displacement at `position`; `None` past the end.
pub(crate) fn i32_at(bytes: &[u8], position: usize) -> Option<i32> {
    array_at(bytes, position).ok().map(i32::from_le_bytes)
}
