//! Commands that carry offsets.h entries from an old build with no PDB to a new one:
//! `MinHash` matching, anchor propagation, site mapping and caller voting.

pub(crate) mod map_sites;
pub(crate) mod match_functions;
pub(crate) mod propagate_anchors;
pub(crate) mod resolve_by_callers;

use std::path::{Path, PathBuf};

use crate::binary::edge_dll::installed_dll;
use crate::binary::image::PeImage;
use crate::error::Result;
use crate::matching::anchors::Anchors;
use crate::text::write_lines;

/// The build a port starts from, by default.
const OLD_BUILD: &str = "158.0.4370.61";
/// The build a port goes to, by default.
const NEW_BUILD: &str = "159.0.4402.55";
/// The lines of a written TSV shown on the console.
const LINES_PREVIEWED: usize = 3;

/// The two builds and the known pairs between them.
pub(crate) struct Builds {
    pub(crate) old: PeImage,
    pub(crate) new: PeImage,
    pub(crate) anchors: Anchors,
}

/// The old and new builds of a cross-build command.
#[derive(clap::Args)]
pub(crate) struct BuildPair {
    /// The old build's msedge.dll.
    #[arg(long)]
    old_dll: Option<PathBuf>,
    /// The new build's msedge.dll.
    #[arg(long)]
    new_dll: Option<PathBuf>,
}

impl BuildPair {
    /// Both images, read in parallel.
    pub(crate) fn open(&self) -> Result<(PeImage, PeImage)> {
        let old = self
            .old_dll
            .clone()
            .unwrap_or_else(|| installed_dll(OLD_BUILD));
        let new = self
            .new_dll
            .clone()
            .unwrap_or_else(|| installed_dll(NEW_BUILD));
        let (old, new) = rayon::join(|| PeImage::open(&old), || PeImage::open(&new));
        Ok((old?, new?))
    }

    /// Both images and the anchors read from `anchors`, if given.
    pub(crate) fn open_with(&self, anchors: Option<&Path>) -> Result<Builds> {
        let (old, new) = self.open()?;
        Ok(Builds {
            old,
            new,
            anchors: Anchors::read(anchors)?,
        })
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
