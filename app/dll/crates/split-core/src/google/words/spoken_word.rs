//! The word that is really being said when the service marks one: its marks are not always on it.

use super::code_points::code_points;
use super::{TextRange, WordSegmenter};

/// Finds the words of one text from the marks of the service.
pub struct SpokenWordFinder<'text> {
    text: &'text [u16],
    segmenter: &'text dyn WordSegmenter,
    words: Vec<TextRange>,
    spoken_end: usize,
}

impl<'text> SpokenWordFinder<'text> {
    /// A finder for `text`, before anything of it is said.
    pub fn new(text: &'text [u16], segmenter: &'text dyn WordSegmenter) -> Self {
        Self {
            text,
            segmenter,
            words: segmenter.list_words(text),
            spoken_end: 0,
        }
    }

    /// The marks come in the order they are said. None when a mark says nothing new.
    pub fn find(&mut self, mark: TextRange) -> Option<TextRange> {
        let range = self
            .find_range(mark)
            .filter(|range| range.start >= self.spoken_end)?;
        self.spoken_end = range.end;
        Some(range)
    }

    fn find_range(&self, mark: TextRange) -> Option<TextRange> {
        let late_words = self.find_words_of_late_mark(mark);
        if late_words.is_some() {
            return late_words;
        }
        let is_end_missing = mark.end <= mark.start;
        if is_end_missing {
            return self.find_word_at(mark.start);
        }
        if !self.is_silent_range(mark) {
            return Some(mark);
        }
        // The quote that opens a sentence is marked instead of its first word.
        let is_after_word = self.words.iter().any(|word| word.end == mark.start);
        if is_after_word {
            return None;
        }
        self.find_word_at(mark.end)
    }

    /// After a backtick each mark is one character late. One that starts right on a word is not:
    /// Chinese words are marked character by character.
    fn find_words_of_late_mark(&self, mark: TextRange) -> Option<TextRange> {
        let mut marked: Option<TextRange> = None;
        let mut is_late = false;
        for word in &self.words {
            let is_marked =
                word.start >= self.spoken_end && word.start < mark.end && mark.start < word.end;
            if !is_marked {
                continue;
            }
            marked = Some(TextRange {
                start: marked.map_or(word.start, |earlier| earlier.start),
                end: word.end,
            });
            is_late |= word.start < mark.start || (mark.start < word.start && mark.end < word.end);
        }
        marked.filter(|_| is_late)
    }

    fn find_word_at(&self, start: usize) -> Option<TextRange> {
        self.words.iter().copied().find(|word| word.start == start)
    }

    fn is_silent_range(&self, range: TextRange) -> bool {
        let end = range.end.min(self.text.len());
        let marked = self.text.get(range.start..end).unwrap_or_default();
        code_points(marked).all(|character| self.segmenter.is_silent(character.value))
    }
}
