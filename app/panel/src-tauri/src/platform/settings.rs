//! The user's choices, in `settings.json`. The file keeps exactly the shape the
//! earlier panels (Tauri, then `WinUI`) wrote, so an existing file carries over;
//! keep it so.

use std::fs;
use std::io;
use std::ops::{Deref, DerefMut};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Deserializer, Serialize};

use crate::platform::locking::lock;
use crate::platform::{json_text, paths};

mod theming;

pub(crate) use crate::platform::settings::theming::{ColorMode, ThemeEntry, ThemeSource, Theming};

/// Held by every load-change-save-apply sequence, so the window's actions and
/// the background watchers never interleave on the file or on the DLL.
static GATE: Mutex<()> = Mutex::new(());

/// The settings as the file holds them, read under the gate and held with it:
/// the only way a writer gets them, so no load-change-save-apply sequence can
/// run outside the gate. It reads as `Settings` (`Deref`); the gate opens when
/// it drops.
pub(crate) struct Locked {
    settings: Settings,
    _gate: MutexGuard<'static, ()>,
}

/// Takes the gate, then loads. A panic that poisoned the gate left nothing
/// half-written that the next load would not read past.
#[must_use]
pub(crate) fn locked() -> Locked {
    let gate = lock(&GATE);
    Locked {
        settings: Settings::load(),
        _gate: gate,
    }
}

impl Deref for Locked {
    type Target = Settings;

    fn deref(&self) -> &Settings {
        &self.settings
    }
}

impl DerefMut for Locked {
    fn deref_mut(&mut self) -> &mut Settings {
        &mut self.settings
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub(crate) enum Feature {
    NativeSplit,
    Theming,
    QuietDevMode,
    /// `protocol_handlers.h`
    ProtocolHandlers,
    /// find.h
    EnhancedFind,
    /// `theme_follow.h`
    WebUiFollowsTheme,
    /// `live_preview.h`
    LivePreview,
    /// `cyberpunk_skin.h` and `tab_shape.h`
    CyberpunkSkin,
    /// `reading_mode.h`; the two themes are picked in reading mode itself and
    /// kept by the DLL.
    ReadingTheme,
    /// `remix_mode.h`: Create a remix's pages follow Edge's light or dark and
    /// the Edge+ theme.
    RemixTheme,
    /// `remote_debugging.h`: Edge's remote debugging prompt gains "Allow this
    /// session".
    RemoteDebugging,
    /// `voices/`: Google's voices join Read Aloud's voice list.
    GoogleVoices,
    /// `voices/`: Claude's join them, spoken through the user's own claude.ai
    /// session.
    ClaudeVoices,
    /// `voices/`: and `ChatGPT`'s, spoken through the user's own chatgpt.com
    /// session.
    ChatgptVoices,
    /// `voices/`: Read Aloud's voice options gain an "Audio output" list, which
    /// every voice is heard through.
    AudioOutput,
    /// `voices/`: they list Microsoft's voices by language, as they do Claude's.
    VoicesByLanguage,
}

impl Feature {
    pub(crate) const ALL: [Self; 16] = [
        Self::NativeSplit,
        Self::Theming,
        Self::QuietDevMode,
        Self::ProtocolHandlers,
        Self::EnhancedFind,
        Self::WebUiFollowsTheme,
        Self::LivePreview,
        Self::CyberpunkSkin,
        Self::ReadingTheme,
        Self::RemixTheme,
        Self::RemoteDebugging,
        Self::GoogleVoices,
        Self::ClaudeVoices,
        Self::ChatgptVoices,
        Self::AudioOutput,
        Self::VoicesByLanguage,
    ];

    /// Runs inside Edge through the DLL, so it needs the DLL loaded and a build
    /// the DLL supports. `QuietDevMode` alone is the panel's own: it only edits
    /// Preferences, and survives any Edge update.
    #[must_use]
    pub(crate) const fn is_in_dll(self) -> bool {
        !matches!(self, Self::QuietDevMode)
    }
}

/// A settings file written when a removed switch existed still loads: an
/// unknown field is ignored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Features {
    #[serde(rename = "nativeSplit")]
    pub is_native_split_enabled: bool,
    #[serde(rename = "theming")]
    pub is_theming_enabled: bool,
    #[serde(rename = "quietDevMode")]
    pub is_quiet_dev_mode_enabled: bool,
    #[serde(rename = "protocolHandlers")]
    pub is_protocol_handlers_enabled: bool,
    #[serde(rename = "enhancedFind")]
    pub is_enhanced_find_enabled: bool,
    #[serde(rename = "webUiFollowsTheme")]
    pub is_web_ui_follows_theme_enabled: bool,
    #[serde(rename = "livePreview")]
    pub is_live_preview_enabled: bool,
    /// On by default: it was part of the theming until it got a switch of its
    /// own. Saved under its oldest name (the cut-corner tabs' switch, which the
    /// skin replaced) so a saved choice carries over.
    #[serde(rename = "tabSpine")]
    pub is_cyberpunk_skin_enabled: bool,
    #[serde(rename = "readingTheme")]
    pub is_reading_theme_enabled: bool,
    #[serde(rename = "remixTheme")]
    pub is_remix_theme_enabled: bool,
    #[serde(rename = "remoteDebugging")]
    pub is_remote_debugging_enabled: bool,
    #[serde(rename = "googleVoices")]
    pub is_google_voices_enabled: bool,
    #[serde(rename = "claudeVoices")]
    pub is_claude_voices_enabled: bool,
    #[serde(rename = "chatgptVoices")]
    pub is_chatgpt_voices_enabled: bool,
    #[serde(rename = "audioOutput")]
    pub is_audio_output_enabled: bool,
    #[serde(rename = "voicesByLanguage")]
    pub is_voices_by_language_enabled: bool,
}

impl Default for Features {
    fn default() -> Self {
        Self {
            is_native_split_enabled: true,
            is_theming_enabled: false,
            is_quiet_dev_mode_enabled: false,
            is_protocol_handlers_enabled: false,
            is_enhanced_find_enabled: false,
            is_web_ui_follows_theme_enabled: false,
            is_live_preview_enabled: false,
            is_cyberpunk_skin_enabled: true,
            is_reading_theme_enabled: false,
            is_remix_theme_enabled: false,
            is_remote_debugging_enabled: false,
            is_google_voices_enabled: false,
            is_claude_voices_enabled: false,
            is_chatgpt_voices_enabled: false,
            is_audio_output_enabled: false,
            is_voices_by_language_enabled: false,
        }
    }
}

impl Features {
    /// Every switch off: the starting point for the effective set.
    #[must_use]
    pub(crate) fn none() -> Self {
        let mut features = Self::default();
        for feature in Feature::ALL {
            features.set(feature, false);
        }
        features
    }

    #[must_use]
    pub(crate) fn is_on(&self, feature: Feature) -> bool {
        match feature {
            Feature::NativeSplit => self.is_native_split_enabled,
            Feature::Theming => self.is_theming_enabled,
            Feature::QuietDevMode => self.is_quiet_dev_mode_enabled,
            Feature::ProtocolHandlers => self.is_protocol_handlers_enabled,
            Feature::EnhancedFind => self.is_enhanced_find_enabled,
            Feature::WebUiFollowsTheme => self.is_web_ui_follows_theme_enabled,
            Feature::LivePreview => self.is_live_preview_enabled,
            Feature::CyberpunkSkin => self.is_cyberpunk_skin_enabled,
            Feature::ReadingTheme => self.is_reading_theme_enabled,
            Feature::RemixTheme => self.is_remix_theme_enabled,
            Feature::RemoteDebugging => self.is_remote_debugging_enabled,
            Feature::GoogleVoices => self.is_google_voices_enabled,
            Feature::ClaudeVoices => self.is_claude_voices_enabled,
            Feature::ChatgptVoices => self.is_chatgpt_voices_enabled,
            Feature::AudioOutput => self.is_audio_output_enabled,
            Feature::VoicesByLanguage => self.is_voices_by_language_enabled,
        }
    }

    pub(crate) fn set(&mut self, feature: Feature, is_on: bool) {
        let switch = match feature {
            Feature::NativeSplit => &mut self.is_native_split_enabled,
            Feature::Theming => &mut self.is_theming_enabled,
            Feature::QuietDevMode => &mut self.is_quiet_dev_mode_enabled,
            Feature::ProtocolHandlers => &mut self.is_protocol_handlers_enabled,
            Feature::EnhancedFind => &mut self.is_enhanced_find_enabled,
            Feature::WebUiFollowsTheme => &mut self.is_web_ui_follows_theme_enabled,
            Feature::LivePreview => &mut self.is_live_preview_enabled,
            Feature::CyberpunkSkin => &mut self.is_cyberpunk_skin_enabled,
            Feature::ReadingTheme => &mut self.is_reading_theme_enabled,
            Feature::RemixTheme => &mut self.is_remix_theme_enabled,
            Feature::RemoteDebugging => &mut self.is_remote_debugging_enabled,
            Feature::GoogleVoices => &mut self.is_google_voices_enabled,
            Feature::ClaudeVoices => &mut self.is_claude_voices_enabled,
            Feature::ChatgptVoices => &mut self.is_chatgpt_voices_enabled,
            Feature::AudioOutput => &mut self.is_audio_output_enabled,
            Feature::VoicesByLanguage => &mut self.is_voices_by_language_enabled,
        };
        *switch = is_on;
    }

    #[must_use]
    pub(crate) fn needs_dll(&self) -> bool {
        Feature::ALL
            .into_iter()
            .any(|feature| feature.is_in_dll() && self.is_on(feature))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Settings {
    #[serde(deserialize_with = "null_as_default")]
    pub features: Features,
    #[serde(deserialize_with = "null_as_default")]
    pub theming: Theming,
    /// A different build than this one running is recognized as an Edge update.
    pub last_edge_build: Option<String>,
    /// Puts the DLL into an Edge that (re)starts while the panel runs; off, the
    /// panel offers an Inject button instead. On by default, as it always was.
    #[serde(rename = "autoInject")]
    pub is_auto_inject_enabled: bool,
    /// Looks for a newer Edge+ release (`update_watch`) and offers to restart
    /// into it. On by default; off, Edge+ never contacts GitHub.
    #[serde(rename = "autoUpdate")]
    pub is_auto_update_enabled: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            features: Features::default(),
            theming: Theming::default(),
            last_edge_build: None,
            is_auto_inject_enabled: true,
            is_auto_update_enabled: true,
        }
    }
}

/// An explicit null in the file is a missing section, not a failure later.
fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

impl Settings {
    #[must_use]
    pub(crate) fn load() -> Self {
        Self::load_from(&paths::settings())
    }

    /// A missing or unreadable file is the defaults.
    #[must_use]
    pub(crate) fn load_from(path: &Path) -> Self {
        fs::read_to_string(path).map_or_else(|_| Self::default(), |text| Self::parse(&text))
    }

    /// Garbage is the defaults. A leading byte-order mark is skipped, as the
    /// C# panel's File.ReadAllText did: a file saved by a Windows editor or
    /// PowerShell 5 starts with one.
    #[must_use]
    pub(crate) fn parse(text: &str) -> Self {
        json_text::parse(text).unwrap_or_default()
    }

    #[must_use]
    pub(crate) fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub(crate) fn save(&self) -> io::Result<()> {
        self.save_to(&paths::settings())
    }

    pub(crate) fn save_to(&self, path: &Path) -> io::Result<()> {
        paths::write_atomically(path, self.to_json().as_bytes())
    }
}

#[cfg(test)]
mod tests;
