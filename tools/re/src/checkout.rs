//! Paths in the checkout this tool lives in: the files the commands read and write by
//! default.

use std::path::{Path, PathBuf};

/// offsets.h, from the checkout root.
const OFFSETS: &str = "app/dll/src/edge/offsets.h";
/// The generated signature table, from the checkout root.
const SIGNATURE_TABLE: &str = "app/dll/src/edge/resolve/signatures/signatures.g.h";
/// The header that declares the table's shape and its `kFeatureBit*`.
const SIGNATURE_TABLE_HEADER: &str = "app/dll/src/edge/resolve/signatures/signature_table.h";

/// The checkout root (tools/re is two folders down).
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// The given offsets.h, else the checkout's.
pub(crate) fn offsets_or_default(offsets: Option<PathBuf>) -> PathBuf {
    offsets.unwrap_or_else(|| root().join(OFFSETS))
}

/// The given signature table, else the checkout's.
pub(crate) fn signature_table_or_default(table: Option<PathBuf>) -> PathBuf {
    table.unwrap_or_else(|| root().join(SIGNATURE_TABLE))
}

/// The checkout's `signature_table.h`.
pub(crate) fn signature_table_header() -> PathBuf {
    root().join(SIGNATURE_TABLE_HEADER)
}
