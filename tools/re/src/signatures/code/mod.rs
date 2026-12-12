//! The byte work of signatures: masking, decoding, scanning .text and finding the
//! references into a set of addresses.

pub(crate) mod decoder;
pub(crate) mod masked;
pub(crate) mod references;
pub(crate) mod scanner;
