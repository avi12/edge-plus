//! The words in which a service speaks of a voice, and how much of them is kept.

use super::EnglishLocale;
use crate::google::voices::Gender;

/// The most voices of a list that are kept: a service has a dozen or so.
pub(crate) const MOST_VOICES: usize = 64;

/// The longest name, description, accent or gender that is kept, in bytes.
const LONGEST_WORDS: usize = 200;

/// Between the parts of a voice's row in the list, as Google writes it in its descriptions.
pub(crate) const DESCRIPTION_SEPARATOR: &str = " \u{B7} ";

/// How Google's descriptions name an accent.
const BRITISH_ACCENT: &str = "British Accent";
const AMERICAN_ACCENT: &str = "American Accent";
/// What each such name ends with.
const ACCENT_WORD: &str = "Accent";

impl EnglishLocale {
    /// Its accent, in Google's words. None when nobody knows it.
    pub(crate) const fn accent(self) -> Option<&'static str> {
        match self {
            Self::UnitedStates => Some(AMERICAN_ACCENT),
            Self::Britain => Some(BRITISH_ACCENT),
            Self::Unstated => None,
        }
    }
}

/// What a service says of a voice, each in its own words.
#[derive(Clone, Copy, Debug)]
pub(crate) struct VoiceWords<'service> {
    pub(crate) gender: Option<&'service str>,
    pub(crate) description: Option<&'service str>,
    pub(crate) accent: Option<&'service str>,
}

impl VoiceWords<'_> {
    /// What follows the voice's name in its row.
    pub(super) fn row(&self) -> String {
        let gender = self.gender.map(capitalized);
        let parts = [gender.as_deref(), self.description, self.accent];
        joined_words(parts.into_iter().flatten())
    }
}

/// The parts of `texts` as one text, each part once and the accent last.
pub(crate) fn joined_words<'text>(texts: impl IntoIterator<Item = &'text str>) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in texts.into_iter().flat_map(parts_of) {
        if !parts.contains(&part) {
            parts.push(part);
        }
    }
    parts.sort_by_key(|part| is_accent(part));
    parts.join(DESCRIPTION_SEPARATOR)
}

fn parts_of(description: &str) -> impl Iterator<Item = &str> {
    description.split(DESCRIPTION_SEPARATOR)
}

fn is_accent(part: &str) -> bool {
    let last_word = part.rsplit(' ').next();
    last_word.is_some_and(|word| word.eq_ignore_ascii_case(ACCENT_WORD))
}

/// The accent that a description names, in its own words.
pub(crate) fn accent_named_in(description: &str) -> Option<&str> {
    parts_of(description).find(|part| is_accent(part))
}

/// Empty or over-long words are as good as none.
pub(crate) fn kept_words(words: Option<String>) -> Option<String> {
    words.filter(|words| !words.trim().is_empty() && words.len() <= LONGEST_WORDS)
}

/// The English whose accent a voice's description names, as "British Accent" does. None
/// when it names none, or one unknown here.
pub(crate) fn english_of_description(description: &str) -> Option<EnglishLocale> {
    let is_british = parts_of(description).any(|part| part.eq_ignore_ascii_case(BRITISH_ACCENT));
    is_british.then_some(EnglishLocale::Britain)
}

/// The gender a service's word names, whatever its case. None when `word` is missing or unknown: a
/// gender is never guessed.
pub(super) fn gender_of_word(word: Option<&str>) -> Option<Gender> {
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
