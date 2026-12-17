//! `show-disassembly`: disassemble named msedge.dll functions, resolving call, jump
//! and lea targets to PDB symbols. The public PDB records no size for most functions;
//! `size` sets how many bytes to read then (at most `max` when the PDB has one).

use std::fmt::Write as _;

use crate::binary::edge_dll::image_or_default;
use crate::binary::image::PeImage;
use crate::disasm::instructions::instructions;
use crate::error::Result;
use crate::pdb::dbghelp::Dbghelp;

/// The mnemonics whose target is named: calls, jumps of every kind and `lea`.
const NAMED_TARGET_PREFIXES: [&str; 3] = ["call", "lea", "j"];

/// Named functions of the installed build to list.
#[derive(clap::Args)]
pub(crate) struct ShowDisassembly {
    /// The folder holding msedge.dll.pdb.
    cache: String,
    /// The functions.
    #[arg(required = true)]
    name: Vec<String>,
    /// Bytes to read when the PDB records no size.
    #[arg(long = "size", value_name = "SIZE", default_value_t = 400)]
    without_size: usize,
    /// The most bytes to read when it does.
    #[arg(long = "max", value_name = "MAX", default_value_t = 500)]
    maximum: usize,
}

impl ShowDisassembly {
    /// Prints the listing.
    pub(crate) fn run(self) -> Result<()> {
        print!("{}", self.listing(&image_or_default(None)?)?);
        Ok(())
    }

    /// The listing of each named function.
    fn listing(&self, image: &PeImage) -> Result<String> {
        let symbols = Dbghelp::open(&image.path.to_string_lossy(), &self.cache, false)?;
        let mut text = String::new();
        for name in &self.name {
            let Some(function) = symbols.symbol_named(name)? else {
                let _ = write!(text, "\n### {name}: not found\n");
                continue;
            };
            let length = if function.size == 0 {
                self.without_size
            } else {
                usize::try_from(function.size)?.min(self.maximum)
            };
            let _ = write!(
                text,
                "\n### {name}  rva {:x}  size {length}\n",
                function.rva
            );
            let start = u32::try_from(function.rva)?;
            for instruction in instructions(image, start, length) {
                let is_target_shown = NAMED_TARGET_PREFIXES
                    .iter()
                    .any(|prefix| instruction.mnemonic.starts_with(prefix));
                let owner = instruction
                    .target
                    .filter(|_| is_target_shown)
                    .and_then(|target| symbols.symbol_at(target));
                let note = owner.map_or_else(String::new, |(owner, displacement)| {
                    let suffix = if displacement == 0 {
                        String::new()
                    } else {
                        format!("+0x{displacement:x}")
                    };
                    format!(" ; -> {}{suffix}", owner.name)
                });
                let _ = writeln!(
                    text,
                    "  {:06x}: {}{note}",
                    instruction.rva, instruction.text
                );
            }
        }
        Ok(text)
    }
}
