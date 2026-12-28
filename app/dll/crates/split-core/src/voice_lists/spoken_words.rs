//! The words in which a service speaks of a voice, and how much of them is kept.

use crate::google::voices::Gender;

/// The most voices of a list that are kept: a service has a dozen or so.
pub(crate) const MOST_VOICES: usize = 64;

/// The longest name, description, accent or gender that is kept, in bytes.
const LONGEST_WORDS: usize = 200;

/// Empty or over-long words are as good as none.
pub(crate) fn kept_words(words: Option<String>) -> Option<String> {
    words.filter(|words| !words.trim().is_empty() && words.len() <= LONGEST_WORDS)
}

/// The gender a service's word names, whatever its case. None when `word` is missing or unknown: a
/// gender is never guessed.
pub(crate) fn gender_of_word(word: Option<&str>) -> Option<Gender> {
    let word = word?;
    [("female", Gender::Female), ("male", Gender::Male)]
        .into_iter()
        .find_map(|(spelling, gender)| word.eq_ignore_ascii_case(spelling).then_some(gender))
}
