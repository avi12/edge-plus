//! `match-functions`: for functions of an old msedge.dll build, list the most similar
//! functions of a new one, by a `MinHash` of instruction shapes. A score near 1 is a
//! near copy; the top hit of a function that only had struct offsets moved scores high,
//! one that was reworked or inlined scores low. Candidates still need
//! `compare-function` and a look at the callers.

use std::fmt::Write as _;

use rayon::prelude::*;

use crate::commands::port::Builds;
use crate::matching::anchors::Query;
use crate::matching::fingerprint::{Fingerprint, FunctionIndex};
use crate::matching::sides::MINIMUM_INDEXED_SIZE;
use crate::text::format_score;

/// One TSV line per query: name, old rva, its size, then the top candidates.
pub(crate) fn lines(builds: &Builds<'_>, queries: &[Query], top: usize) -> (usize, Vec<String>) {
    let index = FunctionIndex::build(builds.new, MINIMUM_INDEXED_SIZE);
    let lines = queries
        .par_iter()
        .map(|query| {
            let start = query.rva;
            let is_start = builds.old.function_start(start) == Some(start);
            let end = if is_start {
                builds.old.function_end(start).unwrap_or(0)
            } else {
                0
            };
            let fingerprint = Fingerprint::new(builds.old, start, end);
            let (low, high) = builds.anchors.bounds(start);
            let mut shown = String::new();
            for (position, candidate) in index
                .nearest(&fingerprint, top, low, high)
                .iter()
                .enumerate()
            {
                if position > 0 {
                    shown.push('\t');
                }
                let _ = write!(
                    shown,
                    "{:x}:{}",
                    candidate.rva,
                    format_score(candidate.score)
                );
            }
            format!(
                "{}\t{start:x}\t{}b/{}i\t{shown}",
                query.name, fingerprint.size, fingerprint.instructions
            )
        })
        .collect();
    (index.functions.len(), lines)
}
