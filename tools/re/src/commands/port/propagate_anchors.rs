//! `propagate-anchors`: grow a set of known old -> new function pairs through the calls
//! and data references inside them. Both functions of each pair are decoded and
//! aligned instruction by instruction (targets blanked); where two aligned
//! instructions both call or address something, the old target became the new one. A
//! pair seen in several places (votes) is almost surely right.

use std::collections::BTreeMap;

use std::path::PathBuf;

use crate::binary::image::PeImage;
use crate::commands::port::BuildPair;
use crate::disasm::line_diff::align;
use crate::disasm::shape::Shaper;
use crate::error::Result;
use crate::matching::anchors::read_pairs;
use crate::matching::sides::listed_body;
use crate::text::write_lines;

/// The known pairs to grow.
#[derive(clap::Args)]
pub(crate) struct PropagateAnchors {
    /// oldRva<TAB>newRva per line.
    #[arg(long)]
    pairs: PathBuf,
    /// The TSV to write.
    #[arg(long)]
    out: PathBuf,
    #[command(flatten)]
    builds: BuildPair,
    /// The most bytes of each function to read.
    #[arg(long, default_value_t = 4000)]
    max: usize,
}

impl PropagateAnchors {
    /// Writes the TSV and prints how many old targets it has.
    pub(crate) fn run(self) -> Result<()> {
        let (old, new) = self.builds.open()?;
        let pairs = read_pairs(&self.pairs)?;
        let (targets, lines) = lines(&old, &new, &pairs, self.max)?;
        write_lines(&self.out, &lines)?;
        println!("{targets} old targets");
        Ok(())
    }
}

/// `old target<TAB>new target<TAB>votes<TAB>candidates of that old target`, old targets
/// by address and their candidates most-voted first; and the count of old targets.
fn lines(
    old: &PeImage,
    new: &PeImage,
    pairs: &[(u32, u32)],
    maximum: usize,
) -> Result<(usize, Vec<String>)> {
    let mut shaper = Shaper::new()?;
    let mut votes: BTreeMap<u64, BTreeMap<u64, usize>> = BTreeMap::new();
    for &(old_start, new_start) in pairs {
        let old_body = listed_body(old, old_start, maximum);
        let new_body = listed_body(new, new_start, maximum);
        let old_shapes = shaper.shape_ids(&old_body);
        let new_shapes = shaper.shape_ids(&new_body);
        for pair in align(&old_shapes, &new_shapes) {
            let (Some(from), Some(to)) = (
                pair.0.and_then(|index| old_body.get(index)),
                pair.1.and_then(|index| new_body.get(index)),
            ) else {
                continue;
            };
            let (Some(from_target), Some(to_target)) = (from.target, to.target) else {
                continue;
            };
            *votes
                .entry(from_target)
                .or_default()
                .entry(to_target)
                .or_default() += 1;
        }
    }
    let mut lines = Vec::new();
    for (from, candidates) in &votes {
        let mut ranked: Vec<(&u64, &usize)> = candidates.iter().collect();
        ranked.sort_by(|left, right| right.1.cmp(left.1).then(left.0.cmp(right.0)));
        for (to, count) in ranked {
            lines.push(format!("{from:x}\t{to:x}\t{count}\t{}", candidates.len()));
        }
    }
    Ok((votes.len(), lines))
}
