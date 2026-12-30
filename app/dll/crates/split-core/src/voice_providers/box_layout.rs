//! What stands in a voice box that Edge+ added its lists to, and how much higher the box is for it.

use serde::Deserialize;

use crate::online_voices::Service;

/// How much higher the box gets for each of the lists: its title, itself and the gaps, in CSS pixels.
pub(super) const LIST_GROWTH: i32 = 64;

/// How much lower the box is with nothing on the line under the voices: that line and the gap above
/// it, in CSS pixels. It has Edge's link to more voices for Edge's own ones, and the
/// [`CONNECT_BUTTON`](super::connect_button::CONNECT_BUTTON) for a provider nobody is signed in to.
const LINE_HEIGHT: i32 = 27;

/// The lists that a box has whatever services are on. Both sides of the boundary know its layout.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoiceBoxLists {
    /// One of the playback devices.
    pub has_output_list: bool,
    /// One of the languages of Edge's own voices.
    pub has_edges_languages: bool,
}

/// What a box shows besides the voices.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is there or not, whatever the others are"
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoxLayout {
    pub(super) has_provider_list: bool,
    pub(super) has_language_list: bool,
    pub(super) has_output_list: bool,
    /// Whether there is anything on the line under the voices.
    pub(super) is_line_shown: bool,
}

impl BoxLayout {
    /// What a box is likely to show before its script tells: it opens on the voice in use, which is
    /// the one last picked if its service is among the `offered`.
    pub fn likely(kept: Option<Service>, offered: &[Service], lists: VoiceBoxLists) -> Self {
        let in_use = kept.filter(|service| offered.contains(service));
        Self {
            has_provider_list: !offered.is_empty(),
            has_language_list: in_use.map_or(lists.has_edges_languages, Service::has_language_list),
            has_output_list: lists.has_output_list,
            is_line_shown: in_use.is_none(),
        }
    }

    /// How much higher than Edge makes it the box is, in CSS pixels.
    pub fn growth(self) -> i32 {
        let list_count = i32::from(self.has_provider_list)
            + i32::from(self.has_language_list)
            + i32::from(self.has_output_list);
        let of_lists = list_count * LIST_GROWTH;
        if self.is_line_shown {
            of_lists
        } else {
            of_lists - LINE_HEIGHT
        }
    }
}

/// What the script in a box tells of it, each time that changes.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToldLayout {
    /// What the DLL calls the box.
    pub box_name: String,
    /// What it shows now.
    #[serde(flatten)]
    pub layout: BoxLayout,
}

impl ToldLayout {
    /// None when `text` tells of no box.
    pub fn from_text(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVERYBODY: [Service; 3] = Service::ALL;
    const NO_LISTS: VoiceBoxLists = VoiceBoxLists {
        has_output_list: false,
        has_edges_languages: false,
    };
    const OUTPUTS: VoiceBoxLists = VoiceBoxLists {
        has_output_list: true,
        ..NO_LISTS
    };
    const EDGES_LANGUAGES: VoiceBoxLists = VoiceBoxLists {
        has_edges_languages: true,
        ..NO_LISTS
    };

    #[test]
    fn a_box_grows_by_its_lists_and_shrinks_by_an_empty_line() {
        let growth = |has_language_list, has_output_list, is_line_shown| {
            BoxLayout {
                has_provider_list: true,
                has_language_list,
                has_output_list,
                is_line_shown,
            }
            .growth()
        };
        assert_eq!(growth(false, false, true), LIST_GROWTH);
        assert_eq!(growth(false, true, true), 2 * LIST_GROWTH);
        assert_eq!(growth(true, true, true), 3 * LIST_GROWTH);
        assert_eq!(growth(false, true, false), 2 * LIST_GROWTH - LINE_HEIGHT);
    }

    #[test]
    fn a_box_is_likely_to_open_on_the_voice_last_picked() {
        let is_line_shown =
            |kept, offered: &[Service]| BoxLayout::likely(kept, offered, OUTPUTS).is_line_shown;
        // Edge's own voices have a link there, and a voice in use has somebody signed in.
        assert!(is_line_shown(None, &EVERYBODY));
        assert!(!is_line_shown(Some(Service::Claude), &EVERYBODY));
        // Edge reads with a voice of its own once the service is off.
        assert!(is_line_shown(Some(Service::Google), &[Service::Claude]));
    }

    #[test]
    fn only_a_box_with_a_voice_picked_by_language_is_likely_to_have_languages() {
        let likely = |kept, lists| BoxLayout::likely(kept, &EVERYBODY, lists).has_language_list;
        for lists in [NO_LISTS, EDGES_LANGUAGES] {
            assert!(likely(Some(Service::Claude), lists));
            assert!(!likely(Some(Service::Chatgpt), lists));
        }
        assert!(!likely(None, NO_LISTS));
        assert!(likely(None, EDGES_LANGUAGES));
    }

    #[test]
    fn each_list_is_there_without_a_service_too() {
        let growth = |lists| BoxLayout::likely(None, &[], lists).growth();
        assert_eq!(growth(NO_LISTS), 0, "the box is Edge's own");
        assert_eq!(growth(OUTPUTS), LIST_GROWTH);
        assert_eq!(growth(EDGES_LANGUAGES), LIST_GROWTH);
        // Edge reads with a voice of its own once the service is off.
        let kept = BoxLayout::likely(Some(Service::Chatgpt), &[], EDGES_LANGUAGES);
        assert_eq!(kept.growth(), LIST_GROWTH);
    }

    #[test]
    fn a_layout_is_read_with_the_name_of_its_box() {
        let told = r#"{"boxName":"42","hasProviderList":false,"hasLanguageList":true,"hasOutputList":true,"isLineShown":false}"#;
        let layout = BoxLayout {
            has_provider_list: false,
            has_language_list: true,
            has_output_list: true,
            is_line_shown: false,
        };
        let expected = ToldLayout {
            box_name: "42".to_owned(),
            layout,
        };
        assert_eq!(ToldLayout::from_text(told), Some(expected));
        for text in ["", "42", r#"{"boxName":"42"}"#] {
            assert_eq!(ToldLayout::from_text(text), None, "{text}");
        }
    }
}
