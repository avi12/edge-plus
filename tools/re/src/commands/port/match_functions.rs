//! `match-functions`: for functions of an old msedge.dll build, list the most similar
//! functions of a new one, by a `MinHash` of instruction shapes. A score near 1 is a
//! near copy; the top hit of a function that only had struct offsets moved scores high,
//! one that was reworked or inlined scores low. Candidates still need
//! `compare-function` and a look at the callers.

use std::fmt::Write as _;

use rayon::prelude::*;

use std::path::PathBuf;

use crate::commands::port::{write_preview, BuildPair, Builds};
use crate::error::Result;
use crate::matching::anchors::{read_queries, Query};
use crate::matching::fingerprint::{Fingerprint, FunctionIndex};
use crate::matching::sides::MINIMUM_INDEXED_SIZE;
use crate::text::format_score;

/// The old-build functions to match.
#[derive(clap::Args)]
pub(crate) struct MatchFunctions {
    /// name<TAB>hexRva per line (old build).
    #[arg(long)]
    queries: PathBuf,
    /// The TSV to write.
    #[arg(long)]
    out: PathBuf,
    #[command(flatten)]
    builds: BuildPair,
    /// Candidates listed per query.
    #[arg(long, default_value_t = 5)]
    top: usize,
    /// Known oldRva<TAB>newRva pairs bounding where a match may be.
    #[arg(long)]
    anchors: Option<PathBuf>,
}

impl MatchFunctions {
    /// Writes the TSV and shows its first lines.
    pub(crate) fn run(self) -> Result<()> {
        let builds = self.builds.open_with(self.anchors.as_deref())?;
        let queries = read_queries(&self.queries)?;
        let (indexed, lines) = lines(&builds, &queries, self.top);
        println!("indexed {indexed} functions of the new build");
        write_preview(&self.out, &lines)
    }
}

/// One TSV line per query: name, old rva, its size, then the top candidates.
fn lines(builds: &Builds, queries: &[Query], top: usize) -> (usize, Vec<String>) {
    let index = FunctionIndex::build(&builds.new, MINIMUM_INDEXED_SIZE);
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
            let fingerprint = Fingerprint::new(&builds.old, start, end);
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
