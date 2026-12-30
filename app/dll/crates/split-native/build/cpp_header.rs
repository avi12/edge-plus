//! Writes the C++ side of the boundary: the values and functions `src/boundary` shares with the
//! DLL's C++, so that they are listed once.

use std::fmt::Debug;
use std::io;
use std::mem::offset_of;

use split_core::online_voices::Service;
use split_core::service_network::boundary::{
    Cookies, HttpMethod, HttpRequestView, NetworkCalls, NetworkEventKind, NetworkEventView,
    NetworkFailure, SocketRequestView,
};
use split_core::service_network::site::Site;
use split_core::speech::speaker_parts::SpeakerParts;
use split_core::speech::utterance::{SpeechEvent, SpeechReport, UtteranceView};
use split_core::voice_lists::VoicesNews;
use split_core::voice_providers::box_layout::VoiceBoxLists;
use split_core::voice_providers::{
    PICKER_SCRIPT, SHOW_ACCOUNTS_FUNCTION, SHOW_EDGE_VOICE_DETAILS_FUNCTION, SHOW_OUTPUTS_FUNCTION,
    box_literal,
};

mod fixed_text;
use fixed_text::{
    COOKIES_COMMENT, EVENT_KIND_COMMENT, FORMAT_AGAIN, FUNCTIONS, MARK_PREFIXES_OPENING,
    NETWORK_FAILURE_COMMENT, NETWORK_TYPES, OPENING, PROVIDER_BOX_COMMENT, REQUEST_TYPES,
    SERVICE_NAMES_OPENING, SITE_COMMENT, SITE_OF_SERVICE_OPENING, SITE_ORIGINS_OPENING,
    SITE_SIGN_INS_OPENING, SITE_SWITCH_ACCOUNT_OPENING, SPEAKER_CALLBACKS, SPEAKER_TYPES,
    VOICE_BOX_TYPES, VOICES_FILES_OPENING, VOICES_NEWS_COMMENT,
};

/// The header's text.
///
/// # Errors
/// When the providers can't be written as JSON.
pub(crate) fn header() -> io::Result<String> {
    let mut header = OPENING.to_owned();
    header += &enumeration("Service", &named(Service::ALL, |service| service as i32));
    header += "// In the order their voices are listed.\n";
    header += &list_of("kServices", "Service", Service::ALL);
    header += "// Those whose voices speak through the user's sign-in; the others need none.\n";
    let account_services = Service::ALL
        .into_iter()
        .filter(|service| service.uses_account());
    header += &list_of("kServicesWithAccount", "Service", account_services);
    header += &text_function(
        SERVICE_NAMES_OPENING,
        "Service",
        Service::ALL,
        Service::name,
    );
    header += &text_function(
        MARK_PREFIXES_OPENING,
        "Service",
        Service::ALL,
        Service::mark_prefix,
    );
    let voices_file = |service: Service| format!("L\"{}\"", service.voices_file_name());
    header += &switch_function(
        VOICES_FILES_OPENING,
        "Service",
        Service::ALL,
        voices_file,
        "L\"\"",
    );
    header += &provider_box()?;
    header += &enumeration(
        "SpeechEvent",
        &named(SpeechEvent::ALL, |event| event as i32),
    );
    header += VOICES_NEWS_COMMENT;
    header += &enumeration("VoicesNews", &named(VoicesNews::ALL, |news| news as i32));
    header += SITE_COMMENT;
    let none = [("None".to_owned(), 0)];
    header += &enumeration(
        "Site",
        &[none.as_slice(), &named(Site::ALL, |site| site as i32)].concat(),
    );
    header.push('\n');
    header += &text_function(SITE_ORIGINS_OPENING, "Site", Site::ALL, Site::origin);
    header += &text_function(
        SITE_SIGN_INS_OPENING,
        "Site",
        Site::ALL,
        Site::sign_in_address,
    );
    header += &text_function(
        SITE_SWITCH_ACCOUNT_OPENING,
        "Site",
        Site::ALL,
        Site::switch_account_address,
    );
    header += FORMAT_AGAIN;
    let site_of = |service: Service| format!("Site::k{:?}", service.site());
    header += &switch_function(
        SITE_OF_SERVICE_OPENING,
        "Service",
        Service::ALL,
        site_of,
        "Site::kNone",
    );
    header += &network_types();
    header += SPEAKER_TYPES;
    header += SPEAKER_CALLBACKS;
    header += VOICE_BOX_TYPES;
    header += &layout_checks();
    header += FUNCTIONS;
    Ok(header)
}

/// What Edge's network code is asked, and what it tells.
fn network_types() -> String {
    let methods = named(HttpMethod::ALL, |method| method as i32);
    let cookies = named(Cookies::ALL, |cookies| cookies as i32);
    let kinds = named(NetworkEventKind::ALL, |kind| kind as i32);
    let failures = named(NetworkFailure::ALL, |failure| failure as i32);
    [
        &enumeration("HttpMethod", &methods),
        COOKIES_COMMENT,
        &enumeration("Cookies", &cookies),
        REQUEST_TYPES,
        EVENT_KIND_COMMENT,
        &enumeration("NetworkEventKind", &kinds),
        NETWORK_FAILURE_COMMENT,
        &enumeration("NetworkFailure", &failures),
        NETWORK_TYPES,
    ]
    .concat()
}

/// These values of the enum `kind`, as the C++ array `name`.
fn list_of<Value: Debug>(
    name: &str,
    kind: &str,
    values: impl IntoIterator<Item = Value>,
) -> String {
    let values: Vec<_> = values
        .into_iter()
        .map(|value| format!("{kind}::k{value:?}"))
        .collect();
    format!(
        "// clang-format off: a list a line.\n\
         inline constexpr std::array {name} = {{{}}};\n\
         // clang-format on\n\n",
        values.join(", ")
    )
}

/// The function `opening` starts, which gives a text for each value of the enum `kind`.
fn text_function<Value: Copy + Debug, const COUNT: usize>(
    opening: &str,
    kind: &str,
    values: [Value; COUNT],
    text: impl Fn(Value) -> &'static str,
) -> String {
    let literal = |value| format!("\"{}\"", text(value));
    switch_function(opening, kind, values, literal, "\"\"")
}

/// The function `opening` starts, up to its `switch`: for each value of the enum `kind` it returns the
/// C++ expression `returned` gives, and else `fallback`.
fn switch_function<Value: Copy + Debug, const COUNT: usize>(
    opening: &str,
    kind: &str,
    values: [Value; COUNT],
    returned: impl Fn(Value) -> String,
    fallback: &str,
) -> String {
    let cases = values.map(|value| {
        format!(
            "    case {kind}::k{value:?}:\n      return {};\n",
            returned(value)
        )
    });
    format!(
        "{opening}{}  }}\n  return {fallback};\n}}\n\n",
        cases.concat()
    )
}

fn provider_box() -> io::Result<String> {
    Ok(format!(
        "{PROVIDER_BOX_COMMENT}// clang-format off: a page's own script.\n\
         inline constexpr std::string_view kVoiceProviderBox = R\"js({})js\";\n\
         inline constexpr std::string_view kProviderPickerScript = R\"js({})js\";\n\
         inline constexpr std::string_view kShowOutputsFunction = \"{SHOW_OUTPUTS_FUNCTION}\";\n\
         inline constexpr std::string_view kShowAccountsFunction = \"{SHOW_ACCOUNTS_FUNCTION}\";\n\
         inline constexpr std::string_view kShowEdgeVoiceDetailsFunction = \"{SHOW_EDGE_VOICE_DETAILS_FUNCTION}\";\n\
         // clang-format on\n\n",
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
        ("network", offset_of!(SpeakerParts, network)),
        ("voicesListener", offset_of!(SpeakerParts, voices_listener)),
        ("voicesContext", offset_of!(SpeakerParts, voices_context)),
        (
            "edgeVoicesListener",
            offset_of!(SpeakerParts, edge_voices_listener),
        ),
        (
            "edgeVoicesContext",
            offset_of!(SpeakerParts, edge_voices_context),
        ),
        (
            "outputsListener",
            offset_of!(SpeakerParts, outputs_listener),
        ),
        ("outputsContext", offset_of!(SpeakerParts, outputs_context)),
        ("edgeVersion", offset_of!(SpeakerParts, edge_version)),
        (
            "edgeVersionLength",
            offset_of!(SpeakerParts, edge_version_length),
        ),
        ("dataFolder", offset_of!(SpeakerParts, data_folder)),
        (
            "dataFolderLength",
            offset_of!(SpeakerParts, data_folder_length),
        ),
    ];
    let lists = [
        ("hasOutputList", offset_of!(VoiceBoxLists, has_output_list)),
        (
            "hasEdgesLanguages",
            offset_of!(VoiceBoxLists, has_edges_languages),
        ),
    ];
    let checks = [
        layout_check("SpeechReport", &report, size_of::<SpeechReport>()),
        layout_check("UtteranceView", &utterance, size_of::<UtteranceView>()),
        layout_check("SpeakerParts", &parts, size_of::<SpeakerParts>()),
        layout_check("VoiceBoxLists", &lists, size_of::<VoiceBoxLists>()),
    ];
    format!(
        "// Where Rust has each field, and the size of the whole.\n\
         // clang-format off: a struct a line.\n{}{}// clang-format on\n",
        checks.concat(),
        network_layout_checks()
    )
}

fn network_layout_checks() -> String {
    let request = [
        ("site", offset_of!(HttpRequestView, site)),
        ("profile", offset_of!(HttpRequestView, profile)),
        ("id", offset_of!(HttpRequestView, id)),
        ("method", offset_of!(HttpRequestView, method)),
        ("cookies", offset_of!(HttpRequestView, cookies)),
        ("address", offset_of!(HttpRequestView, address)),
        ("addressLength", offset_of!(HttpRequestView, address_length)),
        ("headers", offset_of!(HttpRequestView, headers)),
        ("headersLength", offset_of!(HttpRequestView, headers_length)),
        ("body", offset_of!(HttpRequestView, body)),
        ("bodyLength", offset_of!(HttpRequestView, body_length)),
    ];
    let socket = [
        ("site", offset_of!(SocketRequestView, site)),
        ("profile", offset_of!(SocketRequestView, profile)),
        ("id", offset_of!(SocketRequestView, id)),
        ("address", offset_of!(SocketRequestView, address)),
        (
            "addressLength",
            offset_of!(SocketRequestView, address_length),
        ),
    ];
    let calls = [
        ("context", offset_of!(NetworkCalls, context)),
        ("load", offset_of!(NetworkCalls, load)),
        ("connect", offset_of!(NetworkCalls, connect)),
        ("sendText", offset_of!(NetworkCalls, send_text)),
        (
            "askLastOrganization",
            offset_of!(NetworkCalls, ask_last_organization),
        ),
        ("cancel", offset_of!(NetworkCalls, cancel)),
    ];
    let event = [
        ("id", offset_of!(NetworkEventView, id)),
        ("kind", offset_of!(NetworkEventView, kind)),
        ("status", offset_of!(NetworkEventView, status)),
        ("bytes", offset_of!(NetworkEventView, bytes)),
        ("length", offset_of!(NetworkEventView, length)),
    ];
    [
        layout_check("HttpRequestView", &request, size_of::<HttpRequestView>()),
        layout_check("SocketRequestView", &socket, size_of::<SocketRequestView>()),
        layout_check("NetworkCalls", &calls, size_of::<NetworkCalls>()),
        layout_check("NetworkEvent", &event, size_of::<NetworkEventView>()),
    ]
    .concat()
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
