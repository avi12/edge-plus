//! The code an entry stands on, fingerprinted whole: on another line of Edge a
//! feature runs only while every entry's body is the code it was reversed from
//! (`signature_table.h`'s Body).

use crate::binary::image::PeImage;
use crate::signatures::code::decoder::{body_hash, body_mask_offsets};

/// A body's fingerprint and where its moving fields sit.
pub(crate) struct Body {
    pub(crate) hash: u64,
    pub(crate) mask_offsets: Vec<usize>,
    pub(crate) size: u32,
    /// From the body's start to the entry's own anchor.
    pub(crate) offset: u32,
    /// The body is a function of the exception table.
    pub(crate) is_listed: bool,
}

/// The fingerprint of the `size` bytes at `start`; `None` when there are none.
pub(crate) fn body(
    image: &PeImage,
    start: u32,
    size: u32,
    offset: u32,
    is_listed: bool,
) -> Option<Body> {
    if size == 0 {
        return None;
    }
    let code = image.read(start, usize::try_from(size).ok()?);
    let mask_offsets = body_mask_offsets(code);
    Some(Body {
        hash: body_hash(code, &mask_offsets),
        mask_offsets,
        size,
        offset,
        is_listed,
    })
}

/// The body of the exception-table function holding `rva`, with the offset from its
/// start.
pub(crate) fn containing_body(image: &PeImage, rva: u32) -> Option<Body> {
    let start = image.function_start(rva)?;
    let end = image.function_end(rva)?;
    body(image, start, end - start, rva - start, true)
}
