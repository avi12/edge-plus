//! Matching functions across two builds of msedge.dll: instruction-shape `MinHash`,
//! anchors that bound a search, and bodies aligned instruction by instruction.

pub(crate) mod anchors;
pub(crate) mod fingerprint;
pub(crate) mod sides;
