//! Commands that carry offsets.h entries from an old build with no PDB to a new one:
//! `MinHash` matching, anchor propagation, site mapping and caller voting.

pub(crate) mod map_sites;
pub(crate) mod match_functions;
pub(crate) mod propagate_anchors;
pub(crate) mod resolve_by_callers;

use crate::binary::image::PeImage;
use crate::matching::anchors::Anchors;

/// The two builds and the known pairs between them.
pub(crate) struct Builds<'builds> {
    pub(crate) old: &'builds PeImage,
    pub(crate) new: &'builds PeImage,
    pub(crate) anchors: &'builds Anchors,
}

use crate::binary::edge_dll::installed_dll;
use crate::error::Result;
use std::path::PathBuf;

/// The build a port starts from, by default.
const OLD_BUILD: &str = "158.0.4370.61";
/// The build a port goes to, by default.
const NEW_BUILD: &str = "159.0.4402.55";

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
}
