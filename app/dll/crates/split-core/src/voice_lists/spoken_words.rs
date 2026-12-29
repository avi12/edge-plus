//! The words in which a service speaks of a voice, and how much of them is kept.

use super::EnglishLocale;
use crate::google::voices::Gender;

/// The most voices of a list that are kept: a service has a dozen or so.
pub(crate) const MOST_VOICES: usize = 64;

/// The longest name, description, accent or gender that is kept, in bytes.
const LONGEST_WORDS: usize = 200;

/// Between the parts of a voice's description, as Google writes it.
pub(crate) const DESCRIPTION_SEPARATOR: &str = " \u{B7} ";

/// How Google's descriptions name the accent of Britain.
const BRITISH_ACCENT: &str = "British Accent";

/// Empty or over-long words are as good as none.
pub(crate) fn kept_words(words: Option<String>) -> Option<String> {
    words.filter(|words| !words.trim().is_empty() && words.len() <= LONGEST_WORDS)
}

/// The English whose accent a voice's description names, as "British Accent" does. None
/// when it names none, or one unknown here.
pub(crate) fn english_of_description(description: Option<&str>) -> Option<EnglishLocale> {
    let mut parts = description?.split(DESCRIPTION_SEPARATOR);
    let is_british = parts.any(|part| part.eq_ignore_ascii_case(BRITISH_ACCENT));
    is_british.then_some(EnglishLocale::Britain)
}

/// The gender a service's word names, whatever its case. None when `word` is missing or unknown: a
/// gender is never guessed.
pub(crate) fn gender_of_word(word: Option<&str>) -> Option<Gender> {
    let word = word?;
    [("female", Gender::Female), ("male", Gender::Male)]
        .into_iter()
        .find_map(|(spelling, gender)| word.eq_ignore_ascii_case(spelling).then_some(gender))
}

/// A service's word as it stands in the list.
pub(crate) fn capitalized(word: &str) -> String {
    let mut characters = word.chars();
    let first = characters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(characters).collect()
}
