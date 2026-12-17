//! `find-bytes`: find a byte pattern (with `??` wildcards) in an msedge.dll's mapped
//! image. For a constant, a string's bytes or an instruction shape that identifies a
//! function in a build with no PDB. Each hit shows its RVA and the function around it
//! (per .pdata).

use std::fmt::Write as _;
use std::path::PathBuf;

use crate::binary::edge_dll::image_or_default;
use crate::binary::image::PeImage;
use crate::error::{Error, Result};

const WILDCARD: &str = "??";

/// The pattern to look for.
#[derive(clap::Args)]
pub(crate) struct FindBytes {
    /// Hex bytes separated by spaces, ?? for any byte.
    pattern: String,
    /// The msedge.dll to scan.
    #[arg(long)]
    dll: Option<PathBuf>,
    /// Stop after this many hits.
    #[arg(long, default_value_t = 50)]
    max: usize,
}

impl FindBytes {
    /// Prints every hit.
    pub(crate) fn run(self) -> Result<()> {
        let image = image_or_default(self.dll.as_deref())?;
        print!("{}", hits(&image, &self.pattern, self.max)?);
        Ok(())
    }
}

/// Each hit (position most `maximum`) and the listed function at or below it.
fn hits(image: &PeImage, pattern: &str, maximum: usize) -> Result<String> {
    let tokens: Vec<Option<u8>> = pattern
        .split_whitespace()
        .map(|token| {
            if token == WILDCARD {
                return Ok(None);
            }
            u8::from_str_radix(token, 16)
                .map(Some)
                .map_err(|error| Error::new(format!("{token}: {error}")))
        })
        .collect::<Result<_>>()?;
    let mapped = image.mapped(0, usize::try_from(image.size_of_image())?);
    let mut text = String::new();
    for hit in search(&mapped, &tokens, maximum) {
        let owner = u32::try_from(hit)
            .ok()
            .and_then(|hit| image.nearest_start_below(hit))
            .map_or_else(|| "-".to_owned(), |owner| format!("{owner:x}"));
        let _ = writeln!(text, "  hit {hit:x}  function {owner}");
    }
    Ok(text)
}

/// The offsets where every non-wildcard byte matches, the first `maximum` of them,
/// found through the first literal byte.
fn search(image: &[u8], pattern: &[Option<u8>], maximum: usize) -> Vec<usize> {
    let mut hits = Vec::new();
    let Some((first, anchor)) = pattern
        .iter()
        .enumerate()
        .find_map(|(index, byte)| byte.map(|byte| (index, byte)))
    else {
        return hits;
    };
    // The last place the anchor byte may sit with the whole pattern still inside.
    let last_anchor = image.len().saturating_sub(pattern.len() - first);
    let mut next = first;
    while next <= last_anchor && hits.len() < maximum {
        let Some(found) = image
            .get(next..=last_anchor)
            .and_then(|rest| memchr::memchr(anchor, rest))
        else {
            break;
        };
        let anchor_position = next + found;
        next = anchor_position + 1;
        let start = anchor_position - first;
        let is_match = pattern
            .iter()
            .enumerate()
            .all(|(index, byte)| byte.is_none_or(|byte| image.get(start + index) == Some(&byte)));
        if is_match {
            hits.push(start);
        }
    }
    hits
}
