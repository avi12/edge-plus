//! Which features use each offsets.h entry: the banner and name rules, and the DLL's
//! feature bits. What each feature's own code reaches is `usage.rs`'s.

use regex::Regex;

use crate::error::{Error, Result};

/// A banner title prefix, a name pattern or a source path prefix, and its features.
pub(crate) struct FeatureRule {
    pub(crate) matches: &'static str,
    pub(crate) features: &'static [&'static str],
}

const fn rule(matches: &'static str, features: &'static [&'static str]) -> FeatureRule {
    FeatureRule { matches, features }
}

const SPLIT: &[&str] = &["Split"];
const CYBERPUNK_SKIN: &[&str] = &["CyberpunkSkin"];
const FOLLOWS_THEME: &[&str] = &["WebUiFollowsTheme", "RemixTheme"];
const ENHANCED_FIND: &[&str] = &["EnhancedFind"];
/// Claude's and `ChatGPT`'s voices use all that Google's do.
/// So do the voice box's lists, whose script tells the DLL everything the same way.
const ONLINE_VOICES: &[&str] = &[
    "GoogleVoices",
    "ClaudeVoices",
    "ChatgptVoices",
    "VoiceProviders",
    "AudioOutput",
];
/// The services of these are asked through Edge's own network code.
const SERVICE_NETWORK: &[&str] = &["GoogleVoices", "ClaudeVoices", "ChatgptVoices"];
/// The voices work without it.
const SIGN_IN_NOTICE: &[&str] = &["SignInNotice"];
/// The list of playback devices is in the box.
const VOICE_PROVIDERS: &[&str] = &["VoiceProviders", "AudioOutput"];
const AUDIO_OUTPUT: &[&str] = &["AudioOutput"];

/// The banner of offsets.h an entry sits under -> the features that use it. A banner
/// not listed here is shared by every feature (the safe default).
const SECTION_FEATURES: &[FeatureRule] = &[
    rule("function RVAs", SPLIT),
    rule("pane construction", SPLIT),
    rule("tab wiring", SPLIT),
    rule("the feed pipeline", SPLIT),
    rule("native split data-model grow", SPLIT),
    rule("the split's 3-dot menu", SPLIT),
    rule("collapse", SPLIT),
    rule("per-pane hover controls", SPLIT),
    rule("the drag grip", SPLIT),
    rule("closing one pane", SPLIT),
    rule("the dividers between panes", SPLIT),
    rule("2-pane-only CHECK sites", SPLIT),
    rule("a split's tabs in the tab list", SPLIT),
    rule("theming", &["Theming"]),
    rule("reading mode's page theme", &["ReadingTheme"]),
    rule("WebUI pages follow the theme", FOLLOWS_THEME),
    rule("Create a remix's Appearance script", &["RemixTheme"]),
    rule("web protocol handlers", &["ProtocolHandlers"]),
    rule("remote debugging prompt", &["RemoteDebugging"]),
    rule("the browser assistant's toolbar button", ENHANCED_FIND),
    rule(
        "running a script in a page, and reading a tab",
        ENHANCED_FIND,
    ),
    rule("live tab hover preview", &["LivePreview"]),
    rule("asking a service", SERVICE_NETWORK),
    rule("a toast about a sign-in", SIGN_IN_NOTICE),
    rule("online voices in Read Aloud", ONLINE_VOICES),
    rule("the voice box of Read Aloud", VOICE_PROVIDERS),
    rule("what Edge's own voices are heard from", AUDIO_OUTPUT),
];

/// Names that belong to one feature whatever banner they sit under: the Cyberpunk
/// skin's tab outline, tab and omnibox frames and fonts.
const NAME_FEATURES: &[FeatureRule] = &[rule(
    "^(EdgeTabStyleViews_|SkPath_|SkRRect_|Canvas_DrawRoundRect|Tab_IsActive|EdgeTab_IsActive|TabStrip_GetStrokeThickness|LocationBarView_|BubbleBorder_|Font_|FontList_|Label_SetFontList)",
    CYBERPUNK_SKIN,
)];

/// The DLL's source files that belong to one feature (paths under app/dll/src, a
/// folder ending in /). Usage adds to the banner rules above, never takes away: an
/// entry a feature's code reaches (directly, or through edge/api's helpers) carries
/// that feature, so the feature stands down when the entry is missing. Files not
/// listed (edge/api/, edge/detours/, hooks.h, core/) are shared.
pub(crate) const FILE_FEATURES: &[FeatureRule] = &[
    rule("split/", SPLIT),
    rule("layout/", SPLIT),
    rule("chrome/pane/", SPLIT),
    rule("chrome/tabs/tabdrag.h", SPLIT),
    rule("chrome/tabs/drag/", SPLIT),
    rule("chrome/tabs/tabrows.h", SPLIT),
    rule("chrome/tabs/rows/", SPLIT),
    rule("chrome/tabs/tab_views.h", SPLIT),
    rule("chrome/tabs/tab_shape.h", CYBERPUNK_SKIN),
    rule("chrome/tabs/tab_frame.h", CYBERPUNK_SKIN),
    rule("chrome/tabs/tab_font.h", CYBERPUNK_SKIN),
    rule("chrome/toolbar/", CYBERPUNK_SKIN),
    rule("chrome/menu/", CYBERPUNK_SKIN),
    rule("chrome/tabs/live_preview.h", &["LivePreview"]),
    rule("theme/skin/cyberpunk_skin.h", CYBERPUNK_SKIN),
    rule("theme/skin/skin_tone.h", CYBERPUNK_SKIN),
    rule("theme/theme.h", &["Theming"]),
    rule("theme/theme_notice.h", &["Theming"]),
    rule("permissions/protocol_handlers.h", &["ProtocolHandlers"]),
    rule("permissions/remote_debugging.h", &["RemoteDebugging"]),
    rule("theme/follow/theme_follow.h", FOLLOWS_THEME),
    rule("theme/follow/followed_pages.h", FOLLOWS_THEME),
    rule("theme/remix/", &["RemixTheme"]),
    rule("theme/reading/", &["ReadingTheme"]),
    rule("find/", ENHANCED_FIND),
    rule("assistant/", ENHANCED_FIND),
    rule("voices/edge/network/", SERVICE_NETWORK),
    rule("voices/edge/providers/", VOICE_PROVIDERS),
    rule("voices/edge/sign_in/account_page.h", VOICE_PROVIDERS),
    rule("voices/edge/sign_in/sign_in_notice.h", SIGN_IN_NOTICE),
    rule("voices/edge/output/", AUDIO_OUTPUT),
    rule("voices/", ONLINE_VOICES),
];

const FEATURE_BIT_PATTERN: &str = r"kFeatureBit(\w+)\s*=\s*(\d+);";

/// The DLL's Feature enum, `{name: bit}` in the order the header declares them.
pub(crate) struct FeatureBits {
    bits: Vec<(String, u32)>,
    name_rules: Vec<(Regex, &'static [&'static str])>,
}

impl FeatureBits {
    /// Read from the header that owns the numbers.
    pub(crate) fn read(header_text: &str, header_name: &str) -> Result<Self> {
        let bits: Vec<(String, u32)> = Regex::new(FEATURE_BIT_PATTERN)?
            .captures_iter(header_text)
            .filter_map(|found| {
                Some((
                    found.get(1)?.as_str().to_owned(),
                    found.get(2)?.as_str().parse().ok()?,
                ))
            })
            .collect();
        if bits.is_empty() {
            return Err(Error::new(format!(
                "no kFeatureBit constants in {header_name}"
            )));
        }
        let name_rules = NAME_FEATURES
            .iter()
            .map(|rule| Ok((Regex::new(rule.matches)?, rule.features)))
            .collect::<Result<_>>()?;
        Ok(Self { bits, name_rules })
    }

    /// The bit of one feature (0 when the header has no such feature).
    pub(crate) fn bit(&self, feature: &str) -> u32 {
        self.bits
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(feature))
            .map_or(0, |(_, bit)| *bit)
    }

    /// The bits of several features.
    pub(crate) fn sum(&self, features: &[&str]) -> u32 {
        features
            .iter()
            .map(|feature| self.bit(feature))
            .fold(0, |sum, bit| sum | bit)
    }

    /// The features an entry's name (without `[index]`) or banner give it; every
    /// feature when neither rule names it.
    pub(crate) fn entry_features(&self, base_name: &str, section: Option<&str>) -> u32 {
        let by_name = self
            .name_rules
            .iter()
            .find(|(pattern, _)| pattern.is_match(base_name))
            .map(|(_, features)| *features);
        let by_section = || {
            let section = section.filter(|section| !section.is_empty())?;
            SECTION_FEATURES
                .iter()
                .find(|rule| section.starts_with(rule.matches))
                .map(|rule| rule.features)
        };
        match by_name.or_else(by_section) {
            Some(features) => self.sum(features),
            None => self.bits.iter().fold(0, |sum, (_, bit)| sum + bit),
        }
    }
}
