//! `find-references`: who calls an RVA, or reads a datum at it, in an msedge.dll with
//! no PDB. Scans .text for `call`/`jmp rel32` landing on each RVA (call) or for
//! RIP-relative operands addressing it (rip), and names the function (per .pdata)
//! around each hit. Give every RVA of a question in one run: the scan is of the whole
//! image.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::path::PathBuf;

use clap::ValueEnum;

use crate::binary::edge_dll::image_or_default;
use crate::binary::image::PeImage;
use crate::error::Result;
use crate::signatures::code::references::{call_references, rip_references};
use crate::text::parse_hex_rvas;

/// Which references to look for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, ValueEnum)]
pub(crate) enum ReferenceKind {
    /// `call` / `jmp` rel32.
    Call,
    /// A RIP-relative memory operand.
    Rip,
}

/// The sites referring to each target, as displacement RVAs (or call opcodes).
pub(crate) fn find(
    image: &PeImage,
    targets: &[u32],
    kind: ReferenceKind,
) -> BTreeMap<u32, Vec<u32>> {
    let wanted: HashSet<u32> = targets.iter().copied().collect();
    match kind {
        ReferenceKind::Call => call_references(image, &wanted)
            .into_iter()
            .map(|(target, sites)| (target, sites.into_iter().map(|site| site - 1).collect()))
            .collect(),
        ReferenceKind::Rip => rip_references(image, &wanted)
            .into_iter()
            .map(|(target, sites)| {
                (
                    target,
                    sites
                        .into_iter()
                        .map(|site| site.displacement_rva)
                        .collect(),
                )
            })
            .collect(),
    }
}

/// The RVAs to find references to.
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
    /// Prints the report.
    pub(crate) fn run(self) -> Result<()> {
        let image = image_or_default(self.dll.as_deref())?;
        print!("{}", report(&image, &parse_hex_rvas(&self.rva)?, self.kind));
        Ok(())
    }
}

/// The report: each target's sites and the function around each.
fn report(image: &PeImage, targets: &[u32], kind: ReferenceKind) -> String {
    let found = find(image, targets, kind);
    let mut text = String::new();
    for (target, sites) in &found {
        let _ = write!(text, "\n### {target:x} ({} hits)\n", sites.len());
        for &site in sites {
            // The owner is looked up by the displacement, one byte after a call's opcode.
            let displacement = if kind == ReferenceKind::Call {
                site + 1
            } else {
                site
            };
            let owner = image
                .nearest_start_below(displacement)
                .map_or_default(|owner| format!("{owner:x}"));
            let _ = writeln!(text, "  site {site:x}  in function {owner}");
        }
    }
    let mut seen = HashSet::new();
    for target in targets {
        if seen.insert(*target) && !found.contains_key(target) {
            let _ = write!(text, "\n### {target:x}: no references\n");
        }
    }
    text
}
