//! `new-signature-table`: write the signature table the DLL falls back on when
//! msedge.dll is not the build offsets.h is pinned to (signatures.g.h).
//!
//! Every `rva` entry of the offsets becomes a row, keyed by the value the same name
//! has in the key offsets (the pinned offsets.h; by default the offsets themselves).
//!
//! ```text
//! function  up to four probes: a strict and a tolerant signature of the function's
//!           opening, and of a window further in, as a second opinion
//! callee    a function with no signature of its own: the probes of a function that
//!           calls it, and where in that function the call's rel32 is
//! site      a probe at the patch site itself
//! inside    a site with no usable bytes of its own: a fixed distance into the
//!           function that holds it
//! data      the probes of a function that refers to it (or to data beside it), and
//!           where in that function the RIP-relative displacement is
//! ```
//!
//! Each row also carries the features (the panel's switches) that use it, so a
//! feature whose entries do not all resolve turns off alone. Entries are signed in
//! parallel; the rows keep offsets.h's order.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use rayon::prelude::*;

use crate::binary::edge_dll::{file_version, installed_dll};
use crate::binary::image::PeImage;
use crate::checkout::{offsets_or_default, signature_table_header, signature_table_or_default};
use crate::commands::signatures::sign_entry::{sign_entry, Rules, SignedEntry, TableContext};
use crate::error::{Error, Result};
use crate::signatures::code::references::{call_references, rip_references};
use crate::signatures::probes::Signer;
use crate::signatures::source::features::FeatureBits;
use crate::signatures::source::format::{is_table_fresh, RowKind};
use crate::signatures::source::offsets::{
    offset_entries, pinned_version, unplaced_names, BaseName, OffsetEntry,
};
use crate::signatures::source::usage::usage_features;
use crate::signatures::EntryKind;
use crate::text::{read_source_text, write_text};

const TABLE_NAMESPACE: &str = "edgeplus::edge155::signatures";
/// Data laid out this close to other data is taken to move with it; the step is the
/// alignment of the objects (pointers, `VectorIcons`).
const NEIGHBOUR_REACH: i64 = 0x100;
const NEIGHBOUR_STEP: usize = 8;

/// What to sign and where to write it.
#[derive(clap::Args)]
pub(crate) struct NewSignatureTable {
    /// The msedge.dll to sign (default: the pinned build's).
    #[arg(long)]
    dll: Option<PathBuf>,
    /// The offsets.h of that dll (default: the checkout's).
    #[arg(long)]
    offsets: Option<PathBuf>,
    /// The offsets.h whose names and values key the table (default: --offsets).
    #[arg(long)]
    key_offsets: Option<PathBuf>,
    /// The dll's version, for the header (default: its file version).
    #[arg(long)]
    version: Option<String>,
    /// The table to write (default: the checkout's signatures.g.h).
    #[arg(long)]
    out: Option<PathBuf>,
    /// Only verify that the table lists exactly offsets.h's entries; exit 1 when not.
    #[arg(long = "check")]
    should_only_check: bool,
}

impl NewSignatureTable {
    /// Writes the table, or with `--check` fails when it is stale.
    pub(crate) fn run(self) -> Result<ExitCode> {
        let offsets = offsets_or_default(self.offsets.clone());
        let out = signature_table_or_default(self.out.clone());
        if !self.should_only_check {
            write_table(&self, &offsets, &out)?;
            return Ok(ExitCode::SUCCESS);
        }
        let is_fresh = is_table_fresh(
            &read_source_text(&offsets)?,
            &read_source_text(&out)?,
            (&offsets.to_string_lossy(), &out.to_string_lossy()),
        )?;
        Ok(if is_fresh {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        })
    }
}

/// Signs the dll and writes the table.
fn write_table(options: &NewSignatureTable, offsets: &Path, out: &Path) -> Result<()> {
    let stopwatch = Instant::now();
    let source_text = read_source_text(offsets)?;
    let dll = match &options.dll {
        Some(dll) => dll.clone(),
        None => installed_dll(&pinned_version(&source_text)?),
    };
    if !dll.is_file() {
        return Err(Error::new(format!("no msedge.dll at {}", dll.display())));
    }
    let image = PeImage::open(&dll)?;
    let version = match &options.version {
        Some(version) => version.clone(),
        None => file_version(&image)?,
    };
    let header_path = signature_table_header();
    let bits = FeatureBits::read(
        &read_source_text(&header_path)?,
        &header_path.to_string_lossy(),
    )?;
    let source_root = offsets
        .parent()
        .and_then(Path::parent)
        .unwrap_or(Path::new("."));
    let usage = usage_features(source_root, &bits)?;
    let key_text = match &options.key_offsets {
        Some(path) => read_source_text(path)?,
        None => source_text.clone(),
    };
    let keys: HashMap<String, u32> = offset_entries(&key_text)?
        .into_iter()
        .map(|entry| (entry.name.to_lowercase(), entry.rva))
        .collect();
    let entries: Vec<OffsetEntry> = offset_entries(&source_text)?
        .into_iter()
        .filter(|entry| keys.contains_key(&entry.name.to_lowercase()))
        .collect();
    println!("{} entries of {}", entries.len(), offsets.display());
    let unplaced = unplaced_names(&source_text)?;
    let rules = Rules {
        keys: &keys,
        bits: &bits,
        usage: &usage,
        unplaced: &unplaced,
    };
    let signed = sign_all(&image, &entries, rules)?;
    print_summary(&signed);
    let text = table_text(&signed, &version);
    write_text(out, &text)?;
    println!(
        "wrote {} in {:.1} s",
        out.display(),
        stopwatch.elapsed().as_secs_f64()
    );
    Ok(())
}

/// Data nothing in code refers to may sit beside data something does: the steps to
/// look at around every datum, nearest first and the lower one first.
fn neighbour_steps() -> Vec<i64> {
    let mut steps: Vec<i64> = (-NEIGHBOUR_REACH..=NEIGHBOUR_REACH)
        .step_by(NEIGHBOUR_STEP)
        .collect();
    steps.sort_by_key(|step| step.abs());
    steps
}

fn sign_all(
    image: &PeImage,
    entries: &[OffsetEntry],
    rules: Rules<'_>,
) -> Result<Vec<SignedEntry>> {
    let kinds: Vec<EntryKind> = entries
        .iter()
        .map(|entry| EntryKind::classify(image, entry.rva))
        .collect();
    let steps = neighbour_steps();
    let mut data_targets = HashSet::new();
    let mut code_targets = HashSet::new();
    for (entry, kind) in entries.iter().zip(&kinds) {
        if *kind != EntryKind::Data {
            code_targets.insert(entry.rva);
            continue;
        }
        for step in &steps {
            let neighbour = u32::try_from(i64::from(entry.rva) + step)?;
            data_targets.insert(neighbour);
        }
    }
    let (references, callers) = rayon::join(
        || rip_references(image, &data_targets),
        || call_references(image, &code_targets),
    );
    let context = TableContext {
        signer: Signer::new(image),
        references,
        callers,
        rules,
        neighbour_steps: steps,
        base_name: BaseName::new()?,
    };
    Ok(entries
        .par_iter()
        .zip(kinds.par_iter())
        .enumerate()
        .map(|(index, (entry, kind))| sign_entry(&context, index, entry, *kind))
        .collect())
}

fn print_summary(signed: &[SignedEntry]) {
    let counts: Vec<String> = EntryKind::ALL
        .iter()
        .map(|kind| {
            let total = signed.iter().filter(|entry| entry.kind == *kind).count();
            let done = signed
                .iter()
                .filter(|entry| entry.kind == *kind && entry.is_signed)
                .count();
            format!("{} {done}/{total}", kind.label())
        })
        .collect();
    let by_caller = signed.iter().filter(|entry| entry.is_by_caller).count();
    println!(
        "signed: {} (of the functions and sites, {by_caller} by a caller)",
        counts.join(", ")
    );
    let rows: Vec<String> = RowKind::ALL
        .iter()
        .map(|kind| {
            let count = signed
                .iter()
                .filter(|entry| entry.row_kind == *kind)
                .count();
            format!("{} {count}", kind.name())
        })
        .collect();
    println!("rows: {}", rows.join(", "));
}

fn table_text(signed: &[SignedEntry], version: &str) -> String {
    let unplaced_features = signed
        .iter()
        .filter(|entry| entry.is_unplaced)
        .fold(0, |sum, entry| sum | entry.features);
    let mask_lines: Vec<&str> = signed
        .iter()
        .filter_map(|entry| entry.mask_line.as_deref())
        .collect();
    let rows: Vec<&str> = signed.iter().map(|entry| entry.line.as_str()).collect();
    let mut text = String::new();
    let _ = write!(
        text,
        "// signatures.g.h - GENERATED by tools/re/New-SignatureTable.ps1; do not edit.\n\
         // Signed from msedge.dll {version}; keyed by the RVAs of offsets.h.\n\
         #pragma once\n#include \"edge/resolve/signatures/signature_table.h\"\n\n\
         // clang-format off\n\
         namespace {TABLE_NAMESPACE} {{\n\n\
         inline constexpr char kSignedBuild[] = \"{version}\";\n\n\
         // The features that call an entry offsets.h lists as unplaced: stood down even on the pinned build.\n\
         inline constexpr uint16_t kUnplacedFeatures = {unplaced_features};\n\n\
         // Where each body's moving 4-byte fields sit (signature_table.h's Body).\n\
         {}\n\n\
         inline constexpr Entry kEntries[] = {{\n\
         {}\n}};\n\n}}  // namespace {TABLE_NAMESPACE}\n\
         // clang-format on\n",
        mask_lines.join("\n"),
        rows.join("\n"),
    );
    text
}
