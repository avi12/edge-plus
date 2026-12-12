//! The arguments of the commands that read the public PDB.

use std::path::PathBuf;

use crate::binary::edge_dll::edge_dll;
use crate::cli::{image_or_default, repository, OFFSETS};
use crate::commands::pdb::port_offsets::{self, PortOptions};
use crate::commands::pdb::symbols;
use crate::error::Result;

const DEFAULT_SPLIT_MASKS: [&str; 4] = [
    "*SplitTab*",
    "*MultiContents*",
    "*SplitWindow*",
    "*split_window*",
];

#[derive(clap::Args)]
pub(crate) struct PortOffsets {
    /// The offsets.h to port.
    #[arg(long)]
    offsets: Option<PathBuf>,
    #[arg(long)]
    old_pdb: PathBuf,
    #[arg(long)]
    new_pdb: PathBuf,
    #[arg(long)]
    new_dll: PathBuf,
    /// The old build's dll, if it is still there (adds the shape check).
    #[arg(long)]
    old_dll: Option<PathBuf>,
    /// Write the review table (markdown) here.
    #[arg(long)]
    table: Option<PathBuf>,
    /// Rewrite offsets.h in place.
    #[arg(long)]
    apply: bool,
    #[arg(long)]
    allow_unresolved: bool,
    /// "NAME=0xNEW:why": a hand-verified RVA the PDB cannot place.
    #[arg(long = "override")]
    overrides: Vec<String>,
}

impl PortOffsets {
    pub(crate) fn run(self) -> Result<()> {
        let options = PortOptions {
            offsets: self.offsets.unwrap_or_else(|| repository().join(OFFSETS)),
            old_pdb: self.old_pdb,
            new_pdb: self.new_pdb,
            new_dll: self.new_dll,
            old_dll: self.old_dll,
            table: self.table,
            should_apply: self.apply,
            can_leave_unresolved: self.allow_unresolved,
            overrides: self.overrides,
        };
        print!("{}", port_offsets::run(&options)?);
        Ok(())
    }
}

#[derive(clap::Args)]
pub(crate) struct GetPdbKey {
    /// The PE (default: the installed msedge.dll).
    #[arg(long)]
    dll: Option<PathBuf>,
}

impl GetPdbKey {
    pub(crate) fn run(self) -> Result<()> {
        print!(
            "{}",
            symbols::get_pdb_key(&image_or_default(self.dll.as_ref())?)?
        );
        Ok(())
    }
}

#[derive(clap::Args)]
pub(crate) struct GetSymbols {
    /// The folder holding msedge.dll.pdb.
    cache: String,
    /// dbghelp masks (default: the split-view classes).
    mask: Vec<String>,
}

impl GetSymbols {
    pub(crate) fn run(self) -> Result<()> {
        let masks = if self.mask.is_empty() {
            DEFAULT_SPLIT_MASKS.map(str::to_owned).to_vec()
        } else {
            self.mask
        };
        print!(
            "{}",
            symbols::get_symbols(&edge_dll()?, &self.cache, &masks)?
        );
        Ok(())
    }
}

#[derive(clap::Args)]
pub(crate) struct ExportSymbols {
    #[arg(long)]
    pdb: PathBuf,
    #[arg(long)]
    out: PathBuf,
}

impl ExportSymbols {
    pub(crate) fn run(self) -> Result<()> {
        eprint!("{}", symbols::export_symbols(&self.pdb, &self.out)?);
        Ok(())
    }
}

#[derive(clap::Args)]
pub(crate) struct GetTypes {
    /// The cache folder, or the path of msedge.dll.pdb.
    source: String,
    /// The types.
    #[arg(required = true)]
    name: Vec<String>,
}

impl GetTypes {
    pub(crate) fn run(self) -> Result<()> {
        print!(
            "{}",
            symbols::get_types(&self.source, &edge_dll()?, &self.name)?
        );
        Ok(())
    }
}
