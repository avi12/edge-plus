//! The voices claude.ai's server tells Claude's apps of, by the language they speak. The words
//! about a voice are the server's: its name and, where it says one, its gender. It states no accent.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::PATIENCE_AT_FIRST;
use super::app_start::{ReturnedLanguage, ReturnedVoice, fetch_languages};
use super::organization::find_organization;
use super::voices::ClaudeVoiceId;
use crate::online_voices::Service;
use crate::service_network::edge_network::ProfileNetwork;
use crate::service_network::exchange::patience::Patience;
use crate::service_network::failure::ServiceFailure;
use crate::voice_lists::language_code::LanguageTag;
use crate::voice_lists::{
    EnglishLocale, MOST_VOICES, ServiceVoices, TableEntry, VoiceWords, kept_words,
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
            name: kept_words(self.display_name)?,
            gender: kept_words(self.gender),
            language,
        })
    }
}

impl ServiceVoices for ClaudeVoices {
    const SERVICE: Service = Service::Claude;
    const PATIENCE_AT_FIRST: Duration = PATIENCE_AT_FIRST;

    /// All languages come at once, whichever are wanted.
    fn fetch(
        network: &ProfileNetwork,
        _languages: &[LanguageTag],
        patience: &Patience<'_>,
    ) -> Result<Self, ServiceFailure> {
        let organization = find_organization(network, patience)?;
        let mut voices: Vec<ClaudeVoice> = Vec::new();
        let returned = fetch_languages(network, &organization, patience)?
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

    fn entries(&self) -> Vec<TableEntry> {
        self.voices.iter().map(TableEntry::from).collect()
    }
}

/// It reads whatever language the text is in, as Claude's own Read aloud has it do.
impl From<&ClaudeVoice> for TableEntry {
    fn from(voice: &ClaudeVoice) -> Self {
        Self::new(Service::Claude, voice.id.as_str(), voice.name.clone())
            .with_words(&VoiceWords {
                gender: voice.gender.as_deref(),
                description: None,
                accent: None,
            })
            .with_languages(EnglishLocale::Unstated, true)
            .with_stated_language(Some(voice.language.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice_lists::voice_table;

    #[test]
    fn the_voices_are_listed_by_name_with_their_gender() {
        let kept = r#"{"voices":[
          {"id":"rounded","name":"Rounded","gender":"male","language":"en"},
          {"id":"fr-ca-calm","name":"Calm","gender":"female","language":"fr-CA"},
          {"id":"fr-calm","name":"Calm","gender":"female","language":"fr"},
          {"id":"airy","name":"Airy","gender":null,"language":"en"}]}"#;
        let list = ClaudeVoices::from_text(kept).unwrap();
        let table: Vec<serde_json::Value> =
            serde_json::from_str(&voice_table(Some(&list))).unwrap();
        let rows = table
            .iter()
            .map(|voice| [&voice["id"], &voice["name"], &voice["description"]]);
        assert!(table.iter().all(|voice| voice["hasLanguageList"] == true));
        let expected = [
            ["claude-airy", "Airy", ""],
            ["claude-fr-calm", "Calm", "Female"],
            ["claude-fr-ca-calm", "Calm", "Female"],
            ["claude-rounded", "Rounded", "Male"],
        ];
        assert!(rows.eq(expected), "{table:?}");
    }
}
