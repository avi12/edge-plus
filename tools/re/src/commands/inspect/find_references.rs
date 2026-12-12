//! `find-references`: who calls an RVA, or reads a datum at it, in an msedge.dll with
//! no PDB. Scans .text for `call`/`jmp rel32` landing on each RVA (call) or for
//! RIP-relative operands addressing it (rip), and names the function (per .pdata)
//! around each hit. Give every RVA of a question in one run: the scan is of the whole
//! image.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;

use clap::ValueEnum;

use crate::binary::image::PeImage;
use crate::signatures::code::references::{call_references, rip_references};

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

/// The report: each target's sites and the function around each.
pub(crate) fn run(image: &PeImage, targets: &[u32], kind: ReferenceKind) -> String {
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
