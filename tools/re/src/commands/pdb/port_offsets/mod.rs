//! `port-offsets`: port app/dll/src/edge/offsets.h from one msedge.dll build to the
//! next, from the two public PDBs.
//!
//! Each PDB is listed once (`export-symbols`, cached next to it as `<pdb>.tsv`). For
//! every RVA in the `rva` / `addr` namespaces it
//!
//! 1. finds the symbol(s) at the old RVA and looks each name up in the new PDB
//!    ("symbol", or "symbol+rank" when the name is shared by several symbols);
//! 2. else (a patch site inside a function) finds the containing old function and
//!    carries the displacement over ("func+disp");
//! 3. checks the result: a function's size must match its old size (or is flagged), a
//!    func+disp site must land on an instruction boundary of the new image, and with
//!    the old dll the opening instructions of both functions must have the same
//!    mnemonics.
//!
//! Anything it cannot place with confidence is "unresolved" and is left unchanged when
//! applying, which is refused while any entry is unresolved unless allowed. Hex
//! literals in comments that name an old RVA are listed so they can be fixed by hand.

mod offsets_file;
mod resolve;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::binary::image::PeImage;
use crate::commands::pdb::symbols::export_symbols;
use crate::error::{Error, Result};
use crate::pdb::dbghelp::undecorate;
use crate::pdb::symbol_table::SymbolTable;
use offsets_file::{old_rva_comments, summary, write_table, OffsetsSource, Row};
use resolve::{read_override, Resolver};

/// What to port, and what to write.
pub(crate) struct PortOptions {
    pub(crate) offsets: PathBuf,
    pub(crate) old_pdb: PathBuf,
    pub(crate) new_pdb: PathBuf,
    pub(crate) new_dll: PathBuf,
    pub(crate) old_dll: Option<PathBuf>,
    pub(crate) table: Option<PathBuf>,
    pub(crate) should_apply: bool,
    pub(crate) can_leave_unresolved: bool,
    pub(crate) overrides: Vec<String>,
}

/// The symbols of a PDB, listed once into `<pdb>.tsv`.
fn import_symbols(pdb: &Path) -> Result<SymbolTable> {
    let mut listing = pdb.as_os_str().to_owned();
    listing.push(".tsv");
    let listing = PathBuf::from(listing);
    if !listing.is_file() {
        eprint!("{}", export_symbols(pdb, &listing)?);
    }
    SymbolTable::read(&listing)
}

pub(crate) fn run(options: &PortOptions) -> Result<String> {
    let source = OffsetsSource::read(&options.offsets)?;
    let old = import_symbols(&options.old_pdb)?;
    let new = import_symbols(&options.new_pdb)?;
    let new_image = PeImage::open(&options.new_dll)?;
    let old_image = options
        .old_dll
        .as_deref()
        .filter(|path| path.is_file())
        .map(PeImage::open)
        .transpose()?;
    let resolver = Resolver {
        old: &old,
        new: &new,
        new_image: &new_image,
        old_image: old_image.as_ref(),
    };
    let overrides: HashMap<String, _> = options
        .overrides
        .iter()
        .filter_map(|spec| read_override(spec))
        .collect();
    let rows: Vec<Row> = source
        .entries()?
        .into_iter()
        .map(|entry| {
            let old_rva = u64::from(entry.rva);
            let placed = overrides
                .get(&entry.name)
                .cloned()
                .unwrap_or_else(|| resolver.resolve(old_rva));
            let label = old
                .starting_at(old_rva)
                .first()
                .map_or_default(|symbol| undecorate(&symbol.name));
            Row {
                name: entry.name,
                old_rva,
                placed,
                label,
            }
        })
        .collect();
    let mut report = summary(&rows);
    if let Some(table) = &options.table {
        write_table(&rows, table)?;
    }
    let mut final_text = source.text.clone();
    if options.should_apply {
        let has_unresolved = rows.iter().any(|row| row.placed.rva.is_none());
        if has_unresolved && !options.can_leave_unresolved {
            return Err(Error::new(
                "refusing to apply with unresolved entries (use --allow-unresolved)",
            ));
        }
        final_text = source.rewritten(&rows)?;
        source.write_applied(&rows)?;
        report.push_str(
            "offsets.h rewritten (clang-format it; bump kVersion* and the panel pin by hand)\n",
        );
    }
    report.push_str(&old_rva_comments(&final_text, &old)?);
    Ok(report)
}
