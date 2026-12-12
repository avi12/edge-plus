//! What the Iced decoder says about a piece of code: its masked opening, where the
//! bytes a rebuild moves sit in a whole body, and the body's fingerprint.

use iced_x86::{
    ConstantOffsets, Decoder, DecoderOptions, FlowControl, Instruction, Mnemonic, OpKind,
};

use crate::signatures::code::masked::{MaskedSignature, SignatureLevel, MINIMUM_LITERAL_RUN};

/// Bytes decoded past a limit, so the instruction that crosses it is whole.
pub(crate) const INSTRUCTION_SLACK: usize = 16;
const DISPLACEMENT_SIZE: usize = 4;
const BITNESS: u32 = 64;
const FNV_OFFSET_BASIS: u64 = 14_695_981_039_346_656_037;
const FNV_PRIME: u64 = 1_099_511_628_211;

/// One decoded instruction and where its displacement and immediate sit in it.
struct DecodedConstant {
    instruction: Instruction,
    offsets: ConstantOffsets,
}

/// Every instruction of the first `length` bytes of `code` (decoded at address 0) up
/// to the first that does not decode or is cut off.
fn decode(code: &[u8], length: usize) -> impl Iterator<Item = DecodedConstant> + '_ {
    let usable = code.get(..length.min(code.len())).unwrap_or(&[]);
    let mut decoder = Decoder::new(BITNESS, usable, DecoderOptions::NONE);
    std::iter::from_fn(move || {
        if !decoder.can_decode() {
            return None;
        }
        let instruction = decoder.decode();
        if instruction.is_invalid() {
            return None;
        }
        let offsets = decoder.get_constant_offsets(&instruction);
        Some(DecodedConstant {
            instruction,
            offsets,
        })
    })
}

fn has_near_branch_operand(instruction: &Instruction) -> bool {
    (0..instruction.op_count()).any(|operand| {
        matches!(
            instruction.op_kind(operand),
            OpKind::NearBranch16 | OpKind::NearBranch32 | OpKind::NearBranch64
        )
    })
}

/// The (offset, length) byte ranges of one instruction that a rebuild may move.
fn wildcards(decoded: &DecodedConstant, level: SignatureLevel) -> Vec<(usize, usize)> {
    let mut ranges = Vec::with_capacity(2);
    let instruction = &decoded.instruction;
    let offsets = &decoded.offsets;
    if instruction.is_ip_rel_memory_operand() {
        ranges.push((offsets.displacement_offset(), DISPLACEMENT_SIZE));
    } else {
        // Iced reports a branch's displacement as its immediate, as capstone does.
        let is_relative_branch32 =
            has_near_branch_operand(instruction) && offsets.immediate_size() == DISPLACEMENT_SIZE;
        if is_relative_branch32 {
            ranges.push((offsets.immediate_offset(), DISPLACEMENT_SIZE));
        }
    }
    let is_tolerant_of_every_constant = level >= SignatureLevel::Tolerant && ranges.is_empty();
    if is_tolerant_of_every_constant {
        if offsets.has_displacement() {
            ranges.push((offsets.displacement_offset(), offsets.displacement_size()));
        }
        if offsets.immediate_size() >= DISPLACEMENT_SIZE {
            ranges.push((offsets.immediate_offset(), offsets.immediate_size()));
        }
    }
    ranges
}

fn start_of(instruction: &Instruction) -> usize {
    usize::try_from(instruction.ip()).unwrap_or(usize::MAX)
}

/// How many bytes of `code` to keep as its opening: up to `limit`, but ending at the
/// first return or jump, since what follows belongs to the next function.
pub(crate) fn opening_length(code: &[u8], limit: usize) -> usize {
    let mut length = 0;
    for decoded in decode(code, limit + INSTRUCTION_SLACK) {
        if length >= limit {
            break;
        }
        let instruction = &decoded.instruction;
        length += instruction.len();
        let is_end_of_flow = instruction.flow_control() == FlowControl::Return
            || instruction.mnemonic() == Mnemonic::Jmp;
        if is_end_of_flow {
            break;
        }
    }
    length
}

/// The first instructions of `code`, up to `maximum_length` bytes, with the moving
/// bytes wildcarded; `None` when the opening does not decode.
pub(crate) fn masked_bytes(
    code: &[u8],
    level: SignatureLevel,
    maximum_length: usize,
) -> Option<MaskedSignature> {
    let mut pattern = Vec::with_capacity(maximum_length + INSTRUCTION_SLACK);
    let mut mask = Vec::with_capacity(maximum_length + INSTRUCTION_SLACK);
    for decoded in decode(code, maximum_length + INSTRUCTION_SLACK) {
        if pattern.len() >= maximum_length {
            break;
        }
        let start = start_of(&decoded.instruction);
        let length = decoded.instruction.len();
        let first_new = mask.len();
        mask.resize(first_new + length, true);
        for (offset, size) in wildcards(&decoded, level) {
            let range_end = (offset + size).min(length);
            for slot in mask
                .iter_mut()
                .skip(first_new + offset)
                .take(range_end.saturating_sub(offset))
            {
                *slot = false;
            }
        }
        pattern.extend_from_slice(code.get(start..start + length)?);
    }
    if pattern.len() < MINIMUM_LITERAL_RUN {
        return None;
    }
    Some(MaskedSignature { pattern, mask })
}

/// Where in a whole function's `code` the bytes a rebuild moves sit (the strict mask:
/// rel32 branch targets and RIP-relative displacements), as the offset of each 4-byte
/// field. Decoding stops at the first byte that is not an instruction; what follows
/// stays literal, on both sides of the comparison.
pub(crate) fn body_mask_offsets(code: &[u8]) -> Vec<usize> {
    let mut offsets = Vec::new();
    for decoded in decode(code, code.len()) {
        let start = start_of(&decoded.instruction);
        for (offset, size) in wildcards(&decoded, SignatureLevel::RelocationAware) {
            let is_within_code = start + offset + size <= code.len();
            if is_within_code {
                offsets.push(start + offset);
            }
        }
    }
    offsets
}

/// FNV-1a over `code` with the bytes at each mask offset (4 each) taken as zero: the
/// fingerprint `resolve.h` computes the same way over the running build.
pub(crate) fn body_hash(code: &[u8], mask_offsets: &[usize]) -> u64 {
    let mut masked = code.to_vec();
    for &offset in mask_offsets {
        for byte in masked.iter_mut().skip(offset).take(DISPLACEMENT_SIZE) {
            *byte = 0;
        }
    }
    masked.iter().fold(FNV_OFFSET_BASIS, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
    })
}

/// The offset of the first instruction of `code` that starts at or after `wanted`;
/// `None` when the code runs out (or stops decoding) before one does.
pub(crate) fn instruction_at_or_after(code: &[u8], wanted: usize) -> Option<usize> {
    decode(code, code.len())
        .map(|decoded| start_of(&decoded.instruction))
        .find(|&position| position >= wanted)
}
