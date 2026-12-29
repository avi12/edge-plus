//! The voices claude.ai's server tells Claude's apps of, by the language they speak. The words
//! about a voice are the server's: its name and, where it says one, its gender. It states no accent.

use serde::{Deserialize, Serialize};

use super::PAGE_SCRIPT;
use super::voices::ClaudeVoiceId;
use crate::online_voices::Service;
use crate::service_page::failure::ServiceFailure;
use crate::service_page::messages::PageScript;
use crate::voice_lists::language_code::LanguageTag;
use crate::voice_lists::{
    EnglishLocale, MOST_VOICES, ServiceVoices, TableEntry, capitalized, gender_of_word, kept_words,
};

/// Each language has two voices or five.
const MOST_ENTRIES: usize = 8 * MOST_VOICES;

/// One voice as the server told of it for one language, and as the file keeps it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
struct ClaudeVoice {
    id: ClaudeVoiceId,
    name: String,
    /// The server's word for the gender, if it says one.
    gender: Option<String>,
    language: LanguageTag,
}

/// Each voice once: it speaks one language.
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
        let language = self.code.and_then(|code| LanguageTag::try_from(code).ok());
        let voices = self.voices.into_iter();
        voices.filter_map(move |voice| voice.read(language.clone()?))
    }
}

impl ReturnedVoice {
    /// None without an id to ask for or a name to show.
    fn read(self, language: LanguageTag) -> Option<ClaudeVoice> {
        Some(ClaudeVoice {
            id: ClaudeVoiceId::new(self.id.as_deref()?)?,
            name: kept_words(self.name)?,
            gender: kept_words(self.gender),
            language,
        })
    }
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
            let is_known = voices.iter().any(|kept| kept.id == voice.id);
            if !is_known && voices.len() < MOST_ENTRIES {
                voices.push(voice);
            }
        }
        Ok(Self { voices })
    }

    /// In the server's order, whose first voice is the one Claude's apps begin with.
    fn entries(&self) -> Vec<TableEntry> {
        self.voices.iter().map(TableEntry::from).collect()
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
