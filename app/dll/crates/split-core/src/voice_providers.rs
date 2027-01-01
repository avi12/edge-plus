//! What Edge+ adds to Edge's own "Voice options" box of Read Aloud. First, whose voices it can speak
//! with, for the "Provider" list above the voices, with a button to connect one that nobody is signed in
//! to, or the account that is: a provider is added here alone. The "Language" field and the "Audio output" list are put there by
//! the same script, with or without the list of providers.

use std::io;

use serde::Serialize;

use crate::online_voices::Service;
use crate::voice_lists::{DESCRIPTION_SEPARATOR, ascii_json};
use account_row::{ACCOUNT_ROW_WORDS, AccountRowWords};
use box_layout::LIST_GROWTH;
use connect_button::{CONNECT_BUTTON, ConnectButton};
use picture::Picture;

mod account_row;
pub mod box_layout;
mod connect_button;
mod logos;
mod picture;

/// Someone whose voices are in Edge's list.
#[derive(Clone, Copy, Debug)]
pub struct VoiceProvider {
    /// Nobody of ours: Edge lists these voices itself, and they are there whatever is switched on.
    service: Option<Service>,
    logo: Picture,
    /// What the box says in place of its voices while nobody is signed in to it. Edge's own are always
    /// there.
    signed_out_hint: Option<&'static str>,
    /// The words of the link under its voices while nobody is signed in to it, of one that has some for a
    /// visitor too.
    add_voices_label: Option<&'static str>,
}

/// Each of them, in the order they are listed.
pub const VOICE_PROVIDERS: [VoiceProvider; 4] = [
    VoiceProvider {
        service: None,
        logo: logos::MICROSOFT,
        signed_out_hint: None,
        add_voices_label: None,
    },
    VoiceProvider {
        service: Some(Service::Google),
        logo: logos::GOOGLE,
        signed_out_hint: Some("Not signed in to Gemini"),
        add_voices_label: Some("Sign in to Google to add more voices"),
    },
    VoiceProvider {
        service: Some(Service::Claude),
        logo: logos::ANTHROPIC,
        signed_out_hint: Some("Not signed in to Claude"),
        add_voices_label: None,
    },
    VoiceProvider {
        service: Some(Service::Chatgpt),
        logo: logos::OPENAI,
        signed_out_hint: Some("Not signed in to ChatGPT"),
        add_voices_label: None,
    },
];

/// Whose voices Edge lists itself.
const EDGES_OWN_NAME: &str = "Microsoft";

/// What the box says while a provider has no voice to pick for any other reason: the service is being
/// asked for them, or didn't answer.
const NO_VOICES_HINT: &str = "No voices yet";

/// The script that puts the lists into the box. Plain ASCII. It is a function of:
///
/// - [`box_literal`];
/// - what to show: `offered`, the names of the services that are switched on (none for no list of
///   providers), `hasEdgesLanguages`, whether Microsoft's voices are listed by language,
///   `edgeVoiceDetails`, what Microsoft says of its voices, by their names in Edge's list, and
///   `outputs`, an [`OutputList`](crate::audio::audio_output::OutputList) or null for no list of them;
/// - who is signed in: `signedOut`, the names of the services that nobody is, `signedIn`, an
///   [`accounts_literal`](crate::account_identity::accounts_literal), and `canConnect`, whether that
///   can be changed from this box;
/// - what it tells the DLL with.
///
/// With none of the three lists to show it takes them out again.
pub const PICKER_SCRIPT: &str = concat!(
    "(...given) => {\nconst makeLanguageField = ",
    include_str!("voice_providers/box/language_field.js"),
    ";\nreturn (",
    include_str!("voice_providers/box/picker.js"),
    ")(makeLanguageField, ...given);\n}"
);

/// What [`PICKER_SCRIPT`] leaves in the box to show another `OutputList` with. It is to be called with
/// one, and does nothing in a box without the lists.
pub const SHOW_OUTPUTS_FUNCTION: &str = "globalThis.edgePlusVoiceProviders?.showOutputs?.";

/// The same with another word on who is signed in.
pub const SHOW_ACCOUNTS_FUNCTION: &str = "globalThis.edgePlusVoiceProviders?.showAccounts?.";

/// The same with what Microsoft says of its voices: the words for their rows, by the voices' names.
pub const SHOW_EDGE_VOICE_DETAILS_FUNCTION: &str =
    "globalThis.edgePlusVoiceProviders?.showEdgeVoiceDetails?.";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProviderBox {
    growth: i32,
    /// The rules for all that the script puts into the box.
    styles: &'static str,
    /// Between the parts of a voice's row.
    separator: &'static str,
    providers: Vec<ListedProvider>,
    connect_button: ConnectButton,
    account_row: AccountRowWords,
    no_voices_hint: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListedProvider {
    name: &'static str,
    is_edges_own: bool,
    /// Whether a language is chosen before the voice. Edge's own have a switch for that.
    has_language_list: bool,
    logo: Picture,
    signed_out_hint: Option<&'static str>,
    add_voices_label: Option<&'static str>,
    /// What ends the names of its voices; none for Edge's own.
    tag: Option<&'static str>,
}

impl From<VoiceProvider> for ListedProvider {
    fn from(provider: VoiceProvider) -> Self {
        Self {
            name: provider.service.map_or(EDGES_OWN_NAME, Service::name),
            tag: provider.service.map(Service::name_tag),
            is_edges_own: provider.service.is_none(),
            has_language_list: provider.service.is_some_and(Service::has_language_list),
            logo: provider.logo,
            signed_out_hint: provider.signed_out_hint,
            add_voices_label: provider.add_voices_label,
        }
    }
}

/// What [`PICKER_SCRIPT`] has to know of the providers, as a JavaScript value.
///
/// # Errors
/// None that can happen: all of it is text.
pub fn box_literal() -> io::Result<String> {
    let listed = ProviderBox {
        growth: LIST_GROWTH,
        styles: include_str!("voice_providers/box/box.css"),
        separator: DESCRIPTION_SEPARATOR,
        providers: VOICE_PROVIDERS.map(ListedProvider::from).into(),
        connect_button: CONNECT_BUTTON,
        account_row: ACCOUNT_ROW_WORDS,
        no_voices_hint: NO_VOICES_HINT,
    };
    ascii_json(&listed).ok_or_else(|| io::Error::other("the providers can't be written"))
}

#[cfg(test)]
mod tests;
