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

/// Hex RVAs, each written with or without `0x`.
pub(crate) fn parse_hex_rvas(texts: &[String]) -> Result<Vec<u32>> {
    texts.iter().map(|text| parse_hex_rva(text)).collect()
}

/// The umbrella `offsets.h` and the folder of parts it includes, beside it.
const OFFSETS_UMBRELLA: &str = "offsets.h";
pub(crate) const OFFSETS_PARTS_FOLDER: &str = "offsets";
const OFFSETS_PARTS_INCLUDE: &str = "#include \"edge/offsets/";

/// The parts `offsets.h` includes, in include order: `rva_*` ones carry `rva` entries,
/// and are the only ones a port rewrites.
pub(crate) fn offsets_parts(umbrella: &Path) -> Result<Vec<std::path::PathBuf>> {
    let folder = umbrella
        .parent()
        .map(|parent| parent.join(OFFSETS_PARTS_FOLDER))
        .ok_or_else(|| Error::new(format!("{}: no folder", umbrella.display())))?;
    let umbrella_text = read_plain_text(umbrella)?;
    Ok(umbrella_text
        .lines()
        .filter_map(|line| line.strip_prefix(OFFSETS_PARTS_INCLUDE))
        .filter_map(|rest| rest.strip_suffix('"'))
        .map(|name| folder.join(name))
        .collect())
}

/// A text file without its BOM, CRLF folded to LF.
pub(crate) fn read_plain_text(path: &Path) -> Result<String> {
    let text = fs::read_to_string(path)
        .map_err(|error| Error::new(format!("{}: {error}", path.display())))?;
    let text = text.strip_prefix(BYTE_ORDER_MARK).unwrap_or(&text);
    Ok(text.replace("\r\n", "\n"))
}

/// A source file as Python's text mode reads it: CRLF folded to LF, so positions and
/// `$` match the same way on either checkout. `offsets.h` reads as one text with its
/// parts in place of the lines that include them, which is how the tool has always
/// seen it.
pub(crate) fn read_source_text(path: &Path) -> Result<String> {
    let text = read_plain_text(path)?;
    let is_umbrella = path
        .file_name()
        .is_some_and(|name| name.to_string_lossy() == OFFSETS_UMBRELLA);
    if !is_umbrella {
        return Ok(text);
    }
    let parts = offsets_parts(path)?;
    let mut joined = String::with_capacity(text.len());
    for line in text.lines() {
        let is_part_include = line.starts_with(OFFSETS_PARTS_INCLUDE);
        if !is_part_include {
            joined.push_str(line);
            joined.push('\n');
        }
    }
    for part in parts {
        joined.push_str(&read_plain_text(&part)?);
    }
    Ok(joined)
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
    write_text(path, &text)
}

/// `text` written to `path`, as is.
pub(crate) fn write_text(path: &Path, text: &str) -> Result<()> {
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
