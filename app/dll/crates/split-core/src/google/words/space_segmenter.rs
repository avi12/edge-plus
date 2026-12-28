//! A stand-in for Windows' ICU.

use super::{TextRange, WordSegmenter};

const SPACE: u16 = 0x20;

/// Words are what stands between spaces.
pub(crate) struct SpaceSegmenter;

impl WordSegmenter for SpaceSegmenter {
    fn list_words(&self, text: &[u16]) -> Vec<TextRange> {
        let mut start = 0;
        text.split(|unit| *unit == SPACE)
            .map(|word| {
                let range = TextRange {
                    start,
                    end: start + word.len(),
                };
                start = range.end + 1;
                range
            })
            .collect()
    }

    fn is_silent(&self, code_point: u32) -> bool {
        code_point == u32::from(SPACE)
    }
}
