//! The arguments of the signature table commands.

use std::path::PathBuf;
use std::process::ExitCode;

use crate::cli::{repository, OFFSETS};
use crate::commands::signatures::measure;
use crate::commands::signatures::new_signature_table::{self, TableOptions};
use crate::error::Result;

const SIGNATURE_TABLE: &str = "app/dll/src/edge/resolve/signatures.g.h";

#[derive(clap::Args)]
pub(crate) struct NewSignatureTable {
    /// The msedge.dll to sign (default: the pinned build's).
    #[arg(long)]
    dll: Option<PathBuf>,
    /// The offsets.h of that dll.
    #[arg(long)]
    offsets: Option<PathBuf>,
    /// The offsets.h whose names and values key the table (default: --offsets).
    #[arg(long)]
    key_offsets: Option<PathBuf>,
    /// The dll's version, for the header (default: its file version).
    #[arg(long)]
    version: Option<String>,
    /// The table to write.
    #[arg(long)]
    out: Option<PathBuf>,
    /// Only verify that the table lists exactly offsets.h's entries; exit 1 when not.
    #[arg(long)]
    check: bool,
}

impl NewSignatureTable {
    pub(crate) fn run(self) -> Result<ExitCode> {
        let options = TableOptions {
            dll: self.dll,
            offsets: self.offsets.unwrap_or_else(|| repository().join(OFFSETS)),
            key_offsets: self.key_offsets,
            version: self.version,
            out: self
                .out
                .unwrap_or_else(|| repository().join(SIGNATURE_TABLE)),
            repository: repository(),
        };
        if !self.check {
            new_signature_table::run(&options)?;
            return Ok(ExitCode::SUCCESS);
        }
        let is_fresh = new_signature_table::check(&options)?;
        Ok(if is_fresh {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        })
    }
}

#[derive(clap::Args)]
pub(crate) struct MeasureSignatures {
    /// "label=<msedge.dll>,<offsets.h>", two or more.
    #[arg(long, required = true, num_args = 2..)]
    build: Vec<String>,
    /// The JSON report to write.
    #[arg(long)]
    out: PathBuf,
}

impl MeasureSignatures {
    pub(crate) fn run(self) -> Result<()> {
        measure::run(&self.build, &self.out)
    }
}
