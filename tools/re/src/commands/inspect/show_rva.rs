//! `show-rva`: disassemble code at raw RVAs of an msedge.dll, with no PDB (a build that
//! has none yet). Calls, jumps and RIP-relative operands show their target RVA; a
//! target that holds a C string shows it.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::binary::edge_dll::image_or_default;
use crate::binary::image::PeImage;
use crate::disasm::instructions::instructions;
use crate::error::Result;
use crate::text::parse_hex_rvas;

const MINIMUM_STRING_LENGTH: usize = 4;
const MAXIMUM_STRING_LENGTH: usize = 60;
const FIRST_PRINTABLE: u8 = 0x20;
const PAST_PRINTABLE: u8 = 0x7F;

/// Raw RVAs to list.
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
    /// Prints the listing.
    pub(crate) fn run(self) -> Result<()> {
        let image = image_or_default(self.dll.as_deref())?;
        print!(
            "{}",
            listing(&image, &parse_hex_rvas(&self.rva)?, self.size)
        );
        Ok(())
    }
}

/// The listing of `size` bytes at each RVA.
fn listing(image: &PeImage, rvas: &[u32], size: usize) -> String {
    let build = build_label(&image.path);
    let mut text = String::new();
    for &start in rvas {
        let _ = write!(text, "\n### rva {start:x}  ({build})\n");
        for instruction in instructions(image, start, size) {
            let mut note = String::new();
            if let Some(target) = instruction.target {
                let _ = write!(note, " ; -> {target:x}");
                if let Some(string) = c_string(image, target) {
                    let _ = write!(note, " \"{string}\"");
                }
            }
            let _ = writeln!(text, "  {:x}: {}{note}", instruction.rva, instruction.text);
        }
    }
    text
}

/// The name of the folder the dll sits in: its version, for an installed build.
pub(crate) fn build_label(dll: &Path) -> String {
    dll.parent()
        .and_then(Path::file_name)
        .map_or_default(|name| name.to_string_lossy().into_owned())
}

/// The printable C string at `position` of the mapped image, if one of at least four
/// characters ends in a zero there.
fn c_string(image: &PeImage, position: u64) -> Option<String> {
    let position = u32::try_from(position).ok()?;
    let bytes = image.mapped(position, MAXIMUM_STRING_LENGTH + 1);
    let length = bytes
        .iter()
        .take(MAXIMUM_STRING_LENGTH)
        .take_while(|&&byte| (FIRST_PRINTABLE..PAST_PRINTABLE).contains(&byte))
        .count();
    let is_string = length >= MINIMUM_STRING_LENGTH && bytes.get(length) == Some(&0);
    if !is_string {
        return None;
    }
    Some(String::from_utf8_lossy(bytes.get(..length)?).into_owned())
}
