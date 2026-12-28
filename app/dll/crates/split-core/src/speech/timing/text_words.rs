//! The words of a text, those that the service doesn't mark included, and what is between them.

mod combining_marks;

use std::ops::Range;

use crate::google::spoken_text::is_abbreviation_mark;
use crate::google::words::code_points::code_points;
use combining_marks::is_combining_mark;

/// What a text has before a word.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Break {
    /// A space, or nothing.
    None,
    /// A sign, but not the end of a sentence.
    Clause,
    /// The end of a sentence, a line or the text.
    Sentence,
}

fn is_sentence_end(character: char) -> bool {
    matches!(
        character,
        '.' | '!' | '?' | '…' | '。' | '！' | '？' | '؟' | '।' | '\n'
    )
}

/// Whether `character` belongs to the letter before it: a mark, or what keeps two letters of Hindi
/// or Persian apart or together.
fn continues_letter(character: char) -> bool {
    matches!(character, '\u{200C}' | '\u{200D}') || is_combining_mark(character)
}

/// Whether `sign` opens a Spanish question or call. It is never said, but the service marks it
/// instead of the word it stands before.
pub(super) fn is_opening_sign(sign: &[u16]) -> bool {
    matches!(String::from_utf16(sign).as_deref(), Ok("¿" | "¡"))
}

/// What the text between two words, or before the first, means to a reader.
pub(super) fn break_of(gap: &[u16]) -> Break {
    let mut found = Break::None;
    for character in char::decode_utf16(gap.iter().copied()).flatten() {
        if is_sentence_end(character) {
            return Break::Sentence;
        }
        if !character.is_whitespace() {
            found = Break::Clause;
        }
    }
    found
}

/// Whether `sign` can stand inside a word that goes on with `next`.
fn joins(sign: char, before: char, next: Option<char>) -> bool {
    let Some(next) = next else {
        return false;
    };
    match sign {
        '\'' | '’' | '״' | '׳' => before.is_alphabetic() && next.is_alphabetic(),
        '.' | ',' => before.is_numeric() && next.is_numeric(),
        _ => is_abbreviation_mark(before, sign, next),
    }
}

/// The words in `range` of `text`, both in UTF-16 units.
pub(super) fn words_in(text: &[u16], range: Range<usize>) -> Vec<Range<usize>> {
    let Some(part) = text.get(range.clone()) else {
        return Vec::new();
    };
    let mut words: Vec<Range<usize>> = Vec::new();
    let mut characters = code_points(part)
        .map(|point| (char::from_u32(point.value), point.length))
        .peekable();
    let mut place = range.start;
    let mut before = None;
    while let Some((character, length)) = characters.next() {
        let next = characters.peek().and_then(|(next, _)| *next);
        let starts_word = character.is_some_and(char::is_alphanumeric);
        let goes_on = character.is_some_and(|character| {
            continues_letter(character)
                || before.is_some_and(|before| joins(character, before, next))
        });
        let end = place + length;
        match words.last_mut() {
            Some(word) if word.end == place && (starts_word || goes_on) => word.end = end,
            _ if starts_word => words.push(place..end),
            _ => {}
        }
        before = character;
        place = end;
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<String> {
        let text: Vec<u16> = text.encode_utf16().collect();
        words_in(&text, 0..text.len())
            .into_iter()
            .map(|word| String::from_utf16_lossy(&text[word]))
            .collect()
    }

    fn gap(text: &str) -> Break {
        break_of(&text.encode_utf16().collect::<Vec<_>>())
    }

    #[test]
    fn finds_words() {
        assert_eq!(words(" test,\" she said"), ["test", "she", "said"]);
        assert_eq!(words("it's 3.5 dollars."), ["it's", "3.5", "dollars"]);
        assert_eq!(words("'tis so' \"yes\""), ["tis", "so", "yes"]);
        assert_eq!(words("\u{1F600}, ארה\"ב!"), ["ארה\"ב"]);
        assert_eq!(words("「見て！」と"), ["見て", "と"]);
        assert_eq!(words("हर सुबह, गर्मी"), ["हर", "सुबह", "गर्मी"]);
        assert_eq!(words("... — !").len(), 0);
    }

    #[test]
    fn keeps_words_with_marks_whole() {
        for word in [
            "ไม่ใช่",
            "বিশ্ব",
            "வணக்கம்",
            "గుడ్",
            "သည်",
            "ខ្មែរ",
            "cafe\u{301}",
            "צה\u{201D}ל",
            "שָׁלוֹם",
        ] {
            assert_eq!(words(&format!("({word}) {word}.")), [word, word]);
        }
        assert_eq!(
            words("\u{201D}צה\u{201D} ל").len(),
            2,
            "a quote after a word"
        );
        assert_eq!(words("👨\u{200D}👩 ❤\u{FE0F} \u{301}").len(), 0);
    }

    #[test]
    fn only_in_the_range() {
        let text: Vec<u16> = "one two three".encode_utf16().collect();
        assert_eq!(words_in(&text, 3..8), vec![4..7]);
        assert_eq!(words_in(&text, 9..99).len(), 0);
    }

    #[test]
    fn tells_breaks_apart() {
        assert_eq!(gap(" "), Break::None);
        assert_eq!(gap(""), Break::None);
        assert_eq!(gap(", "), Break::Clause);
        assert_eq!(gap("?\" "), Break::Sentence);
        assert_eq!(gap("\n\n"), Break::Sentence);
        assert_eq!(gap("。「"), Break::Sentence);
    }
}
