//! The file that keeps the voice last picked (split-core's `voice_choice`).

use std::fs;
use std::path::Path;

use split_core::voice_choice::{CHOICE_FILE_NAME, VoiceChoice};

use crate::voice_lists::save_whole;

/// The pick kept in `folder`; none when nothing was picked yet.
pub(crate) fn kept_in(folder: &Path) -> Option<VoiceChoice> {
    if folder.as_os_str().is_empty() {
        return None;
    }
    VoiceChoice::from_text(&fs::read_to_string(folder.join(CHOICE_FILE_NAME)).ok()?)
}

/// Keeps the pick `told` names in `folder`. Whether it was one and is kept.
pub(crate) fn keep_in(folder: &Path, told: &str) -> bool {
    if folder.as_os_str().is_empty() {
        return false;
    }
    let Some(text) = VoiceChoice::from_text(told).and_then(|choice| choice.to_literal()) else {
        return false;
    };
    save_whole(&folder.join(CHOICE_FILE_NAME), &text).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use split_core::online_voices::Service;

    #[test]
    fn a_pick_is_kept_until_the_next_one_and_what_is_none_changes_nothing() {
        let folder = std::env::temp_dir().join("edgeplus-voice-choice");
        fs::create_dir_all(&folder).unwrap();
        let _absent = fs::remove_file(folder.join(CHOICE_FILE_NAME));
        assert_eq!(kept_in(&folder), None);
        assert!(keep_in(&folder, r#"{"added":"google-nova"}"#));
        assert!(!keep_in(&folder, "{ not json"));
        let kept = kept_in(&folder);
        assert_eq!(kept, Some(VoiceChoice::Added("google-nova".to_owned())));
        assert_eq!(kept.unwrap().service(), Some(Service::Google));
        assert!(keep_in(&folder, r#"{"edges":"Microsoft Ava"}"#));
        assert_eq!(kept_in(&folder).unwrap().service(), None);
        fs::remove_dir_all(folder).unwrap();
    }
}
