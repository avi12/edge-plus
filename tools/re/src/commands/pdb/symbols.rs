//! The PDB listings: `get-pdb-key`, `get-symbols`, `export-symbols` and `get-types`,
//! through dbghelp.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::binary::edge_dll::{edge_dll, image_or_default, pdb_key};
use crate::error::Result;
use crate::pdb::dbghelp::Dbghelp;
use crate::text::write_lines;

const PDB_EXTENSION: &str = ".pdb";
const NO_CACHE: &str = ".";
const DEFAULT_SPLIT_MASKS: [&str; 4] = [
    "*SplitTab*",
    "*MultiContents*",
    "*SplitWindow*",
    "*split_window*",
];

/// The PE whose PDB key to print.
#[derive(clap::Args)]
pub(crate) struct GetPdbKey {
    /// The PE (default: the installed msedge.dll).
    #[arg(long)]
    dll: Option<PathBuf>,
}

impl GetPdbKey {
    /// Prints "name key" and the symbol-server URL of the image's PDB.
    pub(crate) fn run(self) -> Result<()> {
        let key = pdb_key(&image_or_default(self.dll.as_deref())?)?;
        print!("{} {}\n{}\n", key.name, key.key, key.url());
        Ok(())
    }
}

/// The symbols to list.
#[derive(clap::Args)]
pub(crate) struct GetSymbols {
    /// The folder holding msedge.dll.pdb.
    cache: String,
    /// dbghelp masks (default: the split-view classes).
    mask: Vec<String>,
}

impl GetSymbols {
    /// Prints "0xRVA<TAB>undecorated name" of the symbols matching each mask, by RVA
    /// then name, each once; the count goes to stderr.
    pub(crate) fn run(self) -> Result<()> {
        let masks = if self.mask.is_empty() {
            DEFAULT_SPLIT_MASKS.map(str::to_owned).to_vec()
        } else {
            self.mask
        };
        print!("{}", get_symbols(&edge_dll()?, &self.cache, &masks)?);
        Ok(())
    }
}

/// The PDB to list in full.
#[derive(clap::Args)]
pub(crate) struct ExportSymbols {
    /// The msedge.dll.pdb.
    #[arg(long)]
    pdb: PathBuf,
    /// The TSV to write.
    #[arg(long)]
    out: PathBuf,
}

impl ExportSymbols {
    /// Writes the listing; the count goes to stderr.
    pub(crate) fn run(self) -> Result<()> {
        eprint!("{}", export_symbols(&self.pdb, &self.out)?);
        Ok(())
    }
}

/// The types whose layouts to print.
#[derive(clap::Args)]
pub(crate) struct GetTypes {
    /// The cache folder, or the path of msedge.dll.pdb.
    source: String,
    /// The types.
    #[arg(required = true)]
    name: Vec<String>,
}

impl GetTypes {
    /// Prints each type's member layout.
    pub(crate) fn run(self) -> Result<()> {
        print!("{}", get_types(&self.source, &edge_dll()?, &self.name)?);
        Ok(())
    }
}

fn get_symbols(dll: &Path, cache: &str, masks: &[String]) -> Result<String> {
    let symbols = Dbghelp::open(&dll.to_string_lossy(), cache, false)?;
    let mut rows = Vec::new();
    for mask in masks {
        rows.extend(symbols.enumerate(mask)?);
    }
    rows.sort_by(|left, right| {
        left.rva
            .cmp(&right.rva)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
    });
    rows.dedup_by(|right, left| {
        left.rva == right.rva && left.name.eq_ignore_ascii_case(&right.name)
    });
    let mut text = String::new();
    for symbol in &rows {
        let _ = writeln!(text, "0x{:08x}\t{}", symbol.rva, symbol.name);
    }
    eprintln!("{} symbols", rows.len());
    Ok(text)
}

/// Every symbol of a PDB as "rva<TAB>size<TAB>decorated name", written to `out`; needs
/// only the PDB, so an old build can be listed after Edge has replaced its dll. Returns
/// the count line.
pub(crate) fn export_symbols(pdb: &Path, out: &Path) -> Result<String> {
    let symbols = Dbghelp::open(&pdb.to_string_lossy(), NO_CACHE, true)?;
    let lines: Vec<String> = symbols
        .enumerate("*")?
        .iter()
        .map(|symbol| format!("{:x}\t{}\t{}", symbol.rva, symbol.size, symbol.name))
        .collect();
    write_lines(out, &lines)?;
    Ok(format!("{} symbols\n", lines.len()))
}

/// The member layout of each type: from a PDB path directly, or from the installed
/// image and a cache folder.
fn get_types(source: &str, dll: &Path, names: &[String]) -> Result<String> {
    let is_pdb = source.to_lowercase().ends_with(PDB_EXTENSION);
    let symbols = if is_pdb {
        Dbghelp::open(source, NO_CACHE, false)?
    } else {
        Dbghelp::open(&dll.to_string_lossy(), source, false)?
    };
    let mut text = String::new();
    for name in names {
        let _ = write!(text, "\n== {name} ==\n");
        let Some((members, length)) = symbols.members(name)? else {
            text.push_str("  (type not found)\n");
            continue;
        };
        if let Some(length) = length {
            let _ = writeln!(text, "  sizeof = {length} (0x{length:x})");
        }
        for member in members {
            let offset = format!("{:x}", member.offset);
            let _ = writeln!(
                text,
                "  +0x{offset:<4} {:>4}  {} : {}",
                member.size, member.name, member.type_name
            );
        }
    }
    Ok(text)
}
