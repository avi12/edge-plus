//! `resolve-by-callers`: find an old function in a new build from where its callers
//! moved. Each call site of the old function is carried to the new build like
//! `map-sites` does (the enclosing function matched, the bodies aligned) and the call
//! target read there; callers that agree vote for the same new RVA. Run
//! `compare-function` on the winner to confirm.

use std::collections::{BTreeMap, HashMap, HashSet};

use std::path::PathBuf;

use crate::commands::port::map_sites;
use crate::commands::port::{BuildPair, Builds};
use crate::disasm::instructions::instructions;
use crate::error::Result;
use crate::matching::anchors::{read_queries, Query};
use crate::signatures::code::references::call_references;
use crate::text::{format_score, write_lines};

const CONFIDENT_SCORE: f64 = 0.9;
const INSTRUCTION_BYTES: usize = 15;
const CALL_MNEMONICS: [&str; 2] = ["call", "jmp"];

/// The old-build functions to place.
#[derive(clap::Args)]
pub(crate) struct ResolveByCallers {
    /// name<TAB>hexRva per line (old build).
    #[arg(long)]
    queries: PathBuf,
    /// Known oldRva<TAB>newRva function pairs.
    #[arg(long)]
    anchors: PathBuf,
    /// The TSV to write.
    #[arg(long)]
    out: PathBuf,
    #[command(flatten)]
    builds: BuildPair,
    /// The most callers of one function carried over.
    #[arg(long, default_value_t = 12)]
    max_callers: usize,
}

impl ResolveByCallers {
    /// Writes the TSV and prints how many functions were placed.
    pub(crate) fn run(self) -> Result<()> {
        let builds = self.builds.open_with(Some(&self.anchors))?;
        let queries = read_queries(&self.queries)?;
        let (placed, lines) = lines(&builds, &queries, self.max_callers)?;
        write_lines(&self.out, &lines)?;
        println!("{placed} functions placed");
        Ok(())
    }
}

/// `name<TAB>old rva<TAB>new rva<TAB>votes` per candidate, and how many functions got a
/// vote.
fn lines(
    builds: &Builds,
    queries: &[Query],
    maximum_callers: usize,
) -> Result<(usize, Vec<String>)> {
    let targets: HashSet<u32> = queries.iter().map(|query| query.rva).collect();
    let callers = call_references(&builds.old, &targets);
    let site_queries: Vec<Query> = queries
        .iter()
        .flat_map(|query| {
            let sites = callers.get(&query.rva).map_or(&[][..], Vec::as_slice);
            sites.iter().take(maximum_callers).map(|displacement| {
                let site = displacement - 1;
                Query {
                    name: format!("{}@{site:x}", query.name),
                    rva_text: format!("{site:x}"),
                    rva: site,
                }
            })
        })
        .collect();
    let mapped = map_sites::rows(builds, &site_queries, 1)?;
    let mut votes: HashMap<String, BTreeMap<u64, usize>> = HashMap::new();
    for row in &mapped {
        // The score as the TSV wrote it, two decimals, is what passed the bar.
        let score: f64 = format_score(row.mapped.score).parse().unwrap_or(0.0);
        let Some(site) = row.mapped.site.filter(|_| score >= CONFIDENT_SCORE) else {
            continue;
        };
        let listing = instructions(&builds.new, site, INSTRUCTION_BYTES);
        let Some(first) = listing.first() else {
            continue;
        };
        let is_call = CALL_MNEMONICS.contains(&first.mnemonic.as_str());
        let Some(target) = first.target.filter(|_| is_call) else {
            continue;
        };
        let name = row.name.split('@').next().unwrap_or_default().to_owned();
        *votes.entry(name).or_default().entry(target).or_default() += 1;
    }
    let mut lines = Vec::new();
    for query in queries {
        let Some(candidates) = votes.get(&query.name) else {
            continue;
        };
        let mut ranked: Vec<(&u64, &usize)> = candidates.iter().collect();
        ranked.sort_by(|left, right| right.1.cmp(left.1).then(left.0.cmp(right.0)));
        for (target, count) in ranked {
            lines.push(format!(
                "{}\t{}\t{target:x}\t{count}",
                query.name, query.rva_text
            ));
        }
    }
    Ok((votes.len(), lines))
}
