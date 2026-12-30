//! The languages of voices: one that a service is asked to list its voices for, and one that it
//! states for a voice.

use std::fmt;

use serde::{Deserialize, Serialize};

/// The codes of ISO 639 have two or three letters.
const LONGEST_CODE: usize = 3;
const SHORTEST_CODE: usize = 2;
/// Of a script, a region or a variant.
const LONGEST_SUBTAG: usize = 8;
/// A language, its script, its region and one variant.
const MOST_SUBTAGS: usize = 4;

/// What ISO 639 once called some languages, which Google still does, and what they are called now.
const FORMER_CODES: [(&str, &str); 3] = [("iw", "he"), ("in", "id"), ("ji", "yi")];

/// A language without its region, such as `he`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(try_from = "String")]
pub struct LanguageCode(String);

/// A text that names no language.
#[derive(Debug)]
pub struct NotALanguage;

impl fmt::Display for NotALanguage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("not a language")
    }
}

impl TryFrom<String> for LanguageCode {
    type Error = NotALanguage;

    fn try_from(tag: String) -> Result<Self, NotALanguage> {
        Self::of_tag(&tag).ok_or(NotALanguage)
    }
}

impl LanguageCode {
    /// The language of `tag`, such as `en-GB`. None for what can't be one: a page may state anything.
    pub fn of_tag(tag: &str) -> Option<Self> {
        let language = tag.split('-').next()?;
        let is_code = (SHORTEST_CODE..=LONGEST_CODE).contains(&language.len())
            && language.bytes().all(|byte| byte.is_ascii_alphabetic());
        let language = is_code.then(|| language.to_ascii_lowercase())?;
        let renamed = FORMER_CODES.iter().find(|(former, _)| *former == language);
        Some(Self(
            renamed.map_or(language, |(_, code)| (*code).to_owned()),
        ))
    }
}

/// A language with its region where one is stated, such as `fr-CA`: that of a voice, or one a service
/// is asked for.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(try_from = "String")]
pub struct LanguageTag(String);

impl LanguageTag {
    /// As it is written.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Without its region.
    pub(crate) fn language(&self) -> Option<LanguageCode> {
        LanguageCode::of_tag(&self.0)
    }
}

impl TryFrom<String> for LanguageTag {
    type Error = NotALanguage;

    fn try_from(tag: String) -> Result<Self, NotALanguage> {
        let has_language = LanguageCode::of_tag(&tag).is_some();
        let is_subtag = |part: &str| {
            (1..=LONGEST_SUBTAG).contains(&part.len())
                && part.bytes().all(|byte| byte.is_ascii_alphanumeric())
        };
        let is_tag =
            has_language && tag.split('-').all(is_subtag) && tag.split('-').count() <= MOST_SUBTAGS;
        is_tag.then_some(Self(tag)).ok_or(NotALanguage)
    }
}

impl From<LanguageCode> for LanguageTag {
    fn from(code: LanguageCode) -> Self {
        Self(code.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_is_read_without_its_region() {
        let code = |tag| LanguageCode::of_tag(tag).map(|code| code.0);
        assert_eq!(code("he").as_deref(), Some("he"));
        assert_eq!(code("en-GB").as_deref(), Some("en"));
        for tag in ["", "e", "english", "h\"", "-he", "\u{5d0}"] {
            assert_eq!(code(tag), None, "{tag}");
        }
    }

    #[test]
    fn a_stated_language_keeps_its_region() {
        for tag in ["he", "fr-CA", "es-419", "zh-Hant-TW"] {
            let kept = LanguageTag::try_from(tag.to_owned()).unwrap();
            assert_eq!(kept.0, tag);
        }
        for tag in ["", "fr-", "fr-\"", "fr_CA", "fr-a-b-c-d", "fr-abcdefghi"] {
            assert!(LanguageTag::try_from(tag.to_owned()).is_err(), "{tag}");
        }
    }
}
