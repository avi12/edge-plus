//! `map-sites`: move addresses inside functions (patch sites, hot stubs) of an old
//! msedge.dll to a new build. For each old RVA the function holding it is matched by
//! instruction-shape `MinHash` (bounded by the anchors), the old function is aligned with
//! each of the best few, and the new instruction aligned with the one at the site is
//! read off. A site whose own instruction matched exactly in a candidate scoring near 1
//! is a safe port; anything else is a lead.

use std::path::PathBuf;

use crate::commands::port::{BuildPair, Builds};
use crate::disasm::shape::Shaper;
use crate::error::Result;
use crate::matching::anchors::{read_queries, Query};
use crate::matching::fingerprint::FunctionIndex;
use crate::matching::sides::{MappedSite, SiteMapper, MINIMUM_INDEXED_SIZE};
use crate::text::{format_score, write_lines};

/// The old-build sites to map.
#[derive(clap::Args)]
pub(crate) struct MapSites {
    /// name<TAB>hexRva per line (old build).
    #[arg(long)]
    queries: PathBuf,
    /// The TSV to write.
    #[arg(long)]
    out: PathBuf,
    /// Known oldRva<TAB>newRva function pairs.
    #[arg(long)]
    anchors: Option<PathBuf>,
    #[command(flatten)]
    builds: BuildPair,
    /// Candidate functions tried per site.
    #[arg(long, default_value_t = 3)]
    top: usize,
}

impl MapSites {
    /// Writes the TSV and prints its row count.
    pub(crate) fn run(self) -> Result<()> {
        let builds = self.builds.open_with(self.anchors.as_deref())?;
        let rows = rows(&builds, &read_queries(&self.queries)?, self.top)?;
        let lines: Vec<String> = rows.iter().map(MappedRow::line).collect();
        write_lines(&self.out, &lines)?;
        println!("{} rows", lines.len());
        Ok(())
    }
}

/// One query's mapped candidates, as written to the TSV.
pub(crate) struct MappedRow {
    pub(crate) name: String,
    pub(crate) site: u32,
    pub(crate) mapped: MappedSite,
}

impl MappedRow {
    /// name, old site, old function, new function, score, new site, exact.
    pub(crate) fn line(&self) -> String {
        let site = self
            .mapped
            .site
            .map_or_else(|| "-".to_owned(), |site| format!("{site:x}"));
        let is_exact = if self.mapped.site.is_some() {
            "True"
        } else {
            "False"
        };
        format!(
            "{}\t{:x}\t{:x}\t{:x}\t{}\t{site}\t{is_exact}",
            self.name,
            self.site,
            self.mapped.old_function,
            self.mapped.new_function,
            format_score(self.mapped.score)
        )
    }
}

/// Every query's top candidates.
pub(crate) fn rows(builds: &Builds, queries: &[Query], top: usize) -> Result<Vec<MappedRow>> {
    let index = FunctionIndex::build(&builds.new, MINIMUM_INDEXED_SIZE);
    let mapper = SiteMapper {
        old: &builds.old,
        new: &builds.new,
        index: &index,
        anchors: &builds.anchors,
    };
    let mut shaper = Shaper::new()?;
    let mut rows = Vec::new();
    for query in queries {
        for mapped in mapper.map(query.rva, top, &mut shaper) {
            rows.push(MappedRow {
                name: query.name.clone(),
                site: query.rva,
                mapped,
            });
        }
    }
    Ok(rows)
}
