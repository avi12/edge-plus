//! `show-disassembly`: disassemble named msedge.dll functions, resolving call, jump
//! and lea targets to PDB symbols. The public PDB records no size for most functions;
//! `size` sets how many bytes to read then (at most `max` when the PDB has one).

use std::fmt::Write as _;

use crate::binary::image::PeImage;
use crate::disasm::instructions::instructions;
use crate::error::Result;
use crate::pdb::dbghelp::Dbghelp;

/// The mnemonics whose target is named: calls, jumps of every kind and `lea`.
const NAMED_TARGET_PREFIXES: [&str; 3] = ["call", "lea", "j"];

/// How much of each function to read.
pub(crate) struct Lengths {
    pub(crate) without_size: usize,
    pub(crate) maximum: usize,
}

/// The listing of each named function.
pub(crate) fn run(
    image: &PeImage,
    cache: &str,
    names: &[String],
    lengths: &Lengths,
) -> Result<String> {
    let symbols = Dbghelp::open(&image.path.to_string_lossy(), cache, false)?;
    let mut text = String::new();
    for name in names {
        let Some(function) = symbols.symbol_named(name)? else {
            let _ = write!(text, "\n### {name}: not found\n");
            continue;
        };
        let length = if function.size == 0 {
            lengths.without_size
        } else {
            usize::try_from(function.size)?.min(lengths.maximum)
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
