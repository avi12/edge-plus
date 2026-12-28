//! A masked signature: a function's bytes with the ones a rebuild moves wildcarded.
//!
//! msedge.dll's .text holds no base relocation, so the only bytes of a function that
//! move from build to build are the 32-bit displacements of calls, jumps and
//! RIP-relative operands. The DLL's scanner (`src/edge/resolve/signatures/signature.h`) matches
//! what this writes.

use std::fmt::Write as _;

/// How much of an instruction a signature wildcards.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum SignatureLevel {
    /// Only what a rebuild moves: rel32 branch targets and RIP-relative displacements.
    RelocationAware,
    /// Also every memory displacement and 32/64-bit immediate: tolerates a struct that
    /// grew a field, at the price of a less specific pattern.
    Tolerant,
}

impl SignatureLevel {
    /// Strict first, then tolerant: the order every probe list tries them.
    pub(crate) const ALL: [Self; 2] = [Self::RelocationAware, Self::Tolerant];
}

/// The fewest bytes a signature (and the literal run a scan looks for) may have.
pub(crate) const MINIMUM_LITERAL_RUN: usize = 4;

/// A pattern and which of its bytes must match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MaskedSignature {
    pub(crate) pattern: Vec<u8>,
    /// `true`: the byte must match; `false`: any byte.
    pub(crate) mask: Vec<bool>,
}

impl MaskedSignature {
    pub(crate) fn len(&self) -> usize {
        self.pattern.len()
    }

    /// "48 8B ?? 05 ...": the form signatures.g.h stores and signature.h parses.
    pub(crate) fn text(&self) -> String {
        let mut text = String::with_capacity(self.pattern.len() * 3);
        for (index, (byte, is_kept)) in self.pattern.iter().zip(&self.mask).enumerate() {
            if index > 0 {
                text.push(' ');
            }
            if *is_kept {
                let _ = write!(text, "{byte:02X}");
            } else {
                text.push_str("??");
            }
        }
        text
    }

    /// The start and length of the first of the longest runs of bytes that must match:
    /// what a scan looks for.
    pub(crate) fn longest_literal_run(&self) -> (usize, usize) {
        let (mut best_start, mut best_length) = (0, 0);
        let mut start = None;
        for (index, is_kept) in self.mask.iter().enumerate() {
            if !is_kept {
                start = None;
                continue;
            }
            let run_start = *start.get_or_insert(index);
            let length = index - run_start + 1;
            if length > best_length {
                best_start = run_start;
                best_length = length;
            }
        }
        (best_start, best_length)
    }

    /// The literal run a scan looks for, and where in the signature it starts; `None`
    /// when it is too short to scan for.
    pub(crate) fn scan_run(&self) -> Option<(&[u8], usize)> {
        let (start, length) = self.longest_literal_run();
        if length < MINIMUM_LITERAL_RUN {
            return None;
        }
        Some((self.pattern.get(start..start + length)?, start))
    }

    pub(crate) fn prefix(&self, length: usize) -> Self {
        let kept = length.min(self.pattern.len());
        Self {
            pattern: self.pattern.iter().take(kept).copied().collect(),
            mask: self.mask.iter().take(kept).copied().collect(),
        }
    }

    /// The first byte `bytes` does not match; `None` when it matches all of it.
    pub(crate) fn first_difference(&self, bytes: &[u8]) -> Option<usize> {
        self.pattern
            .iter()
            .zip(&self.mask)
            .zip(bytes)
            .position(|((pattern, is_kept), byte)| *is_kept && pattern != byte)
    }
}

#[cfg(test)]
mod tests {
    use super::MaskedSignature;

    #[test]
    fn writes_wildcards_and_finds_the_longest_run() {
        let signature = MaskedSignature {
            pattern: vec![0x48, 0x8B, 0, 0x05, 0x06, 0x07],
            mask: vec![true, true, false, true, true, true],
        };
        assert_eq!(signature.text(), "48 8B ?? 05 06 07");
        assert_eq!(signature.longest_literal_run(), (3, 3));
        assert_eq!(
            signature.first_difference(&[0x48, 0x8B, 0xFF, 0x05, 0x06, 0x08]),
            Some(5)
        );
    }
}
