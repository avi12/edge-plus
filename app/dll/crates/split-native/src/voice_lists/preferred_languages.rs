//! The languages the user prefers in Windows' settings, for a service that lists its voices by
//! language. Edge takes its own from there at first.

use split_core::voice_lists::language_code::LanguageTag;
use windows::System::UserProfile::GlobalizationPreferences;

/// The one that is preferred most comes first. None when Windows doesn't say.
pub(super) fn preferred_languages() -> Vec<LanguageTag> {
    let Ok(languages) = GlobalizationPreferences::Languages() else {
        return Vec::new();
    };
    languages
        .into_iter()
        .filter_map(|tag| LanguageTag::try_from(tag.to_string_lossy()).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_has_one_at_least() {
        assert_ne!(preferred_languages(), []);
    }
}
