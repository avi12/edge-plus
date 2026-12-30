//! The voices each service offers, as the reader in Edge lists them. Whichever service: one route
//! from what it says of its voices to the reader's table.

pub mod language_code;
pub mod service_voice_id;
mod spoken_words;
mod table_entry;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub(crate) use spoken_words::{
    DESCRIPTION_SEPARATOR, MOST_VOICES, VoiceWords, accent_named_in, capitalized,
    english_of_description, joined_words, kept_words,
};
pub(crate) use table_entry::{TableEntry, ascii_json};

use crate::google::voices::GoogleVoiceId;
use crate::online_voices::Service;
use crate::service_page::asking::ask;
use crate::service_page::failure::ServiceFailure;
use crate::service_page::messages::{ArrivedVoices, PageRequest, PageScript, RequestId};
use crate::service_page::page::ServicePage;
use crate::stop::StopToken;
use language_code::LanguageCode;

/// The English a voice is listed under. Edge restores a pick by this label, so it is the voice's own
/// and does not follow the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub enum EnglishLocale {
    /// Also where a service tells of its voices and names no accent.
    #[default]
    #[serde(rename = "en-US")]
    UnitedStates,
    /// Britain's.
    #[serde(rename = "en-GB")]
    Britain,
    /// Nobody knows which, so the list says just "English".
    #[serde(rename = "en")]
    Unstated,
}

/// Has a voice say a text, and gives its sound. None when it couldn't. Several are asked at a time.
pub type VoiceSample<'sample> = dyn Fn(GoogleVoiceId, &str) -> Option<Vec<f32>> + Sync + 'sample;

/// What the DLL is told of the voices some profile has from a service.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoicesNews {
    /// They are known now, or are others than before.
    Read = 1,
    /// There are none: nobody is signed in to the service.
    SignedOut,
}

impl VoicesNews {
    /// Each of them.
    pub const ALL: [Self; 2] = [Self::Read, Self::SignedOut];
}

/// The voices of a service that says itself which it has. Written down as it is kept in a file: what
/// was said of each voice, and nothing of the account.
pub trait ServiceVoices:
    Clone + Serialize + DeserializeOwned + PartialEq + Send + Sync + 'static
{
    /// Whose they are.
    const SERVICE: Service;
    /// How the service is asked.
    const SCRIPT: &'static PageScript;
    /// Whether the kept list is still shown to a profile whose own can't be read.
    const IS_SHOWN_SIGNED_OUT: bool = false;
    /// The list as the service's script passes it on.
    type Answer: DeserializeOwned + PartialEq;

    /// Reads what the script passed on.
    ///
    /// # Errors
    /// When there is no list in it.
    fn read(answer: Self::Answer) -> Result<Self, ServiceFailure>;

    /// The languages there is a list for, of a service that has one for each.
    fn languages(&self) -> Vec<LanguageCode> {
        Vec::new()
    }

    /// Finds out of the voices' sound what their service doesn't say of them. What the list that was
    /// `kept` knows is not asked for again.
    fn hear(&mut self, _kept: Option<&Self>, _sample: &VoiceSample<'_>) {}

    /// What the reader lists, in any order.
    fn entries(&self) -> Vec<TableEntry>;

    /// The list as [`to_text`](Self::to_text) kept it. None when it can't be read.
    fn from_text(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }

    /// The list as a file keeps it.
    fn to_text(&self) -> Option<String> {
        serde_json::to_string(self).ok()
    }
}

/// Blocks until the voices of the account that is signed in are known, those for `languages` too when
/// the service lists them by language.
///
/// # Errors
/// When they can't be had.
pub fn fetch_voices<List: ServiceVoices>(
    page: &impl ServicePage,
    id: RequestId,
    languages: Vec<LanguageCode>,
    stop: &StopToken,
) -> Result<List, ServiceFailure> {
    let request = PageRequest::for_voices(List::SCRIPT, id, languages);
    let mut answer = None;
    ask(page, request, stop, |news: ArrivedVoices<List::Answer>| {
        answer = news.voices.or(answer.take());
        Ok(())
    })?;
    List::read(answer.ok_or(ServiceFailure::Unreadable)?)
}

/// The reader's table of a service whose voices aren't known: which there are, only the service says.
pub const NO_VOICES: &str = "[]";

/// The reader's table of a service's voices, a JavaScript array in plain ASCII.
pub fn voice_table<List: ServiceVoices>(known: Option<&List>) -> String {
    known.map_or_else(
        || NO_VOICES.to_owned(),
        |list| table_entry::array_of(list.entries()),
    )
}
