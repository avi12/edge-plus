//! Small text helpers every command shares: hex literals, tab-separated rows, and
//! source files read the way the generators always read them.

use std::fs;
use std::path::Path;

use crate::error::{Error, Result};

const HEX_PREFIX: &str = "0x";
const BYTE_ORDER_MARK: char = '\u{feff}';

/// A hex number written with or without `0x`.
pub(crate) fn parse_hex(text: &str) -> Result<u64> {
    let digits = text.trim();
    let digits = digits.strip_prefix(HEX_PREFIX).unwrap_or(digits);
    u64::from_str_radix(digits, 16).map_err(|error| Error::new(format!("{text}: {error}")))
}

/// A hex RVA, which always fits 32 bits in msedge.dll.
pub(crate) fn parse_hex_rva(text: &str) -> Result<u32> {
    Ok(u32::try_from(parse_hex(text)?)?)
}

/// A source file as Python's text mode reads it: CRLF folded to LF, so positions and
/// `$` match the same way on either checkout.
pub(crate) fn read_source_text(path: &Path) -> Result<String> {
    let text = fs::read_to_string(path)
        .map_err(|error| Error::new(format!("{}: {error}", path.display())))?;
    let text = text.strip_prefix(BYTE_ORDER_MARK).unwrap_or(&text);
    Ok(text.replace("\r\n", "\n"))
}

/// The lines of a text file, without their line ends.
pub(crate) fn read_lines(path: &Path) -> Result<Vec<String>> {
    Ok(read_source_text(path)?.lines().map(str::to_owned).collect())
}

/// Lines written one per line, each ended by a newline, in UTF-8 without a BOM.
pub(crate) fn write_lines(path: &Path, lines: &[String]) -> Result<()> {
    let mut text = String::with_capacity(lines.iter().map(|line| line.len() + 1).sum());
    for line in lines {
        text.push_str(line);
        text.push('\n');
    }
    fs::write(path, text).map_err(|error| Error::new(format!("{}: {error}", path.display())))
}

/// The first `length` characters of `text`.
pub(crate) fn limit_text(text: &str, length: usize) -> &str {
    match text.char_indices().nth(length) {
        Some((end, _)) => text.get(..end).unwrap_or(text),
        None => text,
    }
}

/// A score the way .NET's `N2` writes one between 0 and 1.
pub(crate) fn format_score(score: f64) -> String {
    format!("{score:.2}")
}
