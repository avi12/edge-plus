//! Mirrors struct Wire in app/dll/src/core/shared/config.h field for field
//! (`wire_field`). The reserved u32 was once the chosen assistant: written as
//! zero, never read.

use crate::dll::theme_hold;
use crate::dll::wire_field::{self, FIELD_BYTES};
use crate::platform::settings::{Feature, Features, Settings};
use crate::platform::shared;

/// A theme id is an extension id, or empty for the default theme.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DllConfig {
    /// As they apply on the current Edge build (a paused feature off).
    pub features: Features,
    pub light_id: String,
    pub dark_id: String,
    /// The theme being installed without being worn (`dll::theme_hold`).
    pub hold_id: String,
}

impl DllConfig {
    #[must_use]
    pub(crate) fn from_features(settings: &Settings, features: &Features) -> Self {
        Self {
            features: *features,
            light_id: settings.theming.light.clone(),
            dark_id: settings.theming.dark.clone(),
            hold_id: theme_hold::held(),
        }
    }
}

const ID_CAPACITY: usize = shared::WIRE_ID_CAPACITY as usize;

pub(crate) const SPLIT_ACTIVE_OFFSET: usize = 0;
pub(crate) const THEMING_ACTIVE_OFFSET: usize = SPLIT_ACTIVE_OFFSET + FIELD_BYTES;
pub(crate) const PROTOCOL_HANDLERS_ACTIVE_OFFSET: usize = THEMING_ACTIVE_OFFSET + FIELD_BYTES;
pub(crate) const LIGHT_LENGTH_OFFSET: usize = PROTOCOL_HANDLERS_ACTIVE_OFFSET + FIELD_BYTES;
pub(crate) const DARK_LENGTH_OFFSET: usize = LIGHT_LENGTH_OFFSET + FIELD_BYTES;
pub(crate) const LIGHT_ID_OFFSET: usize = DARK_LENGTH_OFFSET + FIELD_BYTES;
pub(crate) const DARK_ID_OFFSET: usize = LIGHT_ID_OFFSET + ID_CAPACITY;
pub(crate) const RESERVED_OFFSET: usize = DARK_ID_OFFSET + ID_CAPACITY;
pub(crate) const ENHANCED_FIND_ACTIVE_OFFSET: usize = RESERVED_OFFSET + FIELD_BYTES;
pub(crate) const WEB_UI_FOLLOWS_THEME_ACTIVE_OFFSET: usize =
    ENHANCED_FIND_ACTIVE_OFFSET + FIELD_BYTES;
pub(crate) const LIVE_PREVIEW_ACTIVE_OFFSET: usize =
    WEB_UI_FOLLOWS_THEME_ACTIVE_OFFSET + FIELD_BYTES;
pub(crate) const CYBERPUNK_SKIN_ACTIVE_OFFSET: usize = LIVE_PREVIEW_ACTIVE_OFFSET + FIELD_BYTES;
pub(crate) const READING_THEME_ACTIVE_OFFSET: usize = CYBERPUNK_SKIN_ACTIVE_OFFSET + FIELD_BYTES;
pub(crate) const HOLD_LENGTH_OFFSET: usize = READING_THEME_ACTIVE_OFFSET + FIELD_BYTES;
pub(crate) const HOLD_ID_OFFSET: usize = HOLD_LENGTH_OFFSET + FIELD_BYTES;
/// Appended after the hold, so a file written before it still loads as off.
pub(crate) const REMIX_THEME_ACTIVE_OFFSET: usize = HOLD_ID_OFFSET + ID_CAPACITY;
pub(crate) const REMOTE_DEBUGGING_ACTIVE_OFFSET: usize = REMIX_THEME_ACTIVE_OFFSET + FIELD_BYTES;
pub(crate) const GOOGLE_VOICES_ACTIVE_OFFSET: usize = REMOTE_DEBUGGING_ACTIVE_OFFSET + FIELD_BYTES;
pub(crate) const CLAUDE_VOICES_ACTIVE_OFFSET: usize = GOOGLE_VOICES_ACTIVE_OFFSET + FIELD_BYTES;
pub(crate) const CHATGPT_VOICES_ACTIVE_OFFSET: usize = CLAUDE_VOICES_ACTIVE_OFFSET + FIELD_BYTES;
pub(crate) const AUDIO_OUTPUT_ACTIVE_OFFSET: usize = CHATGPT_VOICES_ACTIVE_OFFSET + FIELD_BYTES;
pub(crate) const VOICES_BY_LANGUAGE_ACTIVE_OFFSET: usize = AUDIO_OUTPUT_ACTIVE_OFFSET + FIELD_BYTES;
pub(crate) const SIZE: usize = VOICES_BY_LANGUAGE_ACTIVE_OFFSET + FIELD_BYTES;

/// What config.h asserts at compile time, from its own counts.
pub(crate) const SIZE_CONFIG_H_EXPECTS: usize =
    shared::WIRE_FIELD_COUNT as usize * FIELD_BYTES + shared::WIRE_ID_COUNT as usize * ID_CAPACITY;

/// A field added on one side only fails the build, not Edge.
const _: () = assert!(
    SIZE == SIZE_CONFIG_H_EXPECTS,
    "the wire must match config.h"
);

/// Where a feature's switch goes; None for a feature that does not go through the
/// DLL.
const fn switch_offset(feature: Feature) -> Option<usize> {
    match feature {
        Feature::NativeSplit => Some(SPLIT_ACTIVE_OFFSET),
        Feature::Theming => Some(THEMING_ACTIVE_OFFSET),
        Feature::ProtocolHandlers => Some(PROTOCOL_HANDLERS_ACTIVE_OFFSET),
        Feature::EnhancedFind => Some(ENHANCED_FIND_ACTIVE_OFFSET),
        Feature::WebUiFollowsTheme => Some(WEB_UI_FOLLOWS_THEME_ACTIVE_OFFSET),
        Feature::LivePreview => Some(LIVE_PREVIEW_ACTIVE_OFFSET),
        Feature::CyberpunkSkin => Some(CYBERPUNK_SKIN_ACTIVE_OFFSET),
        Feature::ReadingTheme => Some(READING_THEME_ACTIVE_OFFSET),
        Feature::RemixTheme => Some(REMIX_THEME_ACTIVE_OFFSET),
        Feature::RemoteDebugging => Some(REMOTE_DEBUGGING_ACTIVE_OFFSET),
        Feature::GoogleVoices => Some(GOOGLE_VOICES_ACTIVE_OFFSET),
        Feature::ClaudeVoices => Some(CLAUDE_VOICES_ACTIVE_OFFSET),
        Feature::ChatgptVoices => Some(CHATGPT_VOICES_ACTIVE_OFFSET),
        Feature::AudioOutput => Some(AUDIO_OUTPUT_ACTIVE_OFFSET),
        Feature::VoicesByLanguage => Some(VOICES_BY_LANGUAGE_ACTIVE_OFFSET),
        Feature::QuietDevMode => None,
    }
}

#[must_use]
pub(crate) fn encode(config: &DllConfig) -> [u8; SIZE] {
    let mut wire = [0_u8; SIZE];
    for feature in Feature::ALL {
        if let Some(offset) = switch_offset(feature) {
            wire_field::write(&mut wire, offset, u32::from(config.features.is_on(feature)));
        }
    }
    write_id(
        &mut wire,
        LIGHT_LENGTH_OFFSET,
        LIGHT_ID_OFFSET,
        &config.light_id,
    );
    write_id(
        &mut wire,
        DARK_LENGTH_OFFSET,
        DARK_ID_OFFSET,
        &config.dark_id,
    );
    write_id(
        &mut wire,
        HOLD_LENGTH_OFFSET,
        HOLD_ID_OFFSET,
        &config.hold_id,
    );
    wire
}

/// An id longer than its field is cut to it, never spilling into the next.
fn write_id(wire: &mut [u8], length_offset: usize, id_offset: usize, id: &str) {
    let bytes = id.as_bytes();
    let length = bytes.len().min(ID_CAPACITY);
    let Ok(length_field) = u32::try_from(length) else {
        return;
    };
    wire_field::write(wire, length_offset, length_field);
    if let (Some(field), Some(source)) = (
        wire.get_mut(id_offset..id_offset + length),
        bytes.get(..length),
    ) {
        field.copy_from_slice(source);
    }
}

#[cfg(test)]
mod tests {
    use crate::dll::config_wire::*;
    use crate::platform::settings::ColorMode;

    fn u32_at(wire: &[u8], offset: usize) -> u32 {
        let mut field = [0_u8; FIELD_BYTES];
        field.copy_from_slice(&wire[offset..offset + FIELD_BYTES]);
        u32::from_le_bytes(field)
    }

    fn config(light_id: &str, features: Features) -> DllConfig {
        DllConfig {
            features,
            light_id: light_id.to_owned(),
            dark_id: String::new(),
            hold_id: String::new(),
        }
    }

    fn only(feature: Feature) -> Features {
        let mut features = Features::none();
        features.set(feature, true);
        features
    }

    #[test]
    fn the_wire_is_config_hs_268_bytes() {
        assert_eq!(268, SIZE);
        assert_eq!(
            SIZE_CONFIG_H_EXPECTS, SIZE,
            "the layout matches config.h's own counts"
        );
    }

    /// Written out, not read from the code under test: the DLL reads each
    /// switch at exactly this place.
    const SWITCH_OFFSETS: [(Feature, usize); 15] = [
        (Feature::NativeSplit, 0),
        (Feature::Theming, 4),
        (Feature::ProtocolHandlers, 8),
        (Feature::EnhancedFind, 152),
        (Feature::WebUiFollowsTheme, 156),
        (Feature::LivePreview, 160),
        (Feature::CyberpunkSkin, 164),
        (Feature::ReadingTheme, 168),
        (Feature::RemixTheme, 240),
        (Feature::RemoteDebugging, 244),
        (Feature::GoogleVoices, 248),
        (Feature::ClaudeVoices, 252),
        (Feature::ChatgptVoices, 256),
        (Feature::AudioOutput, 260),
        (Feature::VoicesByLanguage, 264),
    ];

    #[test]
    fn each_switch_writes_its_own_field_and_no_other() {
        for (feature, offset) in SWITCH_OFFSETS {
            let mut expected = [0_u8; SIZE];
            expected[offset] = 1;
            assert_eq!(expected, encode(&config("", only(feature))), "{feature:?}");
        }
    }

    #[test]
    fn the_quiet_dev_mode_switch_stays_off_the_wire() {
        let wire = encode(&config("", only(Feature::QuietDevMode)));
        assert_eq!([0_u8; SIZE], wire);
    }

    #[test]
    fn each_id_lands_at_its_field() {
        let mut ids = config("abc", Features::none());
        ids.dark_id = "dark-id".to_owned();
        ids.hold_id = "held-id".to_owned();
        let wire = encode(&ids);
        assert_eq!(3, u32_at(&wire, 12), "the light id's length at 12");
        assert_eq!(7, u32_at(&wire, 16), "the dark id's length at 16");
        assert_eq!(b"abc", &wire[20..23], "the light id at 20");
        assert_eq!(b"dark-id", &wire[84..91], "the dark id at 84");
        assert_eq!(0, u32_at(&wire, 148), "the reserved field is zero");
        assert_eq!(7, u32_at(&wire, 172), "the held id's length at 172");
        assert_eq!(b"held-id", &wire[176..183], "the held id at 176");
    }

    const OVERLONG_ID_LETTERS: usize = 100;
    const LIGHT_ID_LENGTH_OFFSET: usize = 12;

    #[test]
    fn an_id_is_cut_to_its_field() {
        let too_long = encode(&config(&"x".repeat(OVERLONG_ID_LETTERS), Features::none()));
        assert_eq!(
            shared::WIRE_ID_CAPACITY,
            u32_at(&too_long, LIGHT_ID_LENGTH_OFFSET)
        );
        assert_eq!(
            0, too_long[DARK_ID_OFFSET],
            "a cut id does not spill into the next"
        );
    }

    #[test]
    fn the_config_follows_the_settings() {
        let mut settings = Settings::default();
        settings.theming.assign(ColorMode::Dark, "dark-id");
        let from_settings = DllConfig::from_features(&settings, &settings.features);
        assert_eq!(
            settings.features, from_settings.features,
            "the config follows the switches"
        );
        assert_eq!(
            "dark-id", from_settings.dark_id,
            "the config follows the assignment"
        );
    }
}
