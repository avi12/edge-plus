//! Mirrors struct Wire in app/dll/src/core/shared/config.h field for field
//! (`wire_field`). The reserved u32 was once the chosen assistant: written as
//! zero, never read.

use crate::dll::theme_hold;
use crate::dll::wire_field::{self, FIELD_BYTES};
use crate::platform::settings::{Features, Settings};
use crate::platform::shared;

/// A theme id is an extension id, or empty for the default theme.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DllConfig {
    pub is_split_active: bool,
    pub is_theming_active: bool,
    pub is_protocol_handlers_active: bool,
    pub light_id: String,
    pub dark_id: String,
    /// The theme being installed without being worn (`dll::theme_hold`).
    pub hold_id: String,
    pub is_enhanced_find_active: bool,
    pub is_web_ui_follows_theme_active: bool,
    pub is_live_preview_active: bool,
    pub is_cyberpunk_skin_active: bool,
    pub is_reading_theme_active: bool,
    pub is_remix_theme_active: bool,
    pub is_remote_debugging_active: bool,
    pub is_google_voices_active: bool,
    pub is_claude_voices_active: bool,
    pub is_chatgpt_voices_active: bool,
}

impl DllConfig {
    /// `features` as they apply on the current Edge build (a paused feature
    /// off).
    #[must_use]
    pub(crate) fn from_features(settings: &Settings, features: &Features) -> Self {
        Self {
            is_split_active: features.is_native_split_enabled,
            is_theming_active: features.is_theming_enabled,
            is_protocol_handlers_active: features.is_protocol_handlers_enabled,
            light_id: settings.theming.light.clone(),
            dark_id: settings.theming.dark.clone(),
            hold_id: theme_hold::held(),
            is_enhanced_find_active: features.is_enhanced_find_enabled,
            is_web_ui_follows_theme_active: features.is_web_ui_follows_theme_enabled,
            is_live_preview_active: features.is_live_preview_enabled,
            is_cyberpunk_skin_active: features.is_cyberpunk_skin_enabled,
            is_reading_theme_active: features.is_reading_theme_enabled,
            is_remix_theme_active: features.is_remix_theme_enabled,
            is_remote_debugging_active: features.is_remote_debugging_enabled,
            is_google_voices_active: features.is_google_voices_enabled,
            is_claude_voices_active: features.is_claude_voices_enabled,
            is_chatgpt_voices_active: features.is_chatgpt_voices_enabled,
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
pub(crate) const SIZE: usize = CHATGPT_VOICES_ACTIVE_OFFSET + FIELD_BYTES;

/// What config.h asserts at compile time, from its own counts.
pub(crate) const SIZE_CONFIG_H_EXPECTS: usize =
    shared::WIRE_FIELD_COUNT as usize * FIELD_BYTES + shared::WIRE_ID_COUNT as usize * ID_CAPACITY;

/// A field added on one side only fails the build, not Edge.
const _: () = assert!(
    SIZE == SIZE_CONFIG_H_EXPECTS,
    "the wire must match config.h"
);

#[must_use]
pub(crate) fn encode(config: &DllConfig) -> [u8; SIZE] {
    let mut wire = [0_u8; SIZE];
    write_flag(&mut wire, SPLIT_ACTIVE_OFFSET, config.is_split_active);
    write_flag(&mut wire, THEMING_ACTIVE_OFFSET, config.is_theming_active);
    write_flag(
        &mut wire,
        PROTOCOL_HANDLERS_ACTIVE_OFFSET,
        config.is_protocol_handlers_active,
    );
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
    write_flag(
        &mut wire,
        ENHANCED_FIND_ACTIVE_OFFSET,
        config.is_enhanced_find_active,
    );
    write_flag(
        &mut wire,
        WEB_UI_FOLLOWS_THEME_ACTIVE_OFFSET,
        config.is_web_ui_follows_theme_active,
    );
    write_flag(
        &mut wire,
        LIVE_PREVIEW_ACTIVE_OFFSET,
        config.is_live_preview_active,
    );
    write_flag(
        &mut wire,
        CYBERPUNK_SKIN_ACTIVE_OFFSET,
        config.is_cyberpunk_skin_active,
    );
    write_flag(
        &mut wire,
        READING_THEME_ACTIVE_OFFSET,
        config.is_reading_theme_active,
    );
    write_id(
        &mut wire,
        HOLD_LENGTH_OFFSET,
        HOLD_ID_OFFSET,
        &config.hold_id,
    );
    write_flag(
        &mut wire,
        REMIX_THEME_ACTIVE_OFFSET,
        config.is_remix_theme_active,
    );
    write_flag(
        &mut wire,
        REMOTE_DEBUGGING_ACTIVE_OFFSET,
        config.is_remote_debugging_active,
    );
    write_flag(
        &mut wire,
        GOOGLE_VOICES_ACTIVE_OFFSET,
        config.is_google_voices_active,
    );
    write_flag(
        &mut wire,
        CLAUDE_VOICES_ACTIVE_OFFSET,
        config.is_claude_voices_active,
    );
    write_flag(
        &mut wire,
        CHATGPT_VOICES_ACTIVE_OFFSET,
        config.is_chatgpt_voices_active,
    );
    wire
}

fn write_flag(wire: &mut [u8], offset: usize, is_on: bool) {
    wire_field::write(wire, offset, u32::from(is_on));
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

    fn from_settings(settings: &Settings) -> DllConfig {
        DllConfig::from_features(settings, &settings.features)
    }

    fn u32_at(wire: &[u8], offset: usize) -> u32 {
        let mut field = [0_u8; FIELD_BYTES];
        field.copy_from_slice(&wire[offset..offset + FIELD_BYTES]);
        u32::from_le_bytes(field)
    }

    fn config(light_id: &str, is_on: bool) -> DllConfig {
        DllConfig {
            is_split_active: false,
            is_theming_active: is_on,
            is_protocol_handlers_active: is_on,
            light_id: light_id.to_owned(),
            dark_id: String::new(),
            hold_id: String::new(),
            is_enhanced_find_active: is_on,
            is_web_ui_follows_theme_active: is_on,
            is_live_preview_active: is_on,
            is_cyberpunk_skin_active: is_on,
            is_reading_theme_active: is_on,
            is_remix_theme_active: is_on,
            is_remote_debugging_active: is_on,
            is_google_voices_active: is_on,
            is_claude_voices_active: is_on,
            is_chatgpt_voices_active: is_on,
        }
    }

    #[test]
    fn the_wire_is_config_hs_260_bytes() {
        assert_eq!(260, SIZE);
        assert_eq!(
            SIZE_CONFIG_H_EXPECTS, SIZE,
            "the layout matches config.h's own counts"
        );
    }

    #[test]
    fn every_field_lands_at_its_offset() {
        let wire = encode(&config("abc", true));
        assert_eq!(
            164, CYBERPUNK_SKIN_ACTIVE_OFFSET,
            "the Cyberpunk skin at 164"
        );
        assert_eq!(1, u32_at(&wire, 164), "the Cyberpunk skin on");
        assert_eq!(
            168, READING_THEME_ACTIVE_OFFSET,
            "the reading theme switch at 168"
        );
        assert_eq!(1, u32_at(&wire, 168), "reading theme on");
        let defaults = encode(&from_settings(&Settings::default()));
        assert_eq!(0, u32_at(&defaults, 168), "reading mode is off by default");
        assert_eq!(0, u32_at(&wire, 0), "split off at 0");
        assert_eq!(1, u32_at(&wire, 4), "theming on at 4");
        assert_eq!(1, u32_at(&wire, 8), "link handlers on at 8");
        assert_eq!(3, u32_at(&wire, 12), "the light id's length at 12");
        assert_eq!(0, u32_at(&wire, 16), "no dark id at 16");
        assert_eq!(b"abc", &wire[20..23], "the light id at 20");
        assert_eq!(
            0,
            u32_at(&wire, RESERVED_OFFSET),
            "the reserved field is zero"
        );
        assert_eq!(152, ENHANCED_FIND_ACTIVE_OFFSET, "find at 152");
        assert_eq!(156, WEB_UI_FOLLOWS_THEME_ACTIVE_OFFSET, "WebUI at 156");
        assert_eq!(160, LIVE_PREVIEW_ACTIVE_OFFSET, "live preview at 160");
        assert_eq!(1, u32_at(&wire, 152), "find on");
        assert_eq!(1, u32_at(&wire, 156), "WebUI on");
        assert_eq!(1, u32_at(&wire, 160), "live preview on");
    }

    #[test]
    fn the_held_theme_follows_the_reading_theme_switch() {
        let mut held = config("abc", true);
        held.hold_id = "held-id".to_owned();
        let wire = encode(&held);
        assert_eq!(172, HOLD_LENGTH_OFFSET, "the hold after the reading switch");
        assert_eq!(7, u32_at(&wire, HOLD_LENGTH_OFFSET));
        assert_eq!(b"held-id", &wire[HOLD_ID_OFFSET..HOLD_ID_OFFSET + 7]);
        assert_eq!(0, u32_at(&encode(&config("abc", true)), HOLD_LENGTH_OFFSET));
    }

    #[test]
    fn the_chatgpt_voices_switch_ends_the_wire() {
        let wire = encode(&config("abc", true));
        assert_eq!(256, CHATGPT_VOICES_ACTIVE_OFFSET);
        assert_eq!(1, u32_at(&wire, CHATGPT_VOICES_ACTIVE_OFFSET));
        let defaults = encode(&from_settings(&Settings::default()));
        assert_eq!(0, u32_at(&defaults, CHATGPT_VOICES_ACTIVE_OFFSET), "off");
    }

    #[test]
    fn the_claude_voices_switch_follows_the_google_voices_switch() {
        let wire = encode(&config("abc", true));
        assert_eq!(252, CLAUDE_VOICES_ACTIVE_OFFSET);
        assert_eq!(1, u32_at(&wire, CLAUDE_VOICES_ACTIVE_OFFSET));
        let defaults = encode(&from_settings(&Settings::default()));
        assert_eq!(0, u32_at(&defaults, CLAUDE_VOICES_ACTIVE_OFFSET), "off");
    }

    #[test]
    fn the_google_voices_switch_follows_the_debugging_switch() {
        let wire = encode(&config("abc", true));
        assert_eq!(248, GOOGLE_VOICES_ACTIVE_OFFSET);
        assert_eq!(1, u32_at(&wire, GOOGLE_VOICES_ACTIVE_OFFSET));
        let defaults = encode(&from_settings(&Settings::default()));
        assert_eq!(0, u32_at(&defaults, GOOGLE_VOICES_ACTIVE_OFFSET), "off");
    }

    #[test]
    fn the_debugging_switch_follows_the_remix_switch() {
        let wire = encode(&config("abc", true));
        assert_eq!(244, REMOTE_DEBUGGING_ACTIVE_OFFSET);
        assert_eq!(1, u32_at(&wire, REMOTE_DEBUGGING_ACTIVE_OFFSET));
        let defaults = encode(&from_settings(&Settings::default()));
        assert_eq!(0, u32_at(&defaults, REMOTE_DEBUGGING_ACTIVE_OFFSET), "off");
    }

    #[test]
    fn the_remix_switch_follows_the_hold() {
        let wire = encode(&config("abc", true));
        assert_eq!(240, REMIX_THEME_ACTIVE_OFFSET, "the remix switch at 240");
        assert_eq!(1, u32_at(&wire, REMIX_THEME_ACTIVE_OFFSET));
        let defaults = encode(&from_settings(&Settings::default()));
        assert_eq!(0, u32_at(&defaults, REMIX_THEME_ACTIVE_OFFSET), "off");
    }

    const OVERLONG_ID_LETTERS: usize = 100;
    const LIGHT_ID_LENGTH_OFFSET: usize = 12;

    #[test]
    fn an_id_is_cut_to_its_field() {
        let too_long = encode(&config(&"x".repeat(OVERLONG_ID_LETTERS), false));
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
        let from_settings = from_settings(&settings);
        assert!(
            from_settings.is_split_active && !from_settings.is_theming_active,
            "the config follows the switches"
        );
        assert_eq!(
            "dark-id", from_settings.dark_id,
            "the config follows the assignment"
        );
    }
}
