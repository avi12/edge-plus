//! The service's marks made into words of the text that was asked for.

use super::code_points::code_points;
use super::spoken_word::SpokenWordFinder;
use super::{TextRange, WordSegmenter};
use crate::google::wire::messages::{CharacterIndex, MarkKind, WordMark};
use crate::speech::{SpeechSeconds, SpokenWord};

/// Reads the marks of one text.
pub(crate) struct WordReader<'text> {
    finder: SpokenWordFinder<'text>,
    character_starts: Vec<usize>,
    start_character: CharacterIndex,
    start_seconds: SpeechSeconds,
}

impl<'text> WordReader<'text> {
    pub(crate) fn new(text: &'text [u16], segmenter: &'text dyn WordSegmenter) -> Self {
        let mut character_starts = Vec::with_capacity(text.len() + 1);
        character_starts.push(0);
        character_starts.extend(code_points(text).scan(0, |end, character| {
            *end += character.length;
            Some(*end)
        }));
        Self {
            finder: SpokenWordFinder::new(text, segmenter),
            character_starts,
            start_character: CharacterIndex::default(),
            start_seconds: SpeechSeconds::default(),
        }
    }

    /// A word comes as two marks, where it starts and where it ends, and is known at the second.
    /// None when that one says nothing new.
    pub(crate) fn read(&mut self, mark: &WordMark) -> Option<SpokenWord> {
        if mark.kind == MarkKind::Start {
            self.start_character = mark.character;
            self.start_seconds = mark.seconds;
            return None;
        }
        let word = self.finder.find(TextRange {
            start: self.unit_index(self.start_character),
            end: self.unit_index(mark.character),
        })?;
        Some(SpokenWord {
            start: word.start,
            length: word.end.saturating_sub(word.start),
            seconds: self.start_seconds,
        })
    }

    /// The marks count whole characters; one behind the text is its end.
    fn unit_index(&self, character: CharacterIndex) -> usize {
        usize::try_from(character.0)
            .ok()
            .and_then(|character| self.character_starts.get(character))
            .or(self.character_starts.last())
            .copied()
            .unwrap_or_default()
    }
}
