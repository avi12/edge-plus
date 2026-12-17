//! `compare-function`: diff one function between two msedge.dll builds, instruction by
//! instruction. Decodes the function at each RVA (the whole function per .pdata, at
//! most `max` bytes), blanks call, jump and RIP targets, and prints only the
//! instructions that differ, so a moved struct offset, vtable slot or immediate stands
//! out. Same instruction count and no diff lines means the same function.

use std::fmt::Write as _;

use crate::binary::image::PeImage;
use crate::commands::port::BuildPair;
use crate::disasm::line_diff::align;
use crate::disasm::shape::Shaper;
use crate::error::Result;
use crate::matching::sides::listed_body;
use crate::text::parse_hex_rva;

const SHOWN_LINES: usize = 80;

/// One function in two builds.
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
    /// Prints the diff.
    pub(crate) fn run(self) -> Result<()> {
        let (old, new) = self.builds.open()?;
        let rvas = (parse_hex_rva(&self.old_rva)?, parse_hex_rva(&self.new_rva)?);
        print!("{}", diff(&old, &new, rvas, self.max)?);
        Ok(())
    }
}

/// The diff of the function at `rvas.0` in `old` against `rvas.1` in `new`.
fn diff(old: &PeImage, new: &PeImage, rvas: (u32, u32), maximum: usize) -> Result<String> {
    let old_body = listed_body(old, rvas.0, maximum);
    let new_body = listed_body(new, rvas.1, maximum);
    let mut shaper = Shaper::new()?;
    let old_shapes = shaper.shape_ids(&old_body);
    let new_shapes = shaper.shape_ids(&new_body);
    let mut text = format!(
        "old {} instructions, new {} instructions\n",
        old_body.len(),
        new_body.len()
    );
    let mut shown = 0;
    for pair in align(&old_shapes, &new_shapes) {
        let line = match pair {
            (Some(_), Some(_)) | (None, None) => continue,
            (Some(index), None) => old_body.get(index).map(|instruction| ('-', instruction)),
            (None, Some(index)) => new_body.get(index).map(|instruction| ('+', instruction)),
        };
        shown += 1;
        if shown > SHOWN_LINES {
            continue;
        }
        if let Some((sign, instruction)) = line {
            let _ = writeln!(text, "{sign} {:x} {}", instruction.rva, instruction.text);
        }
    }
    if shown == 0 {
        text.push_str("identical but for relocations\n");
    } else if shown > SHOWN_LINES {
        let _ = writeln!(text, "... {shown} differing instructions in all");
    }
    Ok(text)
}
