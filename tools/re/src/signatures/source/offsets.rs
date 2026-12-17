//! What offsets.h says: every scalar and array element of its `rva` namespace with
//! the banner it sits under, the pinned version, and the entries a port left unplaced.

use std::collections::HashSet;

use regex::Regex;

use crate::error::{Error, Result};
use crate::text::parse_hex_rva;

const ENTRY_PATTERN: &str = r"inline constexpr uintptr_t\s+(\w+)(\[\])?\s*=\s*(?:kImageBase\s*\+\s*)?(0x[0-9a-fA-F]+|\{[^}]*\})\s*;";
pub(crate) const HEX_PATTERN: &str = "0x[0-9a-fA-F]+";
/// The `// --- title` banner of offsets.h: the title stops at a parenthesis or the
/// closing dashes.
const BANNER_PATTERN: &str = r"(?m)^// --- (.*?)(?: \(.*)?(?: ---)?$";
/// The parts open `namespace edgeplus::edge155::rva {` (clang-tidy folds the nesting).
const RVA_NAMESPACE_START: &str = "::rva {";
const RVA_NAMESPACE_END: &str = "::off {";

/// Where offsets.h's `rva` namespace starts and ends.
pub(crate) fn rva_namespace(text: &str) -> Result<(usize, usize)> {
    let start = text
        .find(RVA_NAMESPACE_START)
        .ok_or_else(|| Error::new("no `namespace rva {`"))?;
    let end = text
        .find(RVA_NAMESPACE_END)
        .ok_or_else(|| Error::new("no `namespace off {`"))?;
    Ok((start, end))
}
const VERSION_PATTERN: &str =
    r"inline constexpr int kVersion(Major|Minor|Build|Revision)\s*=\s*(\d+);";
const VERSION_PARTS: [&str; 4] = ["Major", "Minor", "Build", "Revision"];
const UNPLACED_BLOCK_PATTERN: &str = r"(?s)::unplaced \{(.*?)\};";
const UNPLACED_REFERENCE_PATTERN: &str = r"rva::(\w+(?:\[\d+\])?)";
const ARRAY_INDEX_SUFFIX: &str = r"\[\d+\]$";

/// One `rva` entry: a scalar, or an array element named `name[index]`.
#[derive(Clone, Debug)]
pub(crate) struct OffsetEntry {
    pub(crate) name: String,
    pub(crate) rva: u32,
    /// The banner the entry sits under.
    pub(crate) section: Option<String>,
}

/// Every scalar and array element of offsets.h's `rva` namespace, with its banner.
pub(crate) fn offset_entries(text: &str) -> Result<Vec<OffsetEntry>> {
    let (start, end) = rva_namespace(text)?;
    let banners: Vec<(usize, String)> = Regex::new(BANNER_PATTERN)?
        .captures_iter(text)
        .filter_map(|banner| {
            let whole = banner.get(0)?;
            Some((whole.end(), banner.get(1)?.as_str().trim().to_owned()))
        })
        .collect();
    let hex = Regex::new(HEX_PATTERN)?;
    let region = text.get(start..end).unwrap_or_default();
    let mut entries = Vec::new();
    for found in Regex::new(ENTRY_PATTERN)?.captures_iter(region) {
        let (Some(whole), Some(name), Some(value)) = (found.get(0), found.get(1), found.get(3))
        else {
            continue;
        };
        let position = start + whole.start();
        let section = banners
            .iter()
            .take_while(|(banner_end, _)| *banner_end <= position)
            .last()
            .map(|(_, title)| title.clone());
        let name = name.as_str();
        if found.get(2).is_none() {
            entries.push(OffsetEntry {
                name: name.to_owned(),
                rva: parse_hex_rva(value.as_str())?,
                section,
            });
            continue;
        }
        for (index, element) in hex.find_iter(value.as_str()).enumerate() {
            entries.push(OffsetEntry {
                name: format!("{name}[{index}]"),
                rva: parse_hex_rva(element.as_str())?,
                section: section.clone(),
            });
        }
    }
    Ok(entries)
}

/// "major.minor.build.revision" of offsets.h's `kVersion*`.
pub(crate) fn pinned_version(text: &str) -> Result<String> {
    let pattern = Regex::new(VERSION_PATTERN)?;
    let parts: Vec<String> = VERSION_PARTS
        .iter()
        .map(|part| {
            pattern
                .captures_iter(text)
                .filter(|found| found.get(1).is_some_and(|name| name.as_str() == *part))
                .filter_map(|found| found.get(2).map(|value| value.as_str().to_owned()))
                .last()
                .unwrap_or_default()
        })
        .collect();
    Ok(parts.join("."))
}

/// The entries a port could not place: offsets.h's `unplaced::kRvas`.
pub(crate) fn unplaced_names(text: &str) -> Result<HashSet<String>> {
    let block = Regex::new(UNPLACED_BLOCK_PATTERN)?
        .captures(text)
        .and_then(|found| found.get(1))
        .map_or_default(|block| block.as_str());
    Ok(Regex::new(UNPLACED_REFERENCE_PATTERN)?
        .captures_iter(block)
        .filter_map(|found| found.get(1).map(|name| name.as_str().to_owned()))
        .collect())
}

/// An entry's name without an array element's `[index]`.
pub(crate) struct BaseName(Regex);

impl BaseName {
    pub(crate) fn new() -> Result<Self> {
        Ok(Self(Regex::new(ARRAY_INDEX_SUFFIX)?))
    }

    pub(crate) fn strip<'name>(&self, name: &'name str) -> std::borrow::Cow<'name, str> {
        self.0.replace(name, "")
    }
}
