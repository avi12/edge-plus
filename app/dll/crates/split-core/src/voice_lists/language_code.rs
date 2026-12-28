//! A language that a service is asked to list its voices for.

use serde::Serialize;

/// The codes of ISO 639 have two or three letters.
const LONGEST_CODE: usize = 3;
const SHORTEST_CODE: usize = 2;

/// A language without its region, such as `he`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LanguageCode(String);

impl LanguageCode {
    /// The language of `tag`, such as `en-GB`. None for what can't be one: a page may state anything.
    pub fn of_tag(tag: &str) -> Option<Self> {
        let language = tag.split('-').next()?;
        let is_code = (SHORTEST_CODE..=LONGEST_CODE).contains(&language.len())
            && language.bytes().all(|byte| byte.is_ascii_alphabetic());
        is_code.then(|| Self(language.to_ascii_lowercase()))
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
}
