//! Where the words of a text are, and which characters are never said, as the ICU that comes with
//! Windows knows them.

use split_core::google::words::{TextRange, WordSegmenter};
use std::ptr::NonNull;
use windows_sys::Win32::Globalization::{
    U_END_PUNCTUATION, U_START_PUNCTUATION, U_ZERO_ERROR, UBRK_WORD, UBRK_WORD_NONE_LIMIT,
    UBreakIterator, UCHAR_QUOTATION_MARK, UCHAR_TERMINAL_PUNCTUATION, u_charType,
    u_hasBinaryProperty, u_isUWhiteSpace, ubrk_close, ubrk_first, ubrk_getRuleStatus, ubrk_next,
    ubrk_open,
};

/// Windows' ICU.
#[derive(Clone, Copy, Debug, Default)]
pub struct IcuSegmenter;

impl WordSegmenter for IcuSegmenter {
    fn list_words(&self, text: &[u16]) -> Vec<TextRange> {
        WordBreaks::open(text).map_or_else(Vec::new, WordBreaks::list_words)
    }

    fn is_silent(&self, code_point: u32) -> bool {
        let Ok(code_point) = i32::try_from(code_point) else {
            return false;
        };
        // SAFETY: these take any number and only read ICU's own tables.
        let (kind, is_space, is_quote, is_terminal) = unsafe {
            (
                i32::from(u_charType(code_point)),
                u_isUWhiteSpace(code_point) != 0,
                u_hasBinaryProperty(code_point, UCHAR_QUOTATION_MARK) != 0,
                u_hasBinaryProperty(code_point, UCHAR_TERMINAL_PUNCTUATION) != 0,
            )
        };
        let is_bracket = kind == U_START_PUNCTUATION || kind == U_END_PUNCTUATION;
        is_space || is_quote || is_terminal || is_bracket
    }
}

/// ICU's walk through the word breaks of a text, which it reads in place.
struct WordBreaks<'text> {
    iterator: NonNull<UBreakIterator>,
    _text: &'text [u16],
}

impl<'text> WordBreaks<'text> {
    fn open(text: &'text [u16]) -> Option<Self> {
        // The rules every language shares; the dictionaries for the ones written without spaces
        // come with them.
        const ANY_LANGUAGE: &std::ffi::CStr = c"";
        let length = i32::try_from(text.len()).ok()?;
        let mut status = U_ZERO_ERROR;
        // SAFETY: the locale is terminated, `text` has `length` units and outlives the iterator,
        // which borrows it.
        let iterator = unsafe {
            ubrk_open(
                UBRK_WORD,
                ANY_LANGUAGE.as_ptr().cast(),
                text.as_ptr(),
                length,
                &raw mut status,
            )
        };
        let breaks = Self {
            iterator: NonNull::new(iterator)?,
            _text: text,
        };
        // Less than zero is a warning.
        (status <= U_ZERO_ERROR).then_some(breaks)
    }

    fn list_words(self) -> Vec<TextRange> {
        let mut words = Vec::new();
        // SAFETY: the iterator is open until `self` is dropped.
        let mut start = unsafe { ubrk_first(self.iterator.as_ptr()) };
        // Behind the last break comes UBRK_DONE, which is negative.
        while let Some((end, is_word)) = self.next()
            && let (Ok(first), Ok(behind)) = (usize::try_from(start), usize::try_from(end))
        {
            if is_word {
                words.push(TextRange {
                    start: first,
                    end: behind,
                });
            }
            start = end;
        }
        words
    }

    /// The next break, and whether it ends a word.
    fn next(&self) -> Option<(i32, bool)> {
        // SAFETY: the iterator is open until `self` is dropped.
        let end = unsafe { ubrk_next(self.iterator.as_ptr()) };
        if end < 0 {
            return None;
        }
        // SAFETY: as above.
        let status = unsafe { ubrk_getRuleStatus(self.iterator.as_ptr()) };
        Some((end, status >= UBRK_WORD_NONE_LIMIT))
    }
}

impl Drop for WordBreaks<'_> {
    fn drop(&mut self) {
        // SAFETY: opened by `open`, closed once.
        unsafe { ubrk_close(self.iterator.as_ptr()) };
    }
}

/// With them the tests of `SpokenWordFinder`, which are about real words. The marks are the kinds
/// the service was seen to send.
#[cfg(test)]
mod tests {
    use super::*;
    use split_core::google::words::spoken_word::SpokenWordFinder;

    fn find_spoken(text: &str, marks: &[(usize, usize)]) -> Vec<String> {
        let text: Vec<u16> = text.encode_utf16().collect();
        let mut finder = SpokenWordFinder::new(&text, &IcuSegmenter);
        marks
            .iter()
            .filter_map(|(start, end)| {
                finder.find(TextRange {
                    start: *start,
                    end: *end,
                })
            })
            .map(|range| String::from_utf16(&text[range.start..range.end]).unwrap())
            .collect()
    }

    fn list_words(text: &str) -> Vec<TextRange> {
        IcuSegmenter.list_words(&text.encode_utf16().collect::<Vec<_>>())
    }

    #[test]
    fn marks_on_their_words_are_kept() {
        let marks = [
            (0, 4),
            (5, 6),
            (6, 7),
            (7, 8),
            (9, 10),
            (11, 14),
            (15, 19),
            (20, 23),
        ];
        assert_eq!(
            find_spoken("Read a_b & 50% U.S. too", &marks),
            ["Read", "a", "_", "b", "&", "50%", "U.S.", "too"]
        );
        assert_eq!(
            find_spoken(
                "\u{4ED6}\u{8BF4}\u{4F60}\u{597D}",
                &[(0, 1), (1, 2), (2, 3), (3, 4)]
            ),
            ["\u{4ED6}", "\u{8BF4}", "\u{4F60}", "\u{597D}"],
            "Chinese marks that split a word"
        );
    }

    #[test]
    fn marks_on_quotes_and_brackets() {
        assert_eq!(
            find_spoken("\"Hello\" she said.", &[(0, 1), (6, 7), (8, 11)]),
            ["Hello", "she"],
            "the word behind an opening quote, and none behind a closing one"
        );
        let hebrew = "\u{5D4}\u{5D5}\u{5D0} \u{5D0}\u{5DE}\u{5E8} \
                      \"\u{5E9}\u{5DC}\u{5D5}\u{5DD}\" \
                      (\u{5DC}\u{5DB}\u{5D5}\u{5DC}\u{5DD}) \
                      \u{5D5}\u{5E2}\u{5DB}\u{5E9}\u{5D9}\u{5D5}.";
        assert_eq!(
            find_spoken(hebrew, &[(0, 3), (4, 7), (9, 13), (15, 16), (21, 22)]),
            [
                "\u{5D4}\u{5D5}\u{5D0}",
                "\u{5D0}\u{5DE}\u{5E8}",
                "\u{5E9}\u{5DC}\u{5D5}\u{5DD}",
                "\u{5DC}\u{5DB}\u{5D5}\u{5DC}\u{5DD}"
            ]
        );
    }

    #[test]
    fn late_marks_go_back_onto_their_words() {
        let marks = [(0, 3), (6, 9), (10, 13), (15, 18), (20, 24), (25, 29)];
        assert_eq!(
            find_spoken("Use `npm run` now, then stop.", &marks),
            ["Use", "npm", "run", "now", "then", "stop"]
        );
        assert_eq!(
            find_spoken(
                "`asked` \u{201C}Yes\u{201D} - so",
                &[(2, 8), (8, 10), (15, 16)]
            ),
            ["asked", "Yes", "so"],
            "a late mark that reaches into the next word"
        );
    }

    #[test]
    fn odd_marks() {
        assert_eq!(find_spoken("It costs 3.5 dollars", &[(9, 8)]), ["3.5"]);
        assert_eq!(find_spoken("Hello", &[(0, 5), (0, 5)]), ["Hello"]);
        assert_eq!(find_spoken("Hello", &[(90, 95), (5, 5), (5, 90)]), [""; 0]);
        assert_eq!(find_spoken("", &[(0, 0), (0, 1)]), [""; 0]);
    }

    #[test]
    fn words_of_texts() {
        assert_eq!(list_words(""), []);
        assert_eq!(list_words(" - "), []);
        let thai =
            list_words("\u{E2A}\u{E27}\u{E31}\u{E2A}\u{E14}\u{E35}\u{E04}\u{E23}\u{E31}\u{E1A}");
        assert_eq!(thai.len(), 2, "two Thai words, written without a space");
        assert_eq!(thai[1].start, 6);
    }
}
