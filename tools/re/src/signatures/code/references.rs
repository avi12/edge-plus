//! Raw-byte scans of .text for references into a set of addresses, the way a rebuild
//! keeps them: a `ModRM` byte of RIP-relative form followed by its 32-bit displacement,
//! and the rel32 of a call or jmp. No decoding: a hit is a candidate the caller still
//! has to find a function around. The scans run in parallel chunks and keep the order
//! a single pass would give.

use std::collections::{HashMap, HashSet};

use rayon::prelude::*;

use crate::binary::bytes::i32_at;
use crate::binary::image::PeImage;

const MOD_RM_FORM_MASK: u8 = 0xC7;
const RIP_RELATIVE_FORM: u8 = 0x05;
/// The fewest bytes before a `ModRM` byte, and the bytes kept free after it.
const MOD_RM_LEAD: usize = 3;
const RIP_TAIL: usize = 8;
const DISPLACEMENT_SIZE: i64 = 4;
const CALL_OPCODE: u8 = 0xE8;
const JUMP_OPCODE: u8 = 0xE9;
const CALL_LENGTH: usize = 5;
/// Bytes of immediate that may follow a RIP-relative displacement.
const RIP_FORM_EXTRAS: [u8; 3] = [0, 1, 4];
const CHUNK_SIZE: usize = 1 << 20;

/// A RIP-relative displacement in .text and the immediate bytes that end its
/// instruction after it. Ordered by displacement, then extra.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct RipReference {
    pub(crate) displacement_rva: u32,
    pub(crate) extra: u8,
}

/// The targets as a set plus their range, so most positions are refused cheaply.
struct Targets<'targets> {
    set: &'targets HashSet<u32>,
    lowest: i64,
    highest: i64,
}

impl<'targets> Targets<'targets> {
    fn new(set: &'targets HashSet<u32>) -> Self {
        let lowest = set.iter().min().map_or(i64::MAX, |&value| i64::from(value));
        let highest = set.iter().max().map_or(i64::MIN, |&value| i64::from(value));
        Self {
            set,
            lowest,
            highest,
        }
    }

    fn wanted(&self, destination: i64) -> Option<u32> {
        let is_in_range = self.lowest <= destination && destination <= self.highest;
        if !is_in_range {
            return None;
        }
        let target = u32::try_from(destination).ok()?;
        self.set.contains(&target).then_some(target)
    }
}

/// .text as the file holds it: its bytes and the RVA of the first.
fn text_of(image: &PeImage) -> (&[u8], i64) {
    let text = image.text();
    let start = usize::try_from(text.raw_offset).unwrap_or(usize::MAX);
    let size = usize::try_from(text.raw_size).unwrap_or(0);
    let bytes = image
        .file
        .get(start..(start + size).min(image.file.len()))
        .unwrap_or(&[]);
    (bytes, i64::from(text.virtual_address))
}

/// Visits every index below `count` in parallel chunks, collecting `(target, value)`
/// hits in index order.
fn scan<T: Send>(count: usize, visit: impl Fn(usize, &mut Vec<(u32, T)>) + Sync) -> Vec<(u32, T)> {
    let chunks = count.div_ceil(CHUNK_SIZE);
    (0..chunks)
        .into_par_iter()
        .map(|chunk| {
            let mut hits = Vec::new();
            let end = ((chunk + 1) * CHUNK_SIZE).min(count);
            for index in chunk * CHUNK_SIZE..end {
                visit(index, &mut hits);
            }
            hits
        })
        .flatten_iter()
        .collect()
}

fn group<T>(hits: impl IntoIterator<Item = (u32, T)>) -> HashMap<u32, Vec<T>> {
    let mut found: HashMap<u32, Vec<T>> = HashMap::new();
    for (target, value) in hits {
        found.entry(target).or_default().push(value);
    }
    found
}

/// `{target: references}`: every place in .text where a RIP-relative displacement
/// addresses one of `targets`, by extra and then by address.
pub(crate) fn rip_references(
    image: &PeImage,
    targets: &HashSet<u32>,
) -> HashMap<u32, Vec<RipReference>> {
    let (text, base_rva) = text_of(image);
    let wanted = Targets::new(targets);
    let count = text.len().saturating_sub(MOD_RM_LEAD + RIP_TAIL);
    let hits = RIP_FORM_EXTRAS.iter().flat_map(|&extra| {
        scan(count, |index, hits| {
            let is_rip_relative_mod_rm = text
                .get(MOD_RM_LEAD + index)
                .is_some_and(|&mod_rm| mod_rm & MOD_RM_FORM_MASK == RIP_RELATIVE_FORM);
            if !is_rip_relative_mod_rm {
                return;
            }
            let position = index + MOD_RM_LEAD + 1;
            let Some(displacement) = i32_at(text, position) else {
                return;
            };
            let position_rva = base_rva + i64::try_from(position).unwrap_or(i64::MAX);
            let destination =
                position_rva + DISPLACEMENT_SIZE + i64::from(extra) + i64::from(displacement);
            if let Some(target) = wanted.wanted(destination) {
                let displacement_rva = u32::try_from(position_rva).unwrap_or(u32::MAX);
                hits.push((
                    target,
                    RipReference {
                        displacement_rva,
                        extra,
                    },
                ));
            }
        })
    });
    group(hits)
}

/// `{target: displacement RVAs}`: every `call rel32` / `jmp rel32` in .text that lands
/// on one of `targets`; the displacement is the 4 bytes after the opcode.
pub(crate) fn call_references(image: &PeImage, targets: &HashSet<u32>) -> HashMap<u32, Vec<u32>> {
    let (text, base_rva) = text_of(image);
    let wanted = Targets::new(targets);
    let count = text.len().saturating_sub(CALL_LENGTH);
    let hits = scan(count, |index, hits| {
        let is_call_or_jump = text
            .get(index)
            .is_some_and(|&opcode| opcode == CALL_OPCODE || opcode == JUMP_OPCODE);
        if !is_call_or_jump {
            return;
        }
        let position = index + 1;
        let Some(displacement) = i32_at(text, position) else {
            return;
        };
        let position_rva = base_rva + i64::try_from(position).unwrap_or(i64::MAX);
        let destination = position_rva + DISPLACEMENT_SIZE + i64::from(displacement);
        if let Some(target) = wanted.wanted(destination) {
            hits.push((target, u32::try_from(position_rva).unwrap_or(u32::MAX)));
        }
    });
    group(hits)
}
