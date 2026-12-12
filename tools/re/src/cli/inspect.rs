//! The arguments of the commands that read builds directly.

use std::path::PathBuf;

use crate::binary::image::PeImage;
use crate::cli::{image_or_default, parse_rvas};
use crate::commands::inspect::find_references::ReferenceKind;
use crate::commands::inspect::show_disassembly::Lengths;
use crate::commands::inspect::{
    compare_function, find_bytes, find_references, show_disassembly, show_rva,
};
use crate::commands::port::BuildPair;
use crate::error::Result;
use crate::text::parse_hex_rva;

#[derive(clap::Args)]
pub(crate) struct CompareFunction {
    /// Hex RVA in the old build.
    old_rva: String,
    /// Hex RVA in the new build.
    new_rva: String,
    #[command(flatten)]
    builds: BuildPair,
    /// The most bytes of each function to read.
    #[arg(long, default_value_t = 1500)]
    max: usize,
}

impl CompareFunction {
    pub(crate) fn run(self) -> Result<()> {
        let (old, new) = self.builds.open()?;
        let rvas = (parse_hex_rva(&self.old_rva)?, parse_hex_rva(&self.new_rva)?);
        print!("{}", compare_function::run(&old, &new, rvas, self.max)?);
        Ok(())
    }
}

#[derive(clap::Args)]
pub(crate) struct ShowRva {
    /// The RVAs, hex.
    #[arg(required = true)]
    rva: Vec<String>,
    /// The msedge.dll to read (default: the highest installed; `MSEDGE_DLL` overrides).
    #[arg(long)]
    dll: Option<PathBuf>,
    /// Bytes to read at each RVA.
    #[arg(long, default_value_t = 160)]
    size: usize,
}

impl ShowRva {
    pub(crate) fn run(self) -> Result<()> {
        let image = image_or_default(self.dll.as_ref())?;
        print!(
            "{}",
            show_rva::run(&image, &parse_rvas(&self.rva)?, self.size)
        );
        Ok(())
    }
}

#[derive(clap::Args)]
pub(crate) struct ShowDisassembly {
    /// The folder holding msedge.dll.pdb.
    cache: String,
    /// The functions.
    #[arg(required = true)]
    name: Vec<String>,
    /// Bytes to read when the PDB records no size.
    #[arg(long, default_value_t = 400)]
    size: usize,
    /// The most bytes to read when it does.
    #[arg(long, default_value_t = 500)]
    max: usize,
}

impl ShowDisassembly {
    pub(crate) fn run(self) -> Result<()> {
        let lengths = Lengths {
            without_size: self.size,
            maximum: self.max,
        };
        let image = image_or_default(None)?;
        print!(
            "{}",
            show_disassembly::run(&image, &self.cache, &self.name, &lengths)?
        );
        Ok(())
    }
}

#[derive(clap::Args)]
pub(crate) struct FindReferences {
    /// The target RVAs, hex.
    #[arg(required = true)]
    rva: Vec<String>,
    /// Call (call/jmp rel32) or rip (RIP-relative operand).
    #[arg(long, value_enum, default_value_t = ReferenceKind::Call)]
    kind: ReferenceKind,
    /// The msedge.dll to scan.
    #[arg(long)]
    dll: Option<PathBuf>,
}

impl FindReferences {
    pub(crate) fn run(self) -> Result<()> {
        let image: PeImage = image_or_default(self.dll.as_ref())?;
        print!(
            "{}",
            find_references::run(&image, &parse_rvas(&self.rva)?, self.kind)
        );
        Ok(())
    }
}

#[derive(clap::Args)]
pub(crate) struct FindBytes {
    /// Hex bytes separated by spaces, ?? for any byte.
    pattern: String,
    /// The msedge.dll to scan.
    #[arg(long)]
    dll: Option<PathBuf>,
    /// Stop after this many hits.
    #[arg(long, default_value_t = 50)]
    max: usize,
}

impl FindBytes {
    pub(crate) fn run(self) -> Result<()> {
        let image = image_or_default(self.dll.as_ref())?;
        print!("{}", find_bytes::run(&image, &self.pattern, self.max)?);
        Ok(())
    }
}
