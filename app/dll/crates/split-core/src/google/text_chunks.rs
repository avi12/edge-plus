//! A text cut into pieces short enough for one request.

use super::words::code_points::{character_of, is_inside_character};

/// Google's service stops 45 seconds into a request, whatever is left of its text. Chinese, the slowest
/// language measured, gets through some 1,000 characters by then.
pub const MAX_CHUNK_LENGTH: usize = 500;

const BYTE_ORDER_MARK: char = '\u{FEFF}';
const SPACE: u16 = 0x20;

/// A piece of a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextChunk {
    /// What it says.
    pub text: Vec<u16>,
    /// Where it begins in the whole text, in UTF-16 units.
    pub start: usize,
}

/// The chunks in order, without the blank ones. `max_length` is at least 1.
pub fn split_text(text: &[u16], max_length: usize) -> Vec<TextChunk> {
    let mut chunks = Vec::new();
    let mut start = 0;
    let mut rest = text;
    while let Some((chunk, behind)) = rest.split_at_checked(first_chunk_length(rest, max_length))
        && !chunk.is_empty()
    {
        if !chunk.iter().copied().all(is_blank) {
            chunks.push(TextChunk {
                text: chunk.to_vec(),
                start,
            });
        }
        start += chunk.len();
        rest = behind;
    }
    chunks
}

/// Like [`split_text`], with the first chunk cut at `first_max_length` and the rest at `max_length`.
pub fn split_text_starting_short(
    text: &[u16],
    first_max_length: usize,
    max_length: usize,
) -> Vec<TextChunk> {
    let is_start_short = first_max_length < max_length && text.len() > first_max_length;
    if !is_start_short {
        return split_text(text, max_length);
    }
    let (head, tail) = text.split_at(first_chunk_length(text, first_max_length));
    let mut chunks = split_text(head, first_max_length);
    let head_length = head.len();
    chunks.extend(
        split_text(tail, max_length)
            .into_iter()
            .map(|chunk| TextChunk {
                start: chunk.start + head_length,
                ..chunk
            }),
    );
    chunks
}

fn is_blank(unit: u16) -> bool {
    character_of(unit)
        .is_some_and(|character| character.is_whitespace() || character == BYTE_ORDER_MARK)
}

/// The length of the first chunk of `rest`: up to a sentence end past half the limit, else to the
/// last space, else as much as fits.
fn first_chunk_length(rest: &[u16], max_length: usize) -> usize {
    let Some(candidate) = rest
        .get(..max_length)
        .filter(|candidate| candidate.len() < rest.len())
    else {
        return rest.len();
    };
    let sentences_length = length_to_sentence_end(candidate);
    let is_sentence_end_late_enough = sentences_length > max_length / 2 + 1;
    if is_sentence_end_late_enough {
        return sentences_length;
    }
    let space = candidate.iter().rposition(|unit| *unit == SPACE);
    if let Some(space) = space.filter(|space| *space > 0) {
        return space;
    }
    if !is_inside_character(rest, max_length) {
        return max_length;
    }
    // A limit of one unit still has to move past a character of two.
    let is_whole_character_too_long = max_length == 1;
    if is_whole_character_too_long {
        2
    } else {
        max_length - 1
    }
}

/// The length of `text` up to and including its last sentence end; 0 without one.
fn length_to_sentence_end(text: &[u16]) -> usize {
    let is_sentence_end = |index: usize, unit: u16| match character_of(unit) {
        Some('\n' | '\u{3002}' | '\u{FF01}' | '\u{FF1F}') => true,
        Some('.' | '!' | '?') => text.get(index + 1) == Some(&SPACE),
        _ => false,
    };
    let last = text
        .iter()
        .enumerate()
        .rfind(|(index, unit)| is_sentence_end(*index, **unit));
    last.map_or(0, |(index, _)| index + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    fn split(text: &str, max_length: usize) -> Vec<(String, usize)> {
        split_text(&utf16(text), max_length)
            .into_iter()
            .map(|chunk| (String::from_utf16(&chunk.text).unwrap(), chunk.start))
            .collect()
    }

    fn joined(chunks: &[(String, usize)]) -> String {
        chunks.iter().map(|(text, _)| text.as_str()).collect()
    }

    #[test]
    fn a_short_text_stays_whole() {
        let chunks = split_text(&utf16("Hello there."), MAX_CHUNK_LENGTH);
        assert_eq!(
            chunks,
            [TextChunk {
                text: utf16("Hello there."),
                start: 0
            }]
        );
    }

    #[test]
    fn cuts_behind_sentences() {
        let text = "One two three. Four five six. Seven eight nine.";
        let chunks = split(text, 20);
        assert_eq!(joined(&chunks), text);
        assert_eq!(chunks[0].0, "One two three.");
        for (chunk, start) in chunks {
            assert!(chunk.len() <= 20);
            assert_eq!(&text[start..start + chunk.len()], chunk);
        }
    }

    #[test]
    fn a_short_start_cuts_the_first_chunk_only() {
        let text = utf16(&"word ".repeat(40));
        let chunks = split_text_starting_short(&text, 50, 120);
        let lengths: Vec<usize> = chunks.iter().map(|chunk| chunk.text.len()).collect();
        assert!(lengths[0] <= 50, "{lengths:?}");
        assert!(lengths[1..].iter().all(|length| *length <= 120));
        assert_eq!(chunks[1].start, chunks[0].text.len());
        let joined: usize = lengths.iter().sum();
        assert!(joined <= text.len() && joined + 2 >= text.len());
    }

    #[test]
    fn a_chinese_full_stop_has_no_space_behind_it() {
        let first = "\u{8FD9}\u{662F}\u{7B2C}\u{4E00}\u{4E2A}\u{53E5}\u{5B50}\u{3002}";
        let second = "\u{8FD9}\u{662F}\u{7B2C}\u{4E8C}\u{4E2A}\u{53E5}\u{5B50}\u{3002}";
        let chunks = split(&format!("{first}{second}"), 10);
        assert_eq!(chunks, [(first.to_owned(), 0), (second.to_owned(), 8)]);
    }

    #[test]
    fn a_late_space_beats_an_early_sentence_end() {
        assert_eq!(
            split("Hi. One two three four five", 20)[0].0,
            "Hi. One two three"
        );
    }

    #[test]
    fn a_text_without_spaces_is_cut_at_the_limit() {
        let lengths: Vec<usize> = split(&"a".repeat(25), 10)
            .iter()
            .map(|(text, _)| text.len())
            .collect();
        assert_eq!(lengths, [10, 10, 5]);
        assert_eq!(
            split_text(&vec![0x61; MAX_CHUNK_LENGTH + 1], MAX_CHUNK_LENGTH).len(),
            2
        );
    }

    #[test]
    fn blank_chunks_are_left_out() {
        let spaced = split("aaaaaaaa.  \n\u{A0}  b", 10);
        assert_eq!(spaced.len(), 2);
        assert!(spaced[1].0.ends_with('b'));
        assert_eq!(split("", 10), []);
        assert_eq!(split(" \r\n\t\u{FEFF}", 10), []);
    }

    #[test]
    fn no_face_is_cut_in_two() {
        let faces = "\u{1F600}".repeat(6);
        let chunks = split(&faces, 5);
        assert_eq!(chunks.len(), 3);
        assert_eq!(joined(&chunks), faces);
        assert_eq!(split(&faces, 1).len(), 6);
    }
}
