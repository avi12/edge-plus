//! `ChatGPT`'s voices. Which there are is read from the service while Edge runs, so no name is
//! written here.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::PATIENCE_AT_FIRST;
use super::mp3_frames::Mp3Framing;
use super::read_aloud::{self, ReturnedVoices};
use crate::audio::sound_format::SoundFormat;
use crate::online_voices::Service;
use crate::service_network::edge_network::ProfileNetwork;
use crate::service_network::exchange::patience::Patience;
use crate::service_network::failure::ServiceFailure;
use crate::service_network::speech::{ServiceVoice, TakeSound};
use crate::speech::voice::Voice;
use crate::voice_lists::language_code::LanguageTag;
use crate::voice_lists::service_voice_id::ServiceVoiceId;
use crate::voice_lists::{MOST_VOICES, ServiceVoices, TableEntry, VoiceWords, kept_words};

/// chatgpt.com cuts its own texts here, counted as JavaScript does, which is in UTF-16.
const LONGEST_REQUEST: usize = 4096;

/// The first request is shorter, so that the speech starts sooner, as Claude's does.
const FIRST_REQUEST: usize = 800;

/// The id `ChatGPT` knows a voice by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChatgptVoiceId(ServiceVoiceId);

impl ChatgptVoiceId {
    /// None for what can't be an id.
    pub fn new(id: &str) -> Option<Self> {
        ServiceVoiceId::new(id).map(Self)
    }

    /// As the service writes it.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

/// What a mark says instead of an id for the voice that is set in the account. No id has this letter.
const SET_IN_ACCOUNT: &str = "*";

/// The voice a text is read in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatgptVoiceChoice {
    /// The user picked it here, so it is set in the account.
    Picked(ChatgptVoiceId),
    /// Whichever one is set in the account, where nothing is changed.
    SetInAccount,
}

impl ChatgptVoiceChoice {
    /// What `mark` asks for. None when it can't be a voice.
    pub fn new(mark: &str) -> Option<Self> {
        if mark == SET_IN_ACCOUNT {
            return Some(Self::SetInAccount);
        }
        ChatgptVoiceId::new(mark).map(Self::Picked)
    }
}

impl Voice for ChatgptVoiceChoice {
    fn sound_format(self) -> SoundFormat {
        SoundFormat::Mp3OfAnyBitRate
    }

    fn longest_request(self) -> usize {
        LONGEST_REQUEST
    }

    fn first_request(self) -> usize {
        FIRST_REQUEST
    }
}

impl ServiceVoice for ChatgptVoiceChoice {
    const PATIENCE_AT_FIRST: Duration = PATIENCE_AT_FIRST;
    type Framing = Mp3Framing;

    fn say(
        self,
        text: &str,
        network: &ProfileNetwork,
        patience: Patience<'_>,
        take: &mut TakeSound<'_>,
    ) -> Result<(), ServiceFailure> {
        read_aloud::say(text, self, network, patience, take)
    }
}

/// One voice, in the service's own words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatgptVoice {
    /// Which one it is.
    pub id: ChatgptVoiceId,
    /// What `ChatGPT` calls it.
    pub name: String,
    /// What the service says of it, if anything.
    pub description: Option<String>,
    /// How it speaks, if the service says so.
    pub accent: Option<String>,
    /// The service's word for its gender. The site's code reads none, so there may never be one.
    /// Without it, a voice that takes its place can only be of the same language.
    pub gender: Option<String>,
}

/// The voices of an account.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(from = "KeptList", into = "KeptList")]
pub struct ChatgptVoices {
    voices: Vec<ChatgptVoice>,
    /// The one that is set in the account, if the service says it. It isn't written down: it is of the
    /// account, and the user may set another one.
    set_in_account: Option<ChatgptVoiceId>,
}

impl ChatgptVoices {
    /// The voices to list, in the service's order.
    pub fn offered(&self) -> &[ChatgptVoice] {
        &self.voices
    }
}

/// The list as a file keeps it.
#[derive(Deserialize, Serialize)]
struct KeptList {
    voices: Vec<KeptVoice>,
}

/// What was said of a voice. Any of it may be missing in the service's answer.
#[derive(Deserialize, Serialize)]
struct KeptVoice {
    id: Option<String>,
    name: Option<String>,
    description: Option<String>,
    accent: Option<String>,
    gender: Option<String>,
}

impl From<KeptList> for ChatgptVoices {
    fn from(kept: KeptList) -> Self {
        let voices = kept.voices.into_iter();
        let voices = voices.filter_map(KeptVoice::read).take(MOST_VOICES);
        Self {
            voices: voices.collect(),
            set_in_account: None,
        }
    }
}

impl From<ReturnedVoices> for ChatgptVoices {
    fn from(returned: ReturnedVoices) -> Self {
        let voices = returned.voices.into_iter().map(|voice| KeptVoice {
            id: voice.voice,
            name: voice.name,
            description: voice.description,
            accent: voice.accent,
            gender: voice.gender,
        });
        let list = KeptList {
            voices: voices.collect(),
        };
        Self {
            set_in_account: returned.selected.as_deref().and_then(ChatgptVoiceId::new),
            ..list.into()
        }
    }
}

impl From<ChatgptVoices> for KeptList {
    fn from(list: ChatgptVoices) -> Self {
        let voices = list.voices.into_iter().map(|voice| KeptVoice {
            id: Some(voice.id.as_str().to_owned()),
            name: Some(voice.name),
            description: voice.description,
            accent: voice.accent,
            gender: voice.gender,
        });
        Self {
            voices: voices.collect(),
        }
    }
}

impl KeptVoice {
    /// None without an id to ask for or a name to show.
    fn read(self) -> Option<ChatgptVoice> {
        Some(ChatgptVoice {
            id: ChatgptVoiceId::new(self.id.as_deref()?)?,
            name: kept_words(self.name)?,
            description: kept_words(self.description),
            accent: kept_words(self.accent),
            gender: kept_words(self.gender),
        })
    }
}

impl ServiceVoices for ChatgptVoices {
    const SERVICE: Service = Service::Chatgpt;
    const PATIENCE_AT_FIRST: Duration = PATIENCE_AT_FIRST;

    /// The service says nothing of their languages.
    fn fetch(
        network: &ProfileNetwork,
        _languages: &[LanguageTag],
        patience: &Patience<'_>,
    ) -> Result<Self, ServiceFailure> {
        read_aloud::fetch_voices(network, patience).map(Self::from)
    }

    fn entries(&self) -> Vec<TableEntry> {
        let entry_of = |voice: &ChatgptVoice| {
            let entry = TableEntry::from(voice);
            if self.set_in_account == Some(voice.id) {
                return entry.set_in_account(Service::Chatgpt, SET_IN_ACCOUNT);
            }
            entry
        };
        self.offered().iter().map(entry_of).collect()
    }
}

impl From<&ChatgptVoice> for TableEntry {
    fn from(voice: &ChatgptVoice) -> Self {
        Self::new(Service::Chatgpt, voice.id.as_str(), voice.name.clone()).with_words(&VoiceWords {
            gender: voice.gender.as_deref(),
            description: voice.description.as_deref(),
            accent: voice.accent.as_deref(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice_lists::voice_table;

    fn list_of(json: &str) -> ChatgptVoices {
        serde_json::from_str(json).unwrap()
    }

    fn voice_list() -> ChatgptVoices {
        serde_json::from_str(
            r#"{"voices":[
              {"id":"fathom","name":"Arbor","description":"Easygoing","accent":"British","gender":null},
              {"id":"glimmer","name":"Sol","description":"","accent":null,"gender":"Female"},
              {"id":"../else","name":"Else","description":null,"accent":null,"gender":null},
              {"id":"nameless","name":null,"description":null,"accent":null,"gender":null}]}"#,
        )
        .unwrap()
    }

    #[test]
    fn a_voice_is_shown_in_the_words_of_the_service() {
        let list = voice_list();
        let [arbor, sol] = list.offered() else {
            panic!("a voice without a name or an id can't be offered")
        };
        assert_eq!(
            (arbor.id.as_str(), arbor.name.as_str()),
            ("fathom", "Arbor")
        );
        assert_eq!(arbor.description.as_deref(), Some("Easygoing"));
        assert_eq!(arbor.accent.as_deref(), Some("British"));
        assert_eq!(sol.description, None);
    }

    #[test]
    fn a_row_has_the_gender_the_words_and_the_accent_by_name() {
        let list = list_of(
            r#"{"voices":[
              {"id":"glimmer","name":"Sol","description":"Savvy","accent":"English (US)","gender":"female"},
              {"id":"fathom","name":"Arbor","description":"Easygoing","accent":null,"gender":null}]}"#,
        );
        let table: Vec<serde_json::Value> =
            serde_json::from_str(&voice_table(Some(&list))).unwrap();
        let rows = table
            .iter()
            .map(|voice| [&voice["name"], &voice["description"]]);
        let expected = [
            ["Arbor", "Easygoing"],
            ["Sol", "Female · Savvy · English (US)"],
        ];
        assert!(rows.eq(expected), "{table:?}");
    }

    #[test]
    fn a_list_comes_back_as_it_was_kept() {
        let kept = serde_json::to_string(&voice_list()).unwrap();
        assert_eq!(list_of(&kept), voice_list());
    }

    #[test]
    fn a_hostile_list_is_cut_down() {
        let long = "x".repeat(500);
        let voice = |index: usize| {
            format!(
                r#"{{"id":"v{index}","name":"N","description":"{long}","accent":null,"gender":"Neutral"}}"#
            )
        };
        let voices: Vec<String> = (0..MOST_VOICES * 2).map(voice).collect();
        let text = format!(r#"{{"voices":[{}]}}"#, voices.join(","));
        let list = ChatgptVoices::from_text(&text).unwrap();
        assert_eq!(list.offered().len(), MOST_VOICES);
        assert_eq!(list.offered()[0].description, None);
    }

    #[test]
    fn an_entry_carries_the_services_prefix_and_its_own_words() {
        let list = list_of(
            r#"{"voices":[{"id":"orbit","name":"Spruce","description":"Calm","accent":"American","gender":null}]}"#,
        );
        assert_eq!(
            voice_table(Some(&list)),
            r#"[{"service":"OpenAI","name":"Spruce","description":"Calm \u00b7 American","id":"chatgpt-orbit","english":"en-US","hasLanguageList":false,"readsAnyLanguage":false,"tag":"\u2064"}]"#
        );
    }

    #[test]
    fn nothing_that_is_not_ascii_is_left_in_the_script() {
        let list = list_of(
            r#"{"voices":[{"id":"x","name":"Ma\u00eb \ud83d\ude00 \"q\" \\ \u2028","description":null,"accent":null,"gender":"female"}]}"#,
        );
        let table = voice_table(Some(&list));
        assert!(table.is_ascii(), "{table}");
        assert!(
            table.contains(r#""name":"Ma\u00eb \ud83d\ude00 \"q\" \\ \u2028""#),
            "{table}"
        );
        assert!(table.contains(r#""isFemale":true"#));
        let back: serde_json::Value = serde_json::from_str(&table).unwrap();
        assert_eq!(back[0]["name"], "Ma\u{eb} \u{1f600} \"q\" \\ \u{2028}");
    }

    #[test]
    fn no_voices_make_an_empty_array() {
        let list = list_of(r#"{"voices":[]}"#);
        assert_eq!(voice_table(Some(&list)), "[]");
    }
}
