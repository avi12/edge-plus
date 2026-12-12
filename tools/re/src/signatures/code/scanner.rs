//! The scan of .text for a signature, the shortest prefix of one that is unique, and
//! how a signature picks one function out of the places it matches.

use memchr::memmem::Finder;

use crate::binary::image::PeImage;
use crate::signatures::code::masked::MaskedSignature;

/// The fewest bytes a grown signature keeps, however early it turned unique.
pub(crate) const MINIMUM_LENGTH: usize = 16;

/// The shortest prefix of a signature that matches its own code and nothing else but
/// `ties` (other places matching all of it).
pub(crate) struct UniquePrefix {
    pub(crate) signature: MaskedSignature,
    pub(crate) ties: Vec<u32>,
}

/// Finds masked patterns in one image's .text.
pub(crate) struct Scanner<'image> {
    file: &'image [u8],
    base_rva: u32,
    begin: usize,
    end: usize,
}

impl<'image> Scanner<'image> {
    pub(crate) fn new(image: &'image PeImage) -> Self {
        let text = image.text();
        let begin = usize::try_from(text.raw_offset).unwrap_or(usize::MAX);
        let size = usize::try_from(text.raw_size).unwrap_or(0);
        Self {
            file: &image.file,
            base_rva: text.virtual_address,
            begin,
            end: (begin + size).min(image.file.len()),
        }
    }

    /// Calls `visit` with every file offset in .text where the literal run starts,
    /// minus `run_start`: the places the signature could open at, each at or after the
    /// start of .text. Overlapping occurrences count.
    fn for_each_candidate(
        &self,
        run: &[u8],
        run_start: usize,
        mut visit: impl FnMut(usize) -> bool,
    ) {
        let finder = Finder::new(run);
        let mut position = self.begin;
        while position + run.len() <= self.end {
            let Some(haystack) = self.file.get(position..self.end) else {
                return;
            };
            let Some(found) = finder.find(haystack) else {
                return;
            };
            let opening = (position + found).checked_sub(run_start);
            position += found + 1;
            let Some(start) = opening.filter(|&start| start >= self.begin) else {
                continue;
            };
            if !visit(start) {
                return;
            }
        }
    }

    fn rva_of(&self, offset: usize) -> u32 {
        let delta = u32::try_from(offset - self.begin).unwrap_or(u32::MAX);
        self.base_rva.wrapping_add(delta)
    }

    /// The first byte of the signature the file at `start` does not match; `None` when
    /// it matches all of it (or runs past .text, `Some(0)` then).
    fn difference_at(&self, signature: &MaskedSignature, start: usize) -> Option<usize> {
        let bytes = self.file.get(start..start + signature.len()).unwrap_or(&[]);
        signature.first_difference(bytes)
    }

    /// `None` when the signature has no literal run long enough to scan for.
    pub(crate) fn shortest_unique(
        &self,
        signature: &MaskedSignature,
        own_rva: u32,
    ) -> Option<UniquePrefix> {
        let (run, run_start) = signature.scan_run()?;
        let full_length = signature.len();
        let mut required = run_start + run.len();
        let mut ties = Vec::new();
        self.for_each_candidate(run, run_start, |start| {
            let hit = self.rva_of(start);
            let is_counted = hit != own_rva && start + full_length <= self.end;
            if !is_counted {
                return true;
            }
            match self.difference_at(signature, start) {
                None => ties.push(hit),
                Some(difference) => required = required.max(difference + 1),
            }
            true
        });
        Some(UniquePrefix {
            signature: signature.prefix(required.max(MINIMUM_LENGTH)),
            ties,
        })
    }

    /// The RVAs of every match of the signature in .text, the first `limit` of them
    /// (0 = all); none when it has no literal run long enough to scan for.
    pub(crate) fn find_all(&self, signature: &MaskedSignature, limit: usize) -> Vec<u32> {
        let mut hits = Vec::new();
        let Some((run, run_start)) = signature.scan_run() else {
            return hits;
        };
        self.for_each_candidate(run, run_start, |start| {
            let is_match = start + signature.len() <= self.end
                && self.difference_at(signature, start).is_none();
            if is_match {
                hits.push(self.rva_of(start));
            }
            let is_at_limit = limit > 0 && hits.len() >= limit;
            !is_at_limit
        });
        hits
    }
}

/// A signature and how it picks one function out of the places it matches: the
/// function is the `ordinal`-th (by address) of exactly `total` matches.
#[derive(Clone, Debug)]
pub(crate) struct Located {
    pub(crate) signature: MaskedSignature,
    pub(crate) ordinal: usize,
    pub(crate) total: usize,
    pub(crate) function_size: u32,
}

impl Located {
    pub(crate) fn is_unique(&self) -> bool {
        self.total == 1
    }

    /// The address this signature stands for among `hits`; `None` unless there are
    /// exactly `total` of them.
    pub(crate) fn pick(&self, hits: &[u32]) -> Option<u32> {
        if hits.len() != self.total {
            return None;
        }
        let mut sorted = hits.to_vec();
        sorted.sort_unstable();
        sorted.get(self.ordinal).copied()
    }
}

/// A probe of an entry: a located signature `offset` bytes into the entry's function.
#[derive(Clone, Debug)]
pub(crate) struct PlacedProbe {
    pub(crate) offset: usize,
    pub(crate) located: Located,
}
