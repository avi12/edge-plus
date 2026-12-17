//! Edge's profile folder and the JSON files in it.

use std::fs;
use std::path::{Path, PathBuf};

use crate::platform::{json_text, paths};

pub(crate) const PREFERENCES_FILE: &str = "Preferences";
pub(crate) const LOCAL_STATE_FILE: &str = "Local State";

/// %LOCALAPPDATA%\Microsoft\Edge\User Data
#[must_use]
pub(crate) fn default_user_data() -> PathBuf {
    paths::local_app_data()
        .join("Microsoft")
        .join("Edge")
        .join("User Data")
}

/// Edge writes some of these with a UTF-8 byte-order mark. None when missing or
/// not JSON.
#[must_use]
pub(crate) fn read_json(path: &Path) -> Option<serde_json::Value> {
    let text = fs::read_to_string(path).ok()?;
    json_text::parse(&text).ok()
}
