//! Writes the C++ side of the boundary: the values and functions `src/boundary` shares with the
//! DLL's C++, so that they are listed once.

use std::fmt::{Debug, Write};
use std::io;
use std::mem::offset_of;

use split_core::online_voices::Service;
use split_core::service_page::script_request::{
    PageNeed, ScriptAnswer, ScriptOutcome, ScriptRequest, Site,
};
use split_core::speech::speaker_parts::SpeakerParts;
use split_core::speech::utterance::{SpeechEvent, SpeechReport, UtteranceView};
use split_core::voice_providers::{BOX_GROWTH, PICKER_SCRIPT, box_literal};

mod fixed_text;
use fixed_text::{
    FUNCTIONS, MARK_PREFIXES_OPENING, OPENING, PAGE_NEED_COMMENT, PROVIDER_BOX_COMMENT,
    SCRIPT_OUTCOME_COMMENT, SCRIPT_TYPES, SERVICE_NAMES_END, SERVICE_NAMES_OPENING, SITE_COMMENT,
    SITE_TYPES_END, SPEAKER_CALLBACKS, SPEAKER_TYPES, VOICES_FILES_OPENING,
};

/// The header's text.
///
/// # Errors
/// When the providers can't be written as JSON.
pub(crate) fn header() -> io::Result<String> {
    let mut header = OPENING.to_owned();
    header += &enumeration("Service", &named(Service::ALL, |service| service as i32));
    header += &service_names();
    header += &mark_prefixes();
    header += &voices_files();
    header += &provider_box()?;
    header += &enumeration(
        "SpeechEvent",
        &named(SpeechEvent::ALL, |event| event as i32),
    );
    header += SITE_COMMENT;
    let none = [("None".to_owned(), 0)];
    header += &enumeration(
        "Site",
        &[none.as_slice(), &named(Site::ALL, |site| site as i32)].concat(),
    );
    // Writing to a string can't fail.
    let _written = write!(
        header,
        "\n// clang-format off: a list a line.\n\
         inline constexpr std::array kSites = {{{}}};\n// clang-format on\n",
        Site::ALL.map(|site| format!("Site::k{site:?}")).join(", ")
    );
    header += SITE_TYPES_END;
    header += &site_addresses();
    header += PAGE_NEED_COMMENT;
    header += &enumeration("PageNeed", &named(PageNeed::ALL, |need| need as i32));
    header += SCRIPT_OUTCOME_COMMENT;
    header += &enumeration(
        "ScriptOutcome",
        &named(ScriptOutcome::ALL, |outcome| outcome as i32),
    );
    header += SCRIPT_TYPES;
    header += SPEAKER_TYPES;
    header += SPEAKER_CALLBACKS;
    header += &layout_checks();
    header += FUNCTIONS;
    Ok(header)
}

fn service_names() -> String {
    let cases = Service::ALL.map(|service| {
        format!(
            "    case Service::k{service:?}:\n      return \"{}\";\n",
            service.name()
        )
    });
    let services = Service::ALL.map(|service| format!("Service::k{service:?}"));
    format!(
        "// In the order their voices are listed.\n\
         // clang-format off: a list a line.\n\
         inline constexpr std::array kServices = {{{}}};\n\
         // clang-format on\n\n\
         {SERVICE_NAMES_OPENING}{}{SERVICE_NAMES_END}",
        services.join(", "),
        cases.concat()
    )
}

/// What a marked text carries in front of the voice's id.
fn mark_prefixes() -> String {
    let cases = Service::ALL.map(|service| {
        format!(
            "    case Service::k{service:?}:\n      return \"{}\";\n",
            service.mark_prefix()
        )
    });
    format!(
        "{MARK_PREFIXES_OPENING}{}{SERVICE_NAMES_END}",
        cases.concat()
    )
}

/// Which file keeps the voices a service said it has.
fn voices_files() -> String {
    let cases = Service::ALL.map(|service| {
        format!(
            "    case Service::k{service:?}:\n      return L\"{}\";\n",
            service.voices_file_name().unwrap_or_default()
        )
    });
    format!(
        "{VOICES_FILES_OPENING}{}  }}\n  return L\"\";\n}}\n\n",
        cases.concat()
    )
}

/// Where each site's pages are from and which of them is opened.
fn site_addresses() -> String {
    let origins = Site::ALL.map(|site| {
        format!(
            "    case Site::k{site:?}:\n      return \"{}\";\n",
            site.origin()
        )
    });
    let addresses = Site::ALL.map(|site| {
        format!(
            "    case Site::k{site:?}:\n      return \"{}\";\n",
            site.page_address()
        )
    });
    let sites = Service::ALL.map(|service| {
        format!(
            "    case Service::k{service:?}:\n      return Site::k{:?};\n",
            service.site()
        )
    });
    format!(
        "// Where a page of the site is from, as location.origin says.\n\
         [[nodiscard]] constexpr std::string_view SiteOrigin(Site site) {{\n  switch (site) {{\n{}{SERVICE_NAMES_END}\
         // The page of the site that is opened: a small text file, not its app.\n\
         [[nodiscard]] constexpr std::string_view SitePageAddress(Site site) {{\n  switch (site) {{\n{}{SERVICE_NAMES_END}\
         // The site whose page a service is asked through: Google's only for its list of voices.\n\
         [[nodiscard]] constexpr Site SiteOf(Service service) {{\n  switch (service) {{\n{}  }}\n  return Site::kNone;\n}}\n",
        origins.concat(),
        addresses.concat(),
        sites.concat()
    )
}

fn provider_box() -> io::Result<String> {
    Ok(format!(
        "{PROVIDER_BOX_COMMENT}// clang-format off: a page's own script.\n\
         inline constexpr int kVoiceProvidersGrowth = {BOX_GROWTH};\n\
         inline constexpr std::string_view kVoiceProviderBox = R\"js({})js\";\n\
         inline constexpr std::string_view kProviderPickerScript = R\"js({})js\";\n// clang-format on\n\n",
        box_literal()?,
        PICKER_SCRIPT.trim_end(),
    ))
}

fn named<Value: Copy + Debug, const COUNT: usize>(
    values: [Value; COUNT],
    number: impl Fn(Value) -> i32,
) -> [(String, i32); COUNT] {
    values.map(|value| (format!("{value:?}"), number(value)))
}

fn enumeration(name: &str, variants: &[(String, i32)]) -> String {
    let variants: Vec<String> = variants
        .iter()
        .map(|(variant, number)| format!("  k{variant} = {number}"))
        .collect();
    format!(
        "enum class {name} : int32_t {{\n{}\n}};\n",
        variants.join(",\n")
    )
}

/// Compiled into the DLL, they fail when a struct is laid out in another way than Rust's.
fn layout_checks() -> String {
    let report = [
        ("utteranceId", offset_of!(SpeechReport, utterance)),
        ("event", offset_of!(SpeechReport, event)),
        ("charIndex", offset_of!(SpeechReport, text_index)),
        ("length", offset_of!(SpeechReport, text_length)),
    ];
    let utterance = [
        ("text", offset_of!(UtteranceView, text)),
        ("textLength", offset_of!(UtteranceView, text_length)),
        ("service", offset_of!(UtteranceView, service)),
        ("voice", offset_of!(UtteranceView, voice)),
        ("voiceLength", offset_of!(UtteranceView, voice_length)),
        ("utteranceId", offset_of!(UtteranceView, utterance)),
        ("rate", offset_of!(UtteranceView, rate)),
        ("volume", offset_of!(UtteranceView, volume)),
        ("profile", offset_of!(UtteranceView, profile)),
    ];
    let parts = [
        ("listener", offset_of!(SpeakerParts, listener)),
        ("context", offset_of!(SpeakerParts, context)),
        ("askPage", offset_of!(SpeakerParts, ask_page)),
        ("pages", offset_of!(SpeakerParts, pages)),
        ("voicesListener", offset_of!(SpeakerParts, voices_listener)),
        ("voicesContext", offset_of!(SpeakerParts, voices_context)),
        ("dataFolder", offset_of!(SpeakerParts, data_folder)),
        (
            "dataFolderLength",
            offset_of!(SpeakerParts, data_folder_length),
        ),
    ];
    let request = [
        ("site", offset_of!(ScriptRequest, site)),
        ("profile", offset_of!(ScriptRequest, profile)),
        ("id", offset_of!(ScriptRequest, id)),
        ("script", offset_of!(ScriptRequest, script)),
        ("scriptLength", offset_of!(ScriptRequest, script_length)),
        ("need", offset_of!(ScriptRequest, need)),
    ];
    let answer = [
        ("id", offset_of!(ScriptAnswer, id)),
        ("outcome", offset_of!(ScriptAnswer, outcome)),
        ("text", offset_of!(ScriptAnswer, text)),
        ("textLength", offset_of!(ScriptAnswer, text_length)),
    ];
    let checks = [
        layout_check("SpeechReport", &report, size_of::<SpeechReport>()),
        layout_check("UtteranceView", &utterance, size_of::<UtteranceView>()),
        layout_check("SpeakerParts", &parts, size_of::<SpeakerParts>()),
        layout_check("ScriptRequest", &request, size_of::<ScriptRequest>()),
        layout_check("ScriptAnswer", &answer, size_of::<ScriptAnswer>()),
    ];
    format!(
        "// Where Rust has each field, and the size of the whole.\n\
         // clang-format off: a struct a line.\n{}// clang-format on\n",
        checks.concat()
    )
}

fn layout_check(name: &str, fields: &[(&str, usize)], size: usize) -> String {
    let in_rust: Vec<String> = fields
        .iter()
        .map(|(_, offset)| offset)
        .chain([&size])
        .map(|place| format!("size_t{{{place}}}"))
        .collect();
    let in_cpp: Vec<String> = fields
        .iter()
        .map(|(field, _)| format!("offsetof({name}, {field}), "))
        .collect();
    format!(
        "inline constexpr std::array k{name}InRust = {{{}}};\n\
         static_assert(k{name}InRust == std::array{{{}sizeof({name})}});\n",
        in_rust.join(", "),
        in_cpp.concat()
    )
}
