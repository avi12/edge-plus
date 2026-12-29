//! Gemini's own list of voices, the only source of Google's: no voice is written here.
//!
//! Every voice Google has is asked for: Gemini Live's own picker leaves out two for each language.
//! Nothing is added to the answer, and a voice Google no longer names goes. It needs a signed-in page
//! and changes its order from one answer to the next. English is asked for as America's, where Google
//! names the accent of a voice that has another: that is the English a voice is listed under. Of some voices it says nothing at all; those it has say a
//! text once, and their sound tells ([`english_of_speech`]). A voice reads whatever language the text
//! is in, as the service does.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::PAGE_SCRIPT;
use super::voice_reply::read_voices;
use super::voices::{Gender, GoogleVoiceId};
use crate::online_voices::Service;
use crate::service_page::failure::ServiceFailure;
use crate::service_page::messages::PageScript;
use crate::speech::accent::{ACCENT_TEXT, english_of_speech};
use crate::voice_lists::language_code::LanguageCode;
use crate::voice_lists::{
    EnglishLocale, MOST_VOICES, ServiceVoices, TableEntry, VoiceSample, english_of_description,
    gender_of_word,
};

#[cfg(test)]
mod tests;

/// The most entries that are kept, of every language together.
const MOST_ENTRIES: usize = 4 * MOST_VOICES;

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
    /// The language it was listed for.
    pub language: Option<LanguageCode>,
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

    fn names_accent(&self) -> bool {
        english_of_description(self.description.as_deref()).is_some()
    }

    fn is_same_entry(&self, other: &Self) -> bool {
        let is_same_voice = self
            .server_id
            .as_str()
            .eq_ignore_ascii_case(other.server_id.as_str());
        is_same_voice && self.language == other.language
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
    /// The English of each voice that Google says nothing of, as its sound told it.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    heard_english: HashMap<GoogleVoiceId, EnglishLocale>,
}

impl GoogleVoices {
    /// Of two entries for one voice and language, the one whose words name an accent stays.
    fn add(&mut self, voice: ServerVoice) {
        let has_room = self.voices.len() < MOST_ENTRIES;
        let same = self
            .voices
            .iter_mut()
            .find(|kept| kept.is_same_entry(&voice));
        match same {
            Some(kept) if voice.names_accent() => *kept = voice,
            None if has_room => self.voices.push(voice),
            Some(_) | None => {}
        }
    }

    /// The accent that the words for any language name, else what was heard. Words that name none
    /// mean America's.
    fn english_of(&self, id: GoogleVoiceId) -> EnglishLocale {
        let descriptions = || {
            let entries = self
                .voices
                .iter()
                .filter(move |voice| voice.server_id == id);
            entries.filter_map(|voice| voice.description.as_deref())
        };
        if let Some(english) = descriptions().find_map(|words| english_of_description(Some(words)))
        {
            return english;
        }
        if descriptions().next().is_some() {
            return EnglishLocale::default();
        }
        let heard = self.heard_english.get(&id);
        heard.copied().unwrap_or(EnglishLocale::Unstated)
    }

    fn entry_of(&self, voice: &ServerVoice) -> TableEntry {
        TableEntry::new(
            Service::Google,
            voice.server_id.as_str(),
            voice.name.clone(),
        )
        .with_description(voice.listed_words())
        .with_gender(voice.sounds_like())
        .with_languages(self.english_of(voice.server_id), true)
        .with_stated_language(voice.language.clone())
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
            list.add(voice);
        }
        Ok(list)
    }

    fn languages(&self) -> Vec<LanguageCode> {
        let mut languages = Vec::new();
        for language in self
            .voices
            .iter()
            .filter_map(|voice| voice.language.as_ref())
        {
            if !languages.contains(language) {
                languages.push(language.clone());
            }
        }
        languages
    }

    fn hear(&mut self, kept: Option<&Self>, sample: &VoiceSample<'_>) {
        for voice in &self.voices {
            let id = voice.server_id;
            let is_known = voice.description.is_some() || self.heard_english.contains_key(&id);
            if is_known {
                continue;
            }
            let heard_before = kept.and_then(|kept| kept.heard_english.get(&id)).copied();
            let heard = heard_before
                .or_else(|| sample(id, ACCENT_TEXT).map(|speech| english_of_speech(&speech)));
            let Some(english) = heard else {
                // Google can't be reached now. The next reading of the list asks again.
                return;
            };
            self.heard_english.insert(id, english);
        }
    }

    /// By name, so that the order stays when the server's changes. None until a list was read.
    fn entries(known: Option<&Self>) -> Vec<TableEntry> {
        let Some(known) = known else {
            return Vec::new();
        };
        let mut voices: Vec<&ServerVoice> = known.voices.iter().collect();
        voices.sort_by_key(|voice| (&voice.name, &voice.language));
        voices
            .into_iter()
            .map(|voice| known.entry_of(voice))
            .collect()
    }
}
