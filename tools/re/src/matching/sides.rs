//! Two builds side by side: a function's listing on either side, and a patch site
//! carried from the old build into the new one through its enclosing function.

use crate::binary::image::PeImage;
use crate::disasm::instructions::{instructions, Decoded};
use crate::disasm::line_diff::align;
use crate::disasm::shape::Shaper;
use crate::matching::anchors::Anchors;
use crate::matching::fingerprint::{Fingerprint, FunctionIndex};

/// The smallest function the matchers index.
pub(crate) const MINIMUM_INDEXED_SIZE: u32 = 12;

/// The instructions of the function at `start`: the whole function when the exception
/// table lists one starting there, but at most `maximum` bytes.
pub(crate) fn listed_body(image: &PeImage, start: u32, maximum: usize) -> Vec<Decoded> {
    let length = image.listed_function_end(start).map_or(maximum, |end| {
        maximum.min(usize::try_from(end - start).unwrap_or(maximum))
    });
    instructions(image, start, length)
}

/// Where one candidate function of the new build puts an old site.
pub(crate) struct MappedSite {
    pub(crate) old_function: u32,
    pub(crate) new_function: u32,
    pub(crate) score: f64,
    /// The new site, when the site's own instruction aligned with one.
    pub(crate) site: Option<u32>,
}

/// Carries old-build sites to the new build.
pub(crate) struct SiteMapper<'images> {
    pub(crate) old: &'images PeImage,
    pub(crate) new: &'images PeImage,
    pub(crate) index: &'images FunctionIndex,
    pub(crate) anchors: &'images Anchors,
}

impl SiteMapper<'_> {
    /// For each of the `top` look-alikes of the function holding `site`: the new
    /// instruction aligned with the one at the site. Empty when no function holds it.
    pub(crate) fn map(&self, site: u32, top: usize, shaper: &mut Shaper) -> Vec<MappedSite> {
        let (Some(start), Some(end)) = (self.old.function_start(site), self.old.function_end(site))
        else {
            return Vec::new();
        };
        let fingerprint = Fingerprint::new(self.old, start, end);
        let (low, high) = self.anchors.bounds(start);
        let old_body = instructions(self.old, start, usize::try_from(end - start).unwrap_or(0));
        let old_shapes = shaper.shape_ids(&old_body);
        let site_index = old_body
            .iter()
            .rposition(|instruction| instruction.rva <= site);
        let mut mapped = Vec::new();
        for candidate in self.index.nearest(&fingerprint, top, low, high) {
            let candidate_end = self
                .new
                .function_end(candidate.rva)
                .unwrap_or(candidate.rva);
            let length = usize::try_from(candidate_end - candidate.rva).unwrap_or(0);
            let new_body = instructions(self.new, candidate.rva, length);
            let new_shapes = shaper.shape_ids(&new_body);
            let aligned_site = site_index.and_then(|site_index| {
                let old_instruction = old_body.get(site_index)?;
                let (_, new_index) = align(&old_shapes, &new_shapes).into_iter().find(
                    |(old_index, new_index)| *old_index == Some(site_index) && new_index.is_some(),
                )?;
                let new_instruction = new_body.get(new_index?)?;
                Some(new_instruction.rva + (site - old_instruction.rva))
            });
            mapped.push(MappedSite {
                old_function: start,
                new_function: candidate.rva,
                score: candidate.score,
                site: aligned_site,
            });
        }
        mapped
    }
}
