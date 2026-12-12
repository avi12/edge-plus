//! A `MinHash` of a function's instruction shapes (what a rebuild leaves alone), so a
//! function that moved or had a struct offset change still lands near the top among
//! another build's functions. For porting offsets.h to a build that has no PDB; a
//! human (or `compare-function`) verifies the candidates.

use iced_x86::{Decoder, DecoderOptions, FlowControl, Instruction, OpKind};
use rayon::prelude::*;

use crate::binary::image::PeImage;

/// `MinHash` slots per fingerprint.
pub(crate) const HASHES: usize = 64;
const SHINGLE_LENGTH: usize = 3;
const SMALL_IMMEDIATE: u64 = 0x100;
const SHAPE_BASE: u32 = 2_654_435_761;
const MULTIPLIER_SEED: u32 = 0x9E37_79B1;
const ADDEND_SEED: u32 = 0x85EB_CA6B;
const LCG_MULTIPLIER: u32 = 1_664_525;
const LCG_INCREMENT: u32 = 1_013_904_223;
const MIX_MULTIPLIER: u32 = 0x2C1B_3C6D;
const MIX_SHIFT_HIGH: u32 = 15;
const MIX_SHIFT_LOW: u32 = 12;
const TOKEN_FACTOR: u32 = 31;
const TOKEN_IMMEDIATE_BIAS: u32 = 7;
/// How far a leaf with no unwind entry is read.
const LEAF_LIMIT: usize = 4000;
const BITNESS: u32 = 64;

const fn make_hashes(seed: u32) -> [u32; HASHES] {
    let mut values = [0; HASHES];
    let mut state = seed;
    let mut index = 0;
    while index < HASHES {
        state = state
            .wrapping_mul(LCG_MULTIPLIER)
            .wrapping_add(LCG_INCREMENT);
        #[expect(
            clippy::indexing_slicing,
            reason = "a const fn cannot use get_mut; the loop keeps index below HASHES"
        )]
        {
            values[index] = state | 1;
        }
        index += 1;
    }
    values
}

const MULTIPLIERS: [u32; HASHES] = make_hashes(MULTIPLIER_SEED);
const ADDENDS: [u32; HASHES] = make_hashes(ADDEND_SEED);

/// One function's `MinHash` and how much code it covered.
pub(crate) struct Fingerprint {
    minimum: [u32; HASHES],
    pub(crate) size: u32,
    pub(crate) instructions: usize,
}

impl Fingerprint {
    /// Decodes `[start, end)` of the image; for a leaf with no unwind entry, pass
    /// `end = 0` and it stops at the first return no forward jump still reaches.
    pub(crate) fn new(image: &PeImage, start: u32, end: u32) -> Self {
        let is_leaf = end <= start;
        let limit = if is_leaf {
            LEAF_LIMIT
        } else {
            usize::try_from(end - start).unwrap_or(LEAF_LIMIT)
        };
        let code = image.read(start, limit);
        let base = u64::from(start);
        let limit_address = base + u64::try_from(limit).unwrap_or(0);
        let mut decoder = Decoder::with_ip(BITNESS, code, base, DecoderOptions::NONE);
        let mut instruction = Instruction::default();
        let mut tokens = Vec::with_capacity(limit / 4);
        let mut farthest_jump = 0_u64;
        let mut consumed = 0_usize;
        while decoder.can_decode() {
            decoder.decode_out(&mut instruction);
            if instruction.is_invalid() {
                break;
            }
            consumed += instruction.len();
            tokens.push(token(&instruction));
            let flow = instruction.flow_control();
            let is_branch =
                flow == FlowControl::ConditionalBranch || flow == FlowControl::UnconditionalBranch;
            let target = instruction.near_branch_target();
            let is_farther_jump = is_branch
                && instruction.op0_kind() == OpKind::NearBranch64
                && target > farthest_jump
                && target < limit_address;
            if is_farther_jump {
                farthest_jump = target;
            }
            let is_end = flow == FlowControl::Return && end == 0 && decoder.ip() > farthest_jump;
            if is_end {
                break;
            }
        }
        Self {
            minimum: min_hash(&tokens),
            size: u32::try_from(consumed).unwrap_or(u32::MAX),
            instructions: tokens.len(),
        }
    }

    /// The share of `MinHash` slots two fingerprints agree on.
    pub(crate) fn similarity(&self, other: &Self) -> f64 {
        let same = self
            .minimum
            .iter()
            .zip(&other.minimum)
            .filter(|(left, right)| left == right)
            .count();
        f64::from(u32::try_from(same).unwrap_or(0)) / f64::from(u32::try_from(HASHES).unwrap_or(1))
    }
}

fn min_hash(tokens: &[u32]) -> [u32; HASHES] {
    let mut minimum = [u32::MAX; HASHES];
    for window in tokens.windows(SHINGLE_LENGTH) {
        let shingle = window.iter().fold(0_u32, |shingle, &token| {
            shingle
                .wrapping_mul(SHAPE_BASE)
                .wrapping_add(token)
                .wrapping_add(1)
        });
        for ((slot, multiplier), addend) in minimum.iter_mut().zip(MULTIPLIERS).zip(ADDENDS) {
            let mut hashed = shingle.wrapping_mul(multiplier).wrapping_add(addend);
            hashed ^= hashed >> MIX_SHIFT_HIGH;
            hashed = hashed.wrapping_mul(MIX_MULTIPLIER);
            hashed ^= hashed >> MIX_SHIFT_LOW;
            *slot = (*slot).min(hashed);
        }
    }
    minimum
}

/// The instruction's code, plus its small immediates when it does not branch.
fn token(instruction: &Instruction) -> u32 {
    #[expect(
        clippy::as_conversions,
        reason = "Iced's Code is a u16-repr enum; its number is the token"
    )]
    let mut token = u32::from(instruction.code() as u16);
    let is_branch = instruction.flow_control() != FlowControl::Next;
    if is_branch {
        return token;
    }
    for operand in 0..instruction.op_count() {
        let is_immediate = matches!(
            instruction.op_kind(operand),
            OpKind::Immediate8
                | OpKind::Immediate8_2nd
                | OpKind::Immediate16
                | OpKind::Immediate32
                | OpKind::Immediate64
                | OpKind::Immediate8to16
                | OpKind::Immediate8to32
                | OpKind::Immediate8to64
                | OpKind::Immediate32to64
        );
        if !is_immediate {
            continue;
        }
        let value = instruction.immediate(operand);
        if value < SMALL_IMMEDIATE {
            let small = u32::try_from(value).unwrap_or(0);
            token = token
                .wrapping_mul(TOKEN_FACTOR)
                .wrapping_add(small)
                .wrapping_add(TOKEN_IMMEDIATE_BIAS);
        }
    }
    token
}

/// The fingerprints of every function of an image's exception table, in table order.
pub(crate) struct FunctionIndex {
    pub(crate) functions: Vec<(u32, Fingerprint)>,
}

/// A function of the index and how like the query it is.
pub(crate) struct Candidate {
    pub(crate) rva: u32,
    pub(crate) score: f64,
}

impl FunctionIndex {
    /// Every listed function of at least `minimum_size` bytes in code, fingerprinted in
    /// parallel.
    pub(crate) fn build(image: &PeImage, minimum_size: u32) -> Self {
        let functions = image
            .function_starts
            .par_iter()
            .zip(image.function_ends.par_iter())
            .filter(|(&start, &end)| {
                end.wrapping_sub(start) >= minimum_size && image.is_code(start)
            })
            .map(|(&start, &end)| (start, Fingerprint::new(image, start, end)))
            .collect();
        Self { functions }
    }

    /// The `count` functions most like `query` among those of similar size whose start
    /// lies in `[low, high]`, best first; ties keep the order the C# matcher left them
    /// in (`dotnet_small_sort`).
    pub(crate) fn nearest(
        &self,
        query: &Fingerprint,
        count: usize,
        low: u32,
        high: u32,
    ) -> Vec<Candidate> {
        let query_size = u64::from(query.size);
        let scored: Vec<(usize, f64)> = self
            .functions
            .par_iter()
            .enumerate()
            .filter(|(_, (start, other))| {
                let other_size = u64::from(other.size);
                let is_similar_size =
                    other_size * 10 >= query_size * 5 && other_size * 5 <= query_size * 20;
                (low..=high).contains(start) && is_similar_size
            })
            .map(|(index, (_, other))| (index, query.similarity(other)))
            .collect();
        let mut best: Vec<(usize, f64)> = Vec::with_capacity(count + 1);
        let mut floor = 0.0;
        for (index, score) in scored {
            if best.len() >= count && score <= floor {
                continue;
            }
            best.push((index, score));
            dotnet_small_sort(&mut best);
            if best.len() > count {
                best.pop();
            }
            floor = best.last().map_or(0.0, |(_, score)| *score);
        }
        best.into_iter()
            .filter_map(|(index, score)| {
                let (rva, _) = self.functions.get(index)?;
                Some(Candidate { rva: *rva, score })
            })
            .collect()
    }
}

/// .NET's `List.Sort` on a short list, by score descending: two elements swap when out
/// of order, three go through its swap network (which is not stable), more through an
/// insertion sort. Equal scores keep the order the original tool gave them.
fn dotnet_small_sort(items: &mut [(usize, f64)]) {
    let is_after = |left: f64, right: f64| right > left;
    let swap_if_after = |items: &mut [(usize, f64)], first: usize, second: usize| {
        let (Some(&(_, left)), Some(&(_, right))) = (items.get(first), items.get(second)) else {
            return;
        };
        if is_after(left, right) {
            items.swap(first, second);
        }
    };
    match items.len() {
        0 | 1 => {}
        2 => swap_if_after(items, 0, 1),
        3 => {
            swap_if_after(items, 0, 1);
            swap_if_after(items, 0, 2);
            swap_if_after(items, 1, 2);
        }
        _ => {
            for next in 1..items.len() {
                let mut position = next;
                while position > 0 {
                    let (Some(&(_, previous)), Some(&(_, current))) =
                        (items.get(position - 1), items.get(position))
                    else {
                        break;
                    };
                    if !is_after(previous, current) {
                        break;
                    }
                    items.swap(position - 1, position);
                    position -= 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::dotnet_small_sort;

    #[test]
    fn three_element_network_reorders_ties_like_dotnet() {
        let mut items = vec![(0, 0.5), (1, 0.5), (2, 0.9)];
        dotnet_small_sort(&mut items);
        assert_eq!(
            items.iter().map(|(index, _)| *index).collect::<Vec<_>>(),
            vec![2, 1, 0]
        );
    }
}
