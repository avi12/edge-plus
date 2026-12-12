//! How an entry's probes are chosen: signatures grown until unique, and the code that
//! stands for an entry which has none (a caller, or a function referring to a datum).

use std::collections::{HashMap, HashSet};

use crate::binary::image::PeImage;
use crate::signatures::code::decoder::{
    instruction_at_or_after, masked_bytes, opening_length, INSTRUCTION_SLACK,
};
use crate::signatures::code::masked::SignatureLevel;
use crate::signatures::code::references::RipReference;
use crate::signatures::code::scanner::{Located, PlacedProbe, Scanner};

/// How far a function's opening signature may grow.
pub(crate) const DEFAULT_MAXIMUM_LENGTH: usize = 256;
/// How far a patch site's signature may grow.
pub(crate) const SITE_MAXIMUM_LENGTH: usize = 64;
/// The most places one signature may match and still pick its function by ordinal.
pub(crate) const MAXIMUM_TIES: usize = 8;
pub(crate) const PROBES_PER_ENTRY: usize = 4;
const SECOND_WINDOW_LENGTH: usize = 64;
const SECOND_WINDOW_MINIMUM_TAIL: u32 = 16;
const SECOND_WINDOW_FAR_LIMIT: usize = 1024;
/// Bytes decoded past the far window, so the instruction there is whole.
const SECOND_WINDOW_SLACK: usize = 64;
const TARGET_PATTERN_LENGTH: usize = 12;

/// One image and its .text scanner: what every probe search reads.
pub(crate) struct Signer<'image> {
    pub(crate) image: &'image PeImage,
    pub(crate) scanner: Scanner<'image>,
}

impl<'image> Signer<'image> {
    pub(crate) fn new(image: &'image PeImage) -> Self {
        Self {
            image,
            scanner: Scanner::new(image),
        }
    }

    /// The shortest signature that finds the code at `rva`, never running past the end
    /// of its function (the bytes after it are the next function's); `None` when no
    /// signature picks it out.
    pub(crate) fn find_signature(
        &self,
        rva: u32,
        level: SignatureLevel,
        maximum_length: usize,
    ) -> Option<Located> {
        let end = self.image.function_end(rva);
        let extent = end.map_or(maximum_length, |end| {
            usize::try_from(end - rva).unwrap_or(0)
        });
        let length = maximum_length.min(extent);
        let code = self.image.read(rva, length + INSTRUCTION_SLACK);
        let full = masked_bytes(code, level, length)?;
        let found = self.scanner.shortest_unique(&full, rva)?;
        let total = found.ties.len() + 1;
        if total > MAXIMUM_TIES {
            return None;
        }
        let ordinal = found.ties.iter().filter(|&&tie| tie < rva).count();
        Some(Located {
            signature: found.signature,
            ordinal,
            total,
            function_size: u32::try_from(extent).unwrap_or(u32::MAX),
        })
    }

    /// An independent signature of the same function, taken from its second half, for
    /// a second opinion on a hit of the first; `None` when the function is too short to
    /// have one.
    pub(crate) fn find_second_window(
        &self,
        rva: u32,
        level: SignatureLevel,
        first_length: usize,
    ) -> Option<PlacedProbe> {
        let end = self.image.function_end(rva)?;
        let size = end - rva;
        let size_bytes = usize::try_from(size).ok()?;
        let wanted = first_length.max((size_bytes / 2).min(SECOND_WINDOW_FAR_LIMIT));
        let code = self
            .image
            .read(rva, size_bytes.min(wanted + SECOND_WINDOW_SLACK));
        let position = instruction_at_or_after(code, wanted)?;
        let position_offset = u32::try_from(position).ok()?;
        if size.saturating_sub(position_offset) < SECOND_WINDOW_MINIMUM_TAIL {
            return None;
        }
        let located = self.find_signature(rva + position_offset, level, SECOND_WINDOW_LENGTH)?;
        if !located.is_unique() {
            return None;
        }
        Some(PlacedProbe {
            offset: position,
            located,
        })
    }

    /// Up to four probes of the code at `rva`: strict then tolerant, the opening then a
    /// window further in.
    pub(crate) fn probes(&self, rva: u32, maximum_length: usize) -> Vec<PlacedProbe> {
        let mut probes: Vec<PlacedProbe> = Vec::with_capacity(PROBES_PER_ENTRY);
        let mut seen = HashSet::new();
        for level in SignatureLevel::ALL {
            let Some(first) = self.find_signature(rva, level, maximum_length) else {
                continue;
            };
            let second = self.find_second_window(rva, level, first.signature.len());
            let candidates = std::iter::once(PlacedProbe {
                offset: 0,
                located: first,
            })
            .chain(second);
            for candidate in candidates {
                let located = &candidate.located;
                let key = (
                    candidate.offset,
                    located.signature.text(),
                    located.ordinal,
                    located.total,
                );
                if seen.insert(key) {
                    probes.push(candidate);
                }
            }
        }
        probes.truncate(PROBES_PER_ENTRY);
        probes
    }

    /// A function that refers to the data at `rva` and has a signature.
    pub(crate) fn find_data_host(
        &self,
        references: &HashMap<u32, Vec<RipReference>>,
        rva: u32,
    ) -> Option<Host> {
        let mut sorted = references.get(&rva)?.clone();
        sorted.sort_unstable();
        for reference in sorted {
            let Some(start) = self.image.function_start(reference.displacement_rva) else {
                continue;
            };
            let probes = self.probes(start, DEFAULT_MAXIMUM_LENGTH);
            if probes.is_empty() {
                continue;
            }
            let end = self
                .image
                .function_end(reference.displacement_rva)
                .unwrap_or(start);
            return Some(Host {
                start,
                operand_offset: reference.displacement_rva - start,
                operand_extra: reference.extra,
                probes,
                size: end - start,
            });
        }
        None
    }

    /// A function that calls `target` and has a signature: the caller found by
    /// signature, the call in it and the call's target stand in for a signature of the
    /// target itself.
    pub(crate) fn find_callee_host(
        &self,
        callers: &HashMap<u32, Vec<u32>>,
        target: u32,
    ) -> Option<Host> {
        let mut sorted = callers.get(&target)?.clone();
        sorted.sort_unstable();
        for displacement_rva in sorted {
            let Some(start) = self.image.function_start(displacement_rva) else {
                continue;
            };
            if start == target {
                continue;
            }
            let probes = self.probes(start, DEFAULT_MAXIMUM_LENGTH);
            if probes.is_empty() {
                continue;
            }
            let end = self.image.function_end(start).unwrap_or(start);
            return Some(Host {
                start,
                operand_offset: displacement_rva - start,
                operand_extra: 0,
                probes,
                size: end - start,
            });
        }
        None
    }
}

/// How the code at `rva` opens, masked: what a call into it must still land on.
pub(crate) fn target_pattern(image: &PeImage, rva: u32) -> String {
    let code = image.read(rva, TARGET_PATTERN_LENGTH + INSTRUCTION_SLACK);
    let length = opening_length(code, TARGET_PATTERN_LENGTH);
    if length == 0 {
        return String::new();
    }
    masked_bytes(code, SignatureLevel::RelocationAware, length).map_or_default(|found| found.text())
}

/// The function an entry with no signature of its own is found through.
pub(crate) struct Host {
    pub(crate) start: u32,
    pub(crate) operand_offset: u32,
    pub(crate) operand_extra: u8,
    pub(crate) probes: Vec<PlacedProbe>,
    pub(crate) size: u32,
}
