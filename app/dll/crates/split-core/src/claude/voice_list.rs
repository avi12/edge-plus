//! The voices claude.ai's server tells Claude's apps of, by the language they speak. The words
//! about a voice are the server's: its name and, where it says one, its gender. It states no accent.
//!
//! Where the server has none for English, the apps offer five of their own code. Those stand in here
//! too: no server names them.

use serde::{Deserialize, Serialize};

use super::PAGE_SCRIPT;
use super::voices::ClaudeVoiceId;
use crate::online_voices::Service;
use crate::service_page::failure::ServiceFailure;
use crate::service_page::messages::PageScript;
use crate::voice_lists::language_code::LanguageCode;
use crate::voice_lists::{
    EnglishLocale, MOST_VOICES, ServiceVoices, TableEntry, capitalized, gender_of_word, kept_words,
};

const ENGLISH: &str = "en";

/// The ids and names in the code of Claude's apps.
const VOICES_OF_THE_APPS: [(&str, &str); 5] = [
    ("buttery", "Buttery"),
    ("airy", "Airy"),
    ("mellow", "Mellow"),
    ("glassy", "Glassy"),
    ("rounded", "Rounded"),
];

/// One voice as the server told of it for one language, and as the file keeps it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
struct ClaudeVoice {
    id: ClaudeVoiceId,
    name: String,
    /// The server's word for the gender, if it says one.
    gender: Option<String>,
    language: LanguageCode,
}

impl ClaudeVoice {
    fn is_same_entry(&self, other: &Self) -> bool {
        self.id == other.id && self.language == other.language
    }
}

/// Each voice once for every language it speaks.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct ClaudeVoices {
    voices: Vec<ClaudeVoice>,
}

/// The voices for one language as the page passes them on: any field may be missing.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct ReturnedLanguage {
    code: Option<String>,
    voices: Vec<ReturnedVoice>,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
struct ReturnedVoice {
    id: Option<String>,
    name: Option<String>,
    gender: Option<String>,
}

impl ReturnedLanguage {
    /// None of a language that has no name.
    fn into_voices(self) -> impl Iterator<Item = ClaudeVoice> {
        let language = self.code.as_deref().and_then(LanguageCode::of_tag);
        let voices = self.voices.into_iter();
        voices.filter_map(move |voice| voice.read(language.clone()?))
    }
}

impl ReturnedVoice {
    /// None without an id to ask for or a name to show.
    fn read(self, language: LanguageCode) -> Option<ClaudeVoice> {
        Some(ClaudeVoice {
            id: ClaudeVoiceId::new(self.id.as_deref()?)?,
            name: kept_words(self.name)?,
            gender: kept_words(self.gender),
            language,
        })
    }
}

fn voices_of_the_apps() -> impl Iterator<Item = ClaudeVoice> {
    VOICES_OF_THE_APPS.into_iter().filter_map(|(id, name)| {
        Some(ClaudeVoice {
            id: ClaudeVoiceId::new(id)?,
            name: name.to_owned(),
            gender: None,
            language: LanguageCode::of_tag(ENGLISH)?,
        })
    })
}

impl ServiceVoices for ClaudeVoices {
    const SERVICE: Service = Service::Claude;
    const SCRIPT: &'static PageScript = &PAGE_SCRIPT;
    type Answer = Vec<ReturnedLanguage>;

    fn read(languages: Vec<ReturnedLanguage>) -> Result<Self, ServiceFailure> {
        let mut voices: Vec<ClaudeVoice> = Vec::new();
        let returned = languages
            .into_iter()
            .flat_map(ReturnedLanguage::into_voices);
        for voice in returned {
            let is_known = voices.iter().any(|kept| kept.is_same_entry(&voice));
            if !is_known && voices.len() < MOST_VOICES {
                voices.push(voice);
            }
        }
        Ok(Self { voices })
    }

    fn entries(known: Option<&Self>) -> Vec<TableEntry> {
        let told = known.map_or_default(|list| list.voices.clone());
        let is_english = |voice: &ClaudeVoice| voice.language.as_str() == ENGLISH;
        let own_count = if told.iter().any(is_english) {
            0
        } else {
            VOICES_OF_THE_APPS.len()
        };
        let mut voices: Vec<_> = told
            .into_iter()
            .chain(voices_of_the_apps().take(own_count))
            .collect();
        voices.sort_by(|first, second| first.name.cmp(&second.name));
        voices.iter().map(TableEntry::from).collect()
    }
}

/// It reads whatever language the text is in, as Claude's own Read aloud has it do.
impl From<&ClaudeVoice> for TableEntry {
    fn from(voice: &ClaudeVoice) -> Self {
        Self::new(Service::Claude, voice.id.as_str(), voice.name.clone())
            .with_description(voice.gender.as_deref().map(capitalized))
            .with_gender(gender_of_word(voice.gender.as_deref()))
            .with_languages(EnglishLocale::Unstated, true)
            .with_stated_language(Some(voice.language.clone()))
    }
}
