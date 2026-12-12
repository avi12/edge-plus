//! Instructions decoded from the mapped image, in Intel syntax, with the RVA a call,
//! jump or RIP-relative operand reaches.

use iced_x86::{Decoder, DecoderOptions, Formatter, Instruction, IntelFormatter, OpKind};

use crate::binary::image::PeImage;

/// The address msedge.dll is linked at.
pub(crate) const IMAGE_BASE: u64 = 0x1_8000_0000;
const BITNESS: u32 = 64;

/// One decoded instruction.
pub(crate) struct Decoded {
    pub(crate) rva: u32,
    /// Lower-case, as Iced names it ("call", "jmp", "je").
    pub(crate) mnemonic: String,
    pub(crate) text: String,
    /// The RVA a RIP-relative operand addresses, else a near branch's target.
    pub(crate) target: Option<u64>,
}

/// The instructions decoded from `length` bytes at `rva` of the mapped image, up to
/// the first that does not decode.
pub(crate) fn instructions(image: &PeImage, rva: u32, length: usize) -> Vec<Decoded> {
    let code = image.mapped(rva, length);
    let start = IMAGE_BASE + u64::from(rva);
    let mut decoder = Decoder::with_ip(BITNESS, &code, start, DecoderOptions::NONE);
    let mut formatter = IntelFormatter::new();
    let mut instruction = Instruction::default();
    let mut listing = Vec::new();
    while decoder.can_decode() {
        decoder.decode_out(&mut instruction);
        if instruction.is_invalid() {
            break;
        }
        let mut text = String::new();
        formatter.format(&instruction, &mut text);
        listing.push(Decoded {
            rva: u32::try_from(instruction.ip() - IMAGE_BASE).unwrap_or(u32::MAX),
            mnemonic: format!("{:?}", instruction.mnemonic()).to_lowercase(),
            text,
            target: target_of(&instruction),
        });
    }
    listing
}

fn target_of(instruction: &Instruction) -> Option<u64> {
    if instruction.is_ip_rel_memory_operand() {
        return Some(instruction.ip_rel_memory_address().wrapping_sub(IMAGE_BASE));
    }
    if instruction.op0_kind() == OpKind::NearBranch64 {
        return Some(instruction.near_branch_target().wrapping_sub(IMAGE_BASE));
    }
    None
}
