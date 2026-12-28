//! Which word of the text a mark of the service is really on.

pub mod code_points;
#[cfg(test)]
pub(crate) mod space_segmenter;
pub mod spoken_word;
pub mod word_reader;

/// A stretch of a text, in UTF-16 units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextRange {
    /// Its first unit.
    pub start: usize,
    /// Behind its last one.
    pub end: usize,
}

/// What Unicode says about a text: the ICU that comes with Windows in Edge, a fake in the tests.
pub trait WordSegmenter {
    /// The words in order, without the spaces and punctuation between them. None when the text
    /// can't be read.
    fn list_words(&self, text: &[u16]) -> Vec<TextRange>;
    /// Whether the code point stands around a word and is never said itself, unlike "&" or "%".
    fn is_silent(&self, code_point: u32) -> bool;
}
