//! Gemini's own list of voices, the only source of Google's: no voice is written here.
//!
//! The list needs a signed-in page, leaves voices out (ten or eleven of thirteen) and changes its
//! order. So each new list takes over what was kept: a voice once seen stays until the switch goes
//! off, which deletes the file. It states no accent and no languages. A voice is listed under the
//! English it names, American otherwise, and reads whatever language the text is in, as the service
//! does.

use serde::{Deserialize, Serialize};

use super::PAGE_SCRIPT;
use super::voice_reply::read_voices;
use super::voices::{Gender, GoogleVoiceId};
use crate::online_voices::Service;
use crate::service_page::failure::ServiceFailure;
use crate::service_page::messages::PageScript;
use crate::voice_lists::{EnglishLocale, MOST_VOICES, ServiceVoices, SpokenGender, TableEntry};

#[cfg(test)]
mod tests;

/// How the server would write the English of Britain. Whatever else it names is listed under the
/// American locale: Read Aloud lists a voice behind one of Microsoft's of the same locale.
const BRITISH_LANGUAGE: &str = "en-GB";

/// One voice as the server returned it, and as the file keeps it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ServerVoice {
    /// The id the service knows the voice by (`E22`, `capella`, ...).
    pub server_id: GoogleVoiceId,
    /// What Gemini shows.
    pub name: String,
    /// What the server says of the voice, if anything.
    pub description: Option<String>,
    /// The server's word for the gender, if it says one.
    pub gender: Option<String>,
    /// The language tag the server returned, usually `en`.
    pub language: Option<String>,
}

impl ServerVoice {
    /// None in a word unknown here, or when the server said none.
    fn sounds_like(&self) -> Option<Gender> {
        SpokenGender::from_word(self.gender.as_deref()).map(Gender::from)
    }

    fn is_called(&self, server_id: &str) -> bool {
        self.server_id.as_str().eq_ignore_ascii_case(server_id)
    }

    fn english(&self) -> EnglishLocale {
        let language = self.language.as_deref().unwrap_or_default();
        if language.eq_ignore_ascii_case(BRITISH_LANGUAGE) {
            return EnglishLocale::Britain;
        }
        EnglishLocale::default()
    }
}

/// The voices the server has returned.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct GoogleVoices {
    voices: Vec<ServerVoice>,
}

impl GoogleVoices {
    fn has(&self, server_id: &str) -> bool {
        self.voices.iter().any(|voice| voice.is_called(server_id))
    }
}

impl ServiceVoices for GoogleVoices {
    const SERVICE: Service = Service::Google;
    const SCRIPT: &'static PageScript = &PAGE_SCRIPT;
    /// The catalogue is the same for everybody, and speaking with a voice needs no account.
    const IS_SHOWN_SIGNED_OUT: bool = true;
    /// The row of Gemini's reply that holds the answer.
    type Answer = String;

    fn read(reply: String) -> Result<Self, ServiceFailure> {
        let mut list = Self::default();
        for voice in read_voices(&reply)? {
            if list.voices.len() < MOST_VOICES && !list.has(voice.server_id.as_str()) {
                list.voices.push(voice);
            }
        }
        Ok(list)
    }

    fn with_kept(mut self, kept: &Self) -> Self {
        for voice in &kept.voices {
            if self.voices.len() < MOST_VOICES && !self.has(voice.server_id.as_str()) {
                self.voices.push(voice.clone());
            }
        }
        self
    }

    /// By name, so that the order stays when the server's changes. None until a list was read.
    fn entries(known: Option<&Self>) -> Vec<TableEntry> {
        let mut voices: Vec<&ServerVoice> = known.iter().flat_map(|known| &known.voices).collect();
        voices.sort_by(|left, right| left.name.cmp(&right.name));
        voices.into_iter().map(TableEntry::from).collect()
    }
}

impl From<&ServerVoice> for TableEntry {
    fn from(voice: &ServerVoice) -> Self {
        Self::new(
            Service::Google,
            voice.server_id.as_str(),
            voice.name.clone(),
        )
        .with_description(voice.description.clone())
        .with_gender(voice.sounds_like())
        .with_languages(voice.english(), true)
    }
}
