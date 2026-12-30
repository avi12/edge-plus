//! Whose voices Read Aloud can speak with, for the "Provider" list above the voices in Edge's own
//! "Voice options" box, with the buttons for the account they speak through. A provider is added here
//! alone. The "Audio output" list below the voices is put there by the same script.

use std::io;

use serde::Serialize;

use crate::online_voices::Service;
use crate::voice_lists::{DESCRIPTION_SEPARATOR, ascii_json};
use account_buttons::{ACCOUNT_BUTTONS, AccountButton};
use box_layout::LIST_GROWTH;
use picture::Picture;

mod account_buttons;
pub mod box_layout;
mod logos;
mod picture;

/// Someone whose voices are in Edge's list.
#[derive(Clone, Copy, Debug)]
pub struct VoiceProvider {
    /// Nobody of ours: Edge lists these voices itself, and they are there whatever is switched on.
    service: Option<Service>,
    logo: Picture,
    /// What the box says while the provider has no voice to pick: its voices are read from the
    /// service when the box is first needed, and for a signed-in account only.
    empty_hint: Option<&'static str>,
}

/// Each of them, in the order they are listed.
pub const VOICE_PROVIDERS: [VoiceProvider; 4] = [
    VoiceProvider {
        service: None,
        logo: logos::MICROSOFT,
        empty_hint: None,
    },
    VoiceProvider {
        service: Some(Service::Google),
        logo: logos::GOOGLE,
        empty_hint: Some("Sign in to Gemini for its voices"),
    },
    VoiceProvider {
        service: Some(Service::Claude),
        logo: logos::ANTHROPIC,
        empty_hint: Some("Sign in to Claude for its voices"),
    },
    VoiceProvider {
        service: Some(Service::Chatgpt),
        logo: logos::OPENAI,
        empty_hint: Some("Sign in to ChatGPT for its voices"),
    },
];

/// Whose voices Edge lists itself.
const EDGES_OWN_NAME: &str = "Microsoft";

/// What the box says while the provider has no voice to pick because its account is disconnected.
const DISCONNECTED_HINT: &str = "Disconnected";

/// The script that puts the lists into the box: a function of [`box_literal`], the names of the
/// services that are switched on, which of their accounts are disconnected and whether that can be
/// changed in this box, what it tells the DLL with, what Microsoft says of its voices, by their names
/// in Edge's list, and an [`OutputList`](crate::audio::audio_output::OutputList), or null for no list
/// of them. With no service it takes the lists out again. Plain ASCII.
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProviderBox {
    growth: i32,
    /// The rules for all that the script puts into the box.
    styles: &'static str,
    /// Between the parts of a voice's row.
    separator: &'static str,
    providers: Vec<ListedProvider>,
    account_buttons: [AccountButton; ACCOUNT_BUTTONS.len()],
    disconnected_hint: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListedProvider {
    name: &'static str,
    is_edges_own: bool,
    /// Whether its voices speak through the user's sign-in.
    uses_account: bool,
    /// Whether a language is chosen before the voice.
    has_language_list: bool,
    logo: Picture,
    empty_hint: Option<&'static str>,
    /// What ends the names of its voices; none for Edge's own.
    tag: Option<&'static str>,
}

impl From<VoiceProvider> for ListedProvider {
    fn from(provider: VoiceProvider) -> Self {
        Self {
            name: provider.service.map_or(EDGES_OWN_NAME, Service::name),
            tag: provider.service.map(Service::name_tag),
            is_edges_own: provider.service.is_none(),
            uses_account: provider.service.is_some_and(Service::uses_account),
            has_language_list: provider.service.is_some_and(Service::has_language_list),
            logo: provider.logo,
            empty_hint: provider.empty_hint,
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
        account_buttons: ACCOUNT_BUTTONS,
        disconnected_hint: DISCONNECTED_HINT,
    };
    ascii_json(&listed).ok_or_else(|| io::Error::other("the providers can't be written"))
}

#[cfg(test)]
mod tests;
