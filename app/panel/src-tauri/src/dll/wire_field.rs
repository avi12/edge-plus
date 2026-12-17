//! The unit of every binary file the core and the DLL share (the config wire,
//! the status and wear reports): a little-endian u32, as the DLL lays it out on
//! x64. Each file's own layout stays in its module.

pub(crate) const FIELD_BYTES: usize = size_of::<u32>();

/// The `index`th u32 of `bytes`; None past their end.
#[must_use]
pub(crate) fn read(bytes: &[u8], index: usize) -> Option<u32> {
    let start = index * FIELD_BYTES;
    let raw: [u8; FIELD_BYTES] = bytes.get(start..start + FIELD_BYTES)?.try_into().ok()?;
    Some(u32::from_le_bytes(raw))
}

/// Writes `value` at byte `offset`; nothing past the end of `wire`.
pub(crate) fn write(wire: &mut [u8], offset: usize, value: u32) {
    if let Some(field) = wire.get_mut(offset..offset + FIELD_BYTES) {
        field.copy_from_slice(&value.to_le_bytes());
    }
}
