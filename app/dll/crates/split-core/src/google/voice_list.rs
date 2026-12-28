//! Gemini's own list of voices, the only source of Google's: no voice is written here.
//!
//! It is the list Gemini Live's own picker shows, and nothing is added to it: a voice Google no
//! longer names goes. It needs a signed-in page, changes its order from one answer to the next, and
//! states no accent. A voice is listed under the English it names, American otherwise, and reads
//! whatever language the text is in, as the service does.

use serde::{Deserialize, Serialize};

use super::PAGE_SCRIPT;
use super::voice_reply::read_voices;
use super::voices::{Gender, GoogleVoiceId};
use crate::online_voices::Service;
use crate::service_page::failure::ServiceFailure;
use crate::service_page::messages::PageScript;
use crate::voice_lists::language_code::LanguageCode;
use crate::voice_lists::{EnglishLocale, MOST_VOICES, ServiceVoices, TableEntry, gender_of_word};

#[cfg(test)]
mod tests;

/// The most entries that are kept, of every language together.
const MOST_ENTRIES: usize = 4 * MOST_VOICES;

/// How the server would write the English of Britain. Whatever else it names is listed under the
/// American locale: Read Aloud lists a voice behind one of Microsoft's of the same locale.
const BRITISH_LANGUAGE: &str = "en-GB";

/// One voice as the server returned it for one language, and as the file keeps it.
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
    /// The language it was listed for, as the server returned it.
    pub language: Option<String>,
}

impl ServerVoice {
    /// None in a word unknown here, or when the server said none.
    fn sounds_like(&self) -> Option<Gender> {
        gender_of_word(self.gender.as_deref())
    }

    /// What the list says of the voice: the server's description, or its word for the gender where
    /// it sent none.
    fn listed_words(&self) -> Option<String> {
        self.description
            .clone()
            .or_else(|| self.gender.as_deref().map(capitalized))
    }

    fn is_same_entry(&self, other: &Self) -> bool {
        let is_same_voice = self
            .server_id
            .as_str()
            .eq_ignore_ascii_case(other.server_id.as_str());
        is_same_voice && self.language == other.language
    }

    fn english(&self) -> EnglishLocale {
        let language = self.language.as_deref().unwrap_or_default();
        if language.eq_ignore_ascii_case(BRITISH_LANGUAGE) {
            return EnglishLocale::Britain;
        }
        EnglishLocale::default()
    }
}

fn capitalized(word: &str) -> String {
    let mut characters = word.chars();
    let first = characters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(characters).collect()
}

/// The voices the server has returned, each once for every language it was listed for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct GoogleVoices {
    voices: Vec<ServerVoice>,
}

impl GoogleVoices {
    fn has(&self, voice: &ServerVoice) -> bool {
        self.voices.iter().any(|kept| kept.is_same_entry(voice))
    }
}

impl ServiceVoices for GoogleVoices {
    const SERVICE: Service = Service::Google;
    const SCRIPT: &'static PageScript = &PAGE_SCRIPT;
    /// The catalogue is the same for everybody, and speaking with a voice needs no account.
    const IS_SHOWN_SIGNED_OUT: bool = true;
    /// The rows of Gemini's reply that hold the answers.
    type Answer = String;

    fn read(reply: String) -> Result<Self, ServiceFailure> {
        let mut list = Self::default();
        for voice in read_voices(&reply)? {
            if list.voices.len() < MOST_ENTRIES && !list.has(&voice) {
                list.voices.push(voice);
            }
        }
        Ok(list)
    }

    fn languages(&self) -> Vec<LanguageCode> {
        let mut languages = Vec::new();
        for tag in self
            .voices
            .iter()
            .filter_map(|voice| voice.language.as_deref())
        {
            if let Some(language) = LanguageCode::of_tag(tag)
                && !languages.contains(&language)
            {
                languages.push(language);
            }
        }
        languages
    }

    /// By name, so that the order stays when the server's changes. None until a list was read.
    fn entries(known: Option<&Self>) -> Vec<TableEntry> {
        let mut voices: Vec<&ServerVoice> = known.iter().flat_map(|known| &known.voices).collect();
        voices.sort_by_key(|voice| (&voice.name, &voice.language));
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
        .with_description(voice.listed_words())
        .with_gender(voice.sounds_like())
        .with_languages(voice.english(), true)
        .with_stated_language(voice.language.clone())
    }
}
