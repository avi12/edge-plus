//! What the DLL says about the Edge it loaded into. Mirrors struct Wire in
//! app/dll/src/core/shared/status.h field for field (`wire_field`).
//!
//! On a build offsets.h is not pinned to, the DLL looks for the code it hooks by
//! signature and reports whether it could (and which features that leaves); the
//! panel pauses a feature only on that word, not on the version number.

use std::fs;
use std::io;

use crate::dll::wire_field::{self, FIELD_BYTES};
use crate::edge::version::file_version::FileVersion;
use crate::platform::settings::Feature;
use crate::platform::{paths, shared};

const WIRE_BYTES: usize = shared::STATUS_FIELD_COUNT as usize * FIELD_BYTES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// The build offsets.h is pinned to.
    Pinned,
    /// Another build; the hooks were found by signature.
    Resolved,
    /// Another build; nothing was safe to hook, so the DLL left.
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DllStatus {
    pub mode: Mode,
    pub build: FileVersion,
    /// The `FEATURE_BIT_*` of every feature that can run in that build.
    pub available_features: u32,
    pub resolved_entries: u32,
    pub total_entries: u32,
}

/// The status file's fields, in the order the DLL writes them.
#[derive(Clone, Copy)]
enum Field {
    Mode,
    Major,
    Minor,
    Build,
    Patch,
    AvailableFeatures,
    ResolvedEntries,
    TotalEntries,
}

impl DllStatus {
    /// None for a file of the wrong size or a mode this panel does not know.
    #[must_use]
    pub(crate) fn decode(bytes: &[u8]) -> Option<Self> {
        let is_wrong_size = bytes.len() != WIRE_BYTES;
        if is_wrong_size {
            return None;
        }
        let field = |name: Field| wire_field::read(bytes, name as usize);
        let mode = match field(Field::Mode)? {
            shared::STATUS_MODE_PINNED => Mode::Pinned,
            shared::STATUS_MODE_RESOLVED => Mode::Resolved,
            shared::STATUS_MODE_REFUSED => Mode::Refused,
            _ => return None,
        };
        let part = |name: Field| u16::try_from(field(name)?).ok();
        Some(Self {
            mode,
            build: FileVersion::new(
                part(Field::Major)?,
                part(Field::Minor)?,
                part(Field::Build)?,
                part(Field::Patch)?,
            ),
            available_features: field(Field::AvailableFeatures)?,
            resolved_entries: field(Field::ResolvedEntries)?,
            total_entries: field(Field::TotalEntries)?,
        })
    }
}

/// The bit the DLL gives a feature (`signature_table.h`); None for a feature that
/// does not go through the DLL.
#[must_use]
pub(crate) fn feature_bit(feature: Feature) -> Option<u32> {
    match feature {
        Feature::NativeSplit => Some(shared::FEATURE_BIT_SPLIT),
        Feature::Theming => Some(shared::FEATURE_BIT_THEMING),
        Feature::ProtocolHandlers => Some(shared::FEATURE_BIT_PROTOCOL_HANDLERS),
        Feature::EnhancedFind => Some(shared::FEATURE_BIT_ENHANCED_FIND),
        Feature::WebUiFollowsTheme => Some(shared::FEATURE_BIT_WEB_UI_FOLLOWS_THEME),
        Feature::LivePreview => Some(shared::FEATURE_BIT_LIVE_PREVIEW),
        Feature::CyberpunkSkin => Some(shared::FEATURE_BIT_CYBERPUNK_SKIN),
        Feature::ReadingTheme => Some(shared::FEATURE_BIT_READING_THEME),
        Feature::RemixTheme => Some(shared::FEATURE_BIT_REMIX_THEME),
        Feature::RemoteDebugging => Some(shared::FEATURE_BIT_REMOTE_DEBUGGING),
        Feature::GoogleVoices => Some(shared::FEATURE_BIT_GOOGLE_VOICES),
        Feature::ClaudeVoices => Some(shared::FEATURE_BIT_CLAUDE_VOICES),
        Feature::ChatgptVoices => Some(shared::FEATURE_BIT_CHATGPT_VOICES),
        Feature::AudioOutput => Some(shared::FEATURE_BIT_AUDIO_OUTPUT),
        Feature::VoicesByLanguage => Some(shared::FEATURE_BIT_VOICE_PROVIDERS),
        Feature::QuietDevMode => None,
    }
}

fn status_file() -> std::path::PathBuf {
    paths::under_local_app_data(shared::STATUS_FILE_RELATIVE_PATH)
}

/// The DLL's last word; None while no DLL has reported on this machine.
#[must_use]
pub(crate) fn read() -> Option<DllStatus> {
    DllStatus::decode(&fs::read(status_file()).ok()?)
}

/// A word from a DLL that is no longer the one carried is not worth keeping:
/// the next one may place what the last could not.
pub(crate) fn forget() -> io::Result<()> {
    match fs::remove_file(status_file()) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use crate::dll::dll_status::*;

    const MAJOR: u16 = 157;
    const BUILD: u16 = 4400;
    const PATCH: u16 = 12;
    const RESOLVED_ENTRIES: u32 = 280;
    const REFUSED_ENTRIES: u32 = 10;
    const TOTAL_ENTRIES: u32 = 284;

    const UNKNOWN_MODE: u32 = 9;
    fn wire(fields: [u32; 8]) -> Vec<u8> {
        fields
            .iter()
            .flat_map(|field| field.to_le_bytes())
            .collect()
    }

    #[test]
    fn a_resolved_build_names_its_features() {
        let bytes = wire([
            shared::STATUS_MODE_RESOLVED,
            u32::from(MAJOR),
            0,
            u32::from(BUILD),
            u32::from(PATCH),
            shared::FEATURE_BIT_SPLIT | shared::FEATURE_BIT_THEMING,
            RESOLVED_ENTRIES,
            TOTAL_ENTRIES,
        ]);
        let status = DllStatus::decode(&bytes).expect("decodes");
        assert_eq!(Mode::Resolved, status.mode);
        assert_eq!(FileVersion::new(MAJOR, 0, BUILD, PATCH), status.build);
        assert_eq!(
            shared::FEATURE_BIT_SPLIT | shared::FEATURE_BIT_THEMING,
            status.available_features
        );
        assert_eq!(None, feature_bit(Feature::QuietDevMode));
        assert_eq!(
            (RESOLVED_ENTRIES, TOTAL_ENTRIES),
            (status.resolved_entries, status.total_entries)
        );
    }

    #[test]
    fn a_refusal_decodes_and_nothing_else_does() {
        let refused = wire([
            shared::STATUS_MODE_REFUSED,
            u32::from(MAJOR),
            0,
            u32::from(BUILD),
            u32::from(PATCH),
            0,
            REFUSED_ENTRIES,
            TOTAL_ENTRIES,
        ]);
        assert_eq!(
            Mode::Refused,
            DllStatus::decode(&refused).expect("decodes").mode
        );
        assert_eq!(None, DllStatus::decode(&refused[..refused.len() - 1]));
        assert_eq!(
            None,
            DllStatus::decode(&wire([
                UNKNOWN_MODE,
                u32::from(MAJOR),
                0,
                u32::from(BUILD),
                u32::from(PATCH),
                0,
                0,
                0
            ]))
        );
        assert_eq!(
            None,
            DllStatus::decode(&wire([
                0,
                99_999,
                0,
                u32::from(BUILD),
                u32::from(PATCH),
                0,
                0,
                0
            ])),
            "a version part past 16 bits is not a build"
        );
    }

    #[test]
    fn every_dll_feature_has_a_distinct_bit() {
        let bits: Vec<u32> = Feature::ALL.into_iter().filter_map(feature_bit).collect();
        assert_eq!(15, bits.len());
        for (i_bit, bit) in bits.iter().enumerate() {
            assert!(bit.is_power_of_two());
            assert!(!bits[..i_bit].contains(bit));
        }
    }
}
