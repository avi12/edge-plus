//! The text of signatures.g.h's rows, and the check that a table is not stale.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use regex::Regex;

use crate::error::Result;
use crate::signatures::body::Body;
use crate::signatures::code::scanner::PlacedProbe;
use crate::signatures::probes::PROBES_PER_ENTRY;
use crate::signatures::source::offsets::offset_entries;
use crate::text::parse_hex_rva;

const TABLE_ENTRY_PATTERN: &str = r#"(?m)^\s*\{0x([0-9a-f]+), "[^"]*", "([^"]+)", \{\{"#;
const EMPTY_PROBE: &str = r#"{"", 0, 0, 0}"#;
const EMPTY_BODY: &str = "{0, nullptr, 0, 0, 0, false}";
const STALE_LINES_SHOWN: usize = 20;

/// The row kinds of `signature_table.h`'s `EntryKind`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum RowKind {
    Function,
    Callee,
    Site,
    Inside,
    Data,
}

impl RowKind {
    pub(crate) const ALL: [Self; 5] = [
        Self::Function,
        Self::Callee,
        Self::Site,
        Self::Inside,
        Self::Data,
    ];

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Function => "kFunction",
            Self::Callee => "kCallee",
            Self::Site => "kSite",
            Self::Inside => "kInside",
            Self::Data => "kData",
        }
    }
}

/// One row of `kEntries`, in the field order of `signature_table.h`'s Entry.
pub(crate) struct Row<'row> {
    pub(crate) rva: u32,
    pub(crate) kind: RowKind,
    pub(crate) features: u32,
    pub(crate) size: u32,
    pub(crate) operand_offset: u32,
    pub(crate) operand_extra: u8,
    pub(crate) probes: &'row [PlacedProbe],
    pub(crate) name: &'row str,
    pub(crate) target_size: u32,
    pub(crate) target_pattern: &'row str,
    pub(crate) data_delta: i64,
    pub(crate) body: Option<&'row Body>,
    pub(crate) body_mask_name: &'row str,
}

impl<'row> Row<'row> {
    /// A row with no probes, operand, target or body.
    pub(crate) fn bare(rva: u32, kind: RowKind, features: u32, name: &'row str) -> Self {
        Self {
            rva,
            kind,
            features,
            size: 0,
            operand_offset: 0,
            operand_extra: 0,
            probes: &[],
            name,
            target_size: 0,
            target_pattern: "",
            data_delta: 0,
            body: None,
            body_mask_name: "",
        }
    }
}

fn format_probe(probe: &PlacedProbe) -> String {
    let located = &probe.located;
    format!(
        r#"{{"{}", {}, {}, {}}}"#,
        located.signature.text(),
        probe.offset,
        located.ordinal,
        located.total
    )
}

/// A row's Body: {hash, mask, mask count, size, offset, is listed}.
fn format_body(body: Option<&Body>, mask_name: &str) -> String {
    let Some(body) = body else {
        return EMPTY_BODY.to_owned();
    };
    let mask = if body.mask_offsets.is_empty() {
        "nullptr"
    } else {
        mask_name
    };
    format!(
        "{{0x{:016x}ULL, {mask}, {}, {}, {}, {}}}",
        body.hash,
        body.mask_offsets.len(),
        body.size,
        body.offset,
        body.is_listed
    )
}

/// One row of `kEntries`.
pub(crate) fn format_entry(row: &Row<'_>) -> String {
    let mut probes: Vec<String> = row.probes.iter().map(format_probe).collect();
    while probes.len() < PROBES_PER_ENTRY {
        probes.push(EMPTY_PROBE.to_owned());
    }
    format!(
        r#"    {{0x{:x}, "{}", "{}", {{{{{}}}}}, {}, {}, {}, {}, {}, 0x{:02x}, EntryKind::{}, {}}},"#,
        row.rva,
        row.target_pattern,
        row.name,
        probes.join(", "),
        format_body(row.body, row.body_mask_name),
        row.size,
        row.operand_offset,
        row.target_size,
        row.data_delta,
        row.features,
        row.kind.name(),
        row.operand_extra
    )
}

/// The array a row's Body points its mask at; `None` when it has no mask.
pub(crate) fn format_body_mask(body: Option<&Body>, mask_name: &str) -> Option<String> {
    let body = body.filter(|body| !body.mask_offsets.is_empty())?;
    let mut offsets = String::new();
    for (index, offset) in body.mask_offsets.iter().enumerate() {
        if index > 0 {
            offsets.push_str(", ");
        }
        let _ = write!(offsets, "{offset}");
    }
    Some(format!(
        "inline constexpr uint32_t {mask_name}[] = {{{offsets}}};"
    ))
}

/// Whether the table lists exactly the entries (name and value) offsets.h has: a table
/// older than offsets.h would leave an address nothing can place. Prints the first
/// differences.
pub(crate) fn is_table_fresh(
    offsets_text: &str,
    table_text: &str,
    labels: (&str, &str),
) -> Result<bool> {
    let wanted: BTreeSet<String> = offset_entries(offsets_text)?
        .iter()
        .map(|entry| format!("{} 0x{:x}", entry.name, entry.rva))
        .collect();
    let mut found = BTreeSet::new();
    for row in Regex::new(TABLE_ENTRY_PATTERN)?.captures_iter(table_text) {
        let (Some(value), Some(name)) = (row.get(1), row.get(2)) else {
            continue;
        };
        let value = parse_hex_rva(value.as_str())?;
        found.insert(format!("{} 0x{value:x}", name.as_str()));
    }
    let stale: Vec<&String> = found
        .difference(&wanted)
        .chain(wanted.difference(&found))
        .collect();
    for line in stale.iter().take(STALE_LINES_SHOWN) {
        println!(
            "[signatures] {line} differs between {} and {}",
            labels.0, labels.1
        );
    }
    Ok(stale.is_empty())
}
