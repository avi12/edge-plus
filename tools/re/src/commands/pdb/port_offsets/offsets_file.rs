//! offsets.h read and rewritten, and the summary and review table of a port.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use regex::{Captures, Regex};

use crate::commands::pdb::port_offsets::resolve::{format_rva, Method, Placed};
use crate::error::{Error, Result};
use crate::pdb::dbghelp::undecorate;
use crate::pdb::symbol_table::SymbolTable;
use crate::text::{limit_text, offsets_parts, read_source_text, write_lines};

const SCALAR_PATTERN: &str = r"(?s)(inline constexpr uintptr_t\s+)(\w+)(\s*(?:\[\])?\s*=\s*)((?:kImageBase\s*\+\s*)?)(0x[0-9a-fA-F]+)(;)";
const ARRAY_PATTERN: &str = r"(?s)(inline constexpr uintptr_t\s+)(\w+)\[\]\s*=\s*\{([^}]*)\};";
const HEX_PATTERN: &str = "0x[0-9a-fA-F]+";
/// The parts of offsets.h that hold `rva` entries (the file-name prefix).
const RVA_PART_PREFIX: &str = "rva_";
const RVA_SECTION_MARKER: &str = "::rva {";
const RVA_SECTION_END_MARKER: &str = "::off {";
const SYMBOL_LABEL_LIMIT: usize = 60;
const TABLE_LABEL_LIMIT: usize = 90;
const MINIMUM_COMMENT_RVA: u64 = 0x10000;
const COMMENT_MARKER: &str = "//";

/// offsets.h and where its `rva` / `addr` namespaces sit.
pub(crate) struct OffsetsSource {
    pub(crate) path: PathBuf,
    pub(crate) text: String,
    section_start: usize,
    section_end: usize,
}

/// One offsets.h entry: a scalar, or an array element named `name[index]`.
pub(crate) struct Entry {
    pub(crate) name: String,
    pub(crate) value: u64,
}

/// One entry of the port.
pub(crate) struct Row {
    pub(crate) name: String,
    pub(crate) old_rva: u64,
    pub(crate) placed: Placed,
    pub(crate) label: String,
}

fn parse_literal(literal: &str) -> u64 {
    u64::from_str_radix(literal.get(2..).unwrap_or_default(), 16).unwrap_or(0)
}

impl OffsetsSource {
    pub(crate) fn read(path: &Path) -> Result<Self> {
        let text = read_source_text(path)?;
        let section_start = text
            .find(RVA_SECTION_MARKER)
            .ok_or_else(|| Error::new("no `namespace rva {`"))?;
        let section_end = text
            .find(RVA_SECTION_END_MARKER)
            .ok_or_else(|| Error::new("no `namespace off {`"))?;
        Ok(Self {
            path: path.to_path_buf(),
            text,
            section_start,
            section_end,
        })
    }

    fn section(&self) -> &str {
        self.text
            .get(self.section_start..self.section_end)
            .unwrap_or_default()
    }

    /// Every array element, then every scalar, of the `rva` and `addr` namespaces.
    pub(crate) fn entries(&self) -> Result<Vec<Entry>> {
        let hex = Regex::new(HEX_PATTERN)?;
        let mut entries = Vec::new();
        for array in Regex::new(ARRAY_PATTERN)?.captures_iter(self.section()) {
            let (Some(name), Some(values)) = (array.get(2), array.get(3)) else {
                continue;
            };
            for (index, element) in hex.find_iter(values.as_str()).enumerate() {
                entries.push(Entry {
                    name: format!("{}[{index}]", name.as_str()),
                    value: parse_literal(element.as_str()),
                });
            }
        }
        for scalar in Regex::new(SCALAR_PATTERN)?.captures_iter(self.section()) {
            let (Some(name), Some(value)) = (scalar.get(2), scalar.get(5)) else {
                continue;
            };
            entries.push(Entry {
                name: name.as_str().to_owned(),
                value: parse_literal(value.as_str()),
            });
        }
        Ok(entries)
    }

    /// The whole file with every placed RVA rewritten in the `rva` and `addr`
    /// namespaces.
    pub(crate) fn rewritten(&self, rows: &[Row]) -> Result<String> {
        let scalars = rewrite_values(self.section(), rows)?;
        let before = self.text.get(..self.section_start).unwrap_or_default();
        let after = self.text.get(self.section_end..).unwrap_or_default();
        Ok(format!("{before}{scalars}{after}"))
    }

    /// Writes the placed RVAs back to the files they came from: each `rva_*` part of
    /// the umbrella (the `off` parts hold struct offsets, which a port does not move).
    pub(crate) fn write_applied(&self, rows: &[Row]) -> Result<()> {
        for part in offsets_parts(&self.path)? {
            let is_rva_part = part
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with(RVA_PART_PREFIX));
            if !is_rva_part {
                continue;
            }
            let rewritten = rewrite_values(&read_source_text(&part)?, rows)?;
            fs::write(&part, rewritten)
                .map_err(|error| Error::new(format!("{}: {error}", part.display())))?;
        }
        Ok(())
    }
}

/// `text` with every RVA a placed row moved, in the arrays and scalars it holds.
fn rewrite_values(text: &str, rows: &[Row]) -> Result<String> {
    let mapping: HashMap<u64, u64> = rows
        .iter()
        .filter_map(|row| Some((row.old_rva, row.placed.rva?)))
        .collect();
    let hex = Regex::new(HEX_PATTERN)?;
    let arrays = Regex::new(ARRAY_PATTERN)?.replace_all(text, |array: &Captures<'_>| {
        let group = |index| array.get(index).map_or("", |found| found.as_str());
        let inner = hex.replace_all(group(3), |literal: &Captures<'_>| {
            let text = literal.get(0).map_or("", |found| found.as_str());
            mapping
                .get(&parse_literal(text))
                .map_or_else(|| text.to_owned(), |&rva| format_rva(rva))
        });
        format!("{}{}[] = {{{inner}}};", group(1), group(2))
    });
    let scalars = Regex::new(SCALAR_PATTERN)?.replace_all(&arrays, |scalar: &Captures<'_>| {
        let group = |index| scalar.get(index).map_or("", |found| found.as_str());
        let Some(&rva) = mapping.get(&parse_literal(group(5))) else {
            return group(0).to_owned();
        };
        let digits = group(5).len().saturating_sub(2);
        format!(
            "{}{}{}{}0x{rva:0digits$x}{}",
            group(1),
            group(2),
            group(3),
            group(4),
            group(6)
        )
    });
    Ok(scalars.into_owned())
}

fn summary_group(row: &Row) -> String {
    let method = if row.placed.rva.is_some() {
        row.placed.method
    } else {
        Method::Unresolved
    };
    format!("{:<12} {:<7}", method.name(), row.placed.confidence.name())
}

/// The count of each method and confidence, and every unresolved entry.
pub(crate) fn summary(rows: &[Row]) -> String {
    let mut text = format!("{} entries\n", rows.len());
    let mut groups: Vec<(String, usize)> = Vec::new();
    for row in rows {
        let group = summary_group(row);
        match groups.iter_mut().find(|(name, _)| *name == group) {
            Some((_, count)) => *count += 1,
            None => groups.push((group, 1)),
        }
    }
    groups.sort_by(|left, right| left.0.cmp(&right.0));
    for (name, count) in groups {
        let _ = writeln!(text, "  {name} {count}");
    }
    for row in rows.iter().filter(|row| row.placed.rva.is_none()) {
        let _ = writeln!(
            text,
            "  UNRESOLVED {} {}: {}",
            row.name,
            format_rva(row.old_rva),
            row.placed.note
        );
    }
    text
}

fn delta(row: &Row) -> String {
    let Some(rva) = row.placed.rva else {
        return String::new();
    };
    if rva < row.old_rva {
        return format!("-{}", format_rva(row.old_rva - rva));
    }
    format!("+{}", format_rva(rva - row.old_rva))
}

/// The old -> new review table, markdown.
pub(crate) fn write_table(rows: &[Row], path: &Path) -> Result<()> {
    let mut lines = vec![
        "| entry | old RVA | new RVA | delta | method | confidence | symbol / note |".to_owned(),
        "|---|---|---|---|---|---|---|".to_owned(),
    ];
    for row in rows {
        let placed = &row.placed;
        let shown = placed
            .rva
            .map_or_else(|| "UNRESOLVED".to_owned(), format_rva);
        let note = if placed.note.is_empty() {
            String::new()
        } else {
            format!("; {}", placed.note)
        };
        let detail =
            format!("{}{note}", limit_text(&row.label, TABLE_LABEL_LIMIT)).replace('|', "\\|");
        lines.push(format!(
            "| {} | {} | {shown} | {} | {} | {} | {detail} |",
            row.name,
            format_rva(row.old_rva),
            delta(row),
            placed.method.name(),
            placed.confidence.name()
        ));
    }
    write_lines(path, &lines)
}

/// Old RVAs quoted in comments are not rewritten; lists them for a manual fix.
pub(crate) fn old_rva_comments(text: &str, old: &SymbolTable) -> Result<String> {
    let hex = Regex::new(HEX_PATTERN)?;
    let mut report = String::new();
    for (index, line) in text.split('\n').enumerate() {
        let Some(position) = line.find(COMMENT_MARKER) else {
            continue;
        };
        let comment = line
            .get(position + COMMENT_MARKER.len()..)
            .unwrap_or_default();
        for literal in hex.find_iter(comment) {
            let value = parse_literal(literal.as_str());
            let is_old_rva = value > MINIMUM_COMMENT_RVA && old.has_symbol_at(value);
            if !is_old_rva {
                continue;
            }
            let name = old
                .starting_at(value)
                .first()
                .map_or_default(|symbol| undecorate(&symbol.name));
            let _ = writeln!(
                report,
                "  comment line {}: {} is an old RVA ({})",
                index + 1,
                literal.as_str(),
                limit_text(&name, SYMBOL_LABEL_LIMIT)
            );
        }
    }
    Ok(report)
}
