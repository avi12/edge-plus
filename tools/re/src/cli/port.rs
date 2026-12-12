//! The arguments of the commands that carry entries from an old build to a new one.

use std::path::{Path, PathBuf};

use crate::commands::port::{
    map_sites, match_functions, propagate_anchors, resolve_by_callers, BuildPair, Builds,
};
use crate::error::Result;
use crate::matching::anchors::{read_pairs, read_queries, Anchors};
use crate::text::write_lines;

const LINES_PREVIEWED: usize = 3;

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
    #[arg(long, default_value_t = 5)]
    top: usize,
    /// Known oldRva<TAB>newRva pairs bounding where a match may be.
    #[arg(long)]
    anchors: Option<PathBuf>,
}

impl MatchFunctions {
    pub(crate) fn run(self) -> Result<()> {
        let (old, new) = self.builds.open()?;
        let anchors = Anchors::read(self.anchors.as_deref())?;
        let builds = Builds {
            old: &old,
            new: &new,
            anchors: &anchors,
        };
        let queries = read_queries(&self.queries)?;
        let (indexed, lines) = match_functions::lines(&builds, &queries, self.top);
        println!("indexed {indexed} functions of the new build");
        write_preview(&self.out, &lines)
    }
}

/// Writes the lines and shows the first few.
fn write_preview(out: &Path, lines: &[String]) -> Result<()> {
    write_lines(out, lines)?;
    for line in lines.iter().take(LINES_PREVIEWED) {
        println!("{line}");
    }
    Ok(())
}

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
    pub(crate) fn run(self) -> Result<()> {
        let (old, new) = self.builds.open()?;
        let pairs = read_pairs(&self.pairs)?;
        let (targets, lines) = propagate_anchors::lines(&old, &new, &pairs, self.max)?;
        write_lines(&self.out, &lines)?;
        println!("{targets} old targets");
        Ok(())
    }
}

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
    #[arg(long, default_value_t = 3)]
    top: usize,
}

impl MapSites {
    pub(crate) fn run(self) -> Result<()> {
        let (old, new) = self.builds.open()?;
        let anchors = Anchors::read(self.anchors.as_deref())?;
        let builds = Builds {
            old: &old,
            new: &new,
            anchors: &anchors,
        };
        let rows = map_sites::rows(&builds, &read_queries(&self.queries)?, self.top)?;
        let lines: Vec<String> = rows.iter().map(map_sites::MappedRow::line).collect();
        write_lines(&self.out, &lines)?;
        println!("{} rows", lines.len());
        Ok(())
    }
}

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
    #[arg(long, default_value_t = 12)]
    max_callers: usize,
}

impl ResolveByCallers {
    pub(crate) fn run(self) -> Result<()> {
        let (old, new) = self.builds.open()?;
        let anchors = Anchors::read(Some(&self.anchors))?;
        let builds = Builds {
            old: &old,
            new: &new,
            anchors: &anchors,
        };
        let queries = read_queries(&self.queries)?;
        let (placed, lines) = resolve_by_callers::lines(&builds, &queries, self.max_callers)?;
        write_lines(&self.out, &lines)?;
        println!("{placed} functions placed");
        Ok(())
    }
}
