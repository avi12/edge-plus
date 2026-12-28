//! `ChatGPT`'s voices. Which there are is read from the service while Edge runs, so no name is
//! written here.

use std::slice;

use serde::{Deserialize, Serialize};

use super::PAGE_SCRIPT;
use super::mp3_frames::Mp3Framing;
use crate::audio::sound_format::SoundFormat;
use crate::google::voices::Gender;
use crate::online_voices::Service;
use crate::service_page::failure::ServiceFailure;
use crate::service_page::messages::PageScript;
use crate::service_page::speech::PageVoice;
use crate::speech::voice::Voice;
use crate::voice_lists::service_voice_id::ServiceVoiceId;
use crate::voice_lists::{MOST_VOICES, ServiceVoices, SpokenGender, TableEntry, kept_words};

/// chatgpt.com cuts its own texts here, counted as JavaScript does, which is in UTF-16.
const LONGEST_REQUEST: usize = 4096;

/// The first request is shorter, so that the speech starts sooner, as Claude's does.
const FIRST_REQUEST: usize = 800;

/// Between the parts of a voice's description, as Google writes it.
const DESCRIPTION_SEPARATOR: &str = " \u{B7} ";

/// Who decides which voice a text is read in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceChoice {
    /// Each request names a voice, and all of them are offered.
    EachRequest,
    /// The service always takes the one that is set in `ChatGPT`. That one alone is offered.
    AccountSetting,
}

/// Nobody has heard yet whether the service heeds the voice a request names. If two voices sound the
/// same, this becomes [`VoiceChoice::AccountSetting`], and nothing else has to change.
pub const VOICE_CHOICE: VoiceChoice = VoiceChoice::EachRequest;

/// The id `ChatGPT` knows a voice by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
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

impl Voice for ChatgptVoiceId {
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

impl PageVoice for ChatgptVoiceId {
    const SCRIPT: &'static PageScript = &PAGE_SCRIPT;
    type Framing = Mp3Framing;

    fn requested_id(self) -> Option<String> {
        match VOICE_CHOICE {
            VoiceChoice::EachRequest => Some(self.as_str().to_owned()),
            VoiceChoice::AccountSetting => None,
        }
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
    pub gender: Option<String>,
}

impl ChatgptVoice {
    /// Whose voice it sounds like; none when the service doesn't say, or in a word unknown here. A
    /// voice that takes its place can then only be of the same language.
    pub fn sounds_like(&self) -> Option<Gender> {
        SpokenGender::from_word(self.gender.as_deref()).map(Gender::from)
    }

    /// What stands behind the name in the list, each part as the service wrote it. Empty when it
    /// says nothing.
    pub fn full_description(&self) -> String {
        let parts = [&self.description, &self.accent, &self.gender];
        let parts: Vec<&str> = parts.into_iter().filter_map(Option::as_deref).collect();
        parts.join(DESCRIPTION_SEPARATOR)
    }
}

/// The voices of an account. Written down and read again as the page passes it on.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(from = "ReturnedList", into = "ReturnedList")]
pub struct ChatgptVoices {
    /// The one that is set in `ChatGPT`.
    selected: Option<ChatgptVoiceId>,
    voices: Vec<ChatgptVoice>,
}

impl ChatgptVoices {
    /// The voices to list, in the service's order.
    pub fn offered(&self) -> &[ChatgptVoice] {
        self.offered_by(VOICE_CHOICE)
    }

    fn offered_by(&self, choice: VoiceChoice) -> &[ChatgptVoice] {
        match choice {
            VoiceChoice::EachRequest => &self.voices,
            VoiceChoice::AccountSetting => self
                .voices
                .iter()
                .find(|voice| Some(voice.id) == self.selected)
                .map_or(&[], slice::from_ref),
        }
    }
}

/// The list as the page passes it on: any field may be missing in the service's answer.
#[derive(Deserialize, Serialize)]
struct ReturnedList {
    selected: Option<String>,
    voices: Vec<ReturnedVoice>,
}

#[derive(Deserialize, Serialize)]
struct ReturnedVoice {
    id: Option<String>,
    name: Option<String>,
    description: Option<String>,
    accent: Option<String>,
    gender: Option<String>,
}

impl From<ReturnedList> for ChatgptVoices {
    fn from(returned: ReturnedList) -> Self {
        let selected = returned.selected.as_deref().and_then(ChatgptVoiceId::new);
        let voices = returned
            .voices
            .into_iter()
            .filter_map(read_voice)
            .take(MOST_VOICES);
        Self {
            selected,
            voices: voices.collect(),
        }
    }
}

/// What is kept of a list: the voices, and none of the account's own setting.
impl From<ChatgptVoices> for ReturnedList {
    fn from(list: ChatgptVoices) -> Self {
        let voices = list.voices.into_iter().map(|voice| ReturnedVoice {
            id: Some(voice.id.as_str().to_owned()),
            name: Some(voice.name),
            description: voice.description,
            accent: voice.accent,
            gender: voice.gender,
        });
        Self {
            selected: None,
            voices: voices.collect(),
        }
    }
}

/// None without an id to ask for or a name to show.
fn read_voice(returned: ReturnedVoice) -> Option<ChatgptVoice> {
    Some(ChatgptVoice {
        id: ChatgptVoiceId::new(returned.id.as_deref()?)?,
        name: kept_words(returned.name)?,
        description: kept_words(returned.description),
        accent: kept_words(returned.accent),
        gender: kept_words(returned.gender),
    })
}

impl ServiceVoices for ChatgptVoices {
    const SERVICE: Service = Service::Chatgpt;
    const SCRIPT: &'static PageScript = &PAGE_SCRIPT;
    type Answer = Self;

    fn read(answer: Self) -> Result<Self, ServiceFailure> {
        Ok(answer)
    }

    /// None that isn't known is listed: which there are, only the account says.
    fn entries(known: Option<&Self>) -> Vec<TableEntry> {
        let offered = known.map_or(&[][..], Self::offered);
        offered.iter().map(TableEntry::from).collect()
    }
}

impl From<&ChatgptVoice> for TableEntry {
    fn from(voice: &ChatgptVoice) -> Self {
        Self::new(Service::Chatgpt, voice.id.as_str(), voice.name.clone())
            .with_description(Some(voice.full_description()))
            .with_gender(voice.sounds_like())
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
            r#"{"selected":"glimmer","voices":[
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
        assert_eq!(arbor.full_description(), "Easygoing \u{B7} British");
        assert_eq!(arbor.sounds_like(), None);
        assert_eq!(sol.full_description(), "Female");
        assert_eq!(sol.sounds_like(), Some(Gender::Female));
    }

    #[test]
    fn the_list_can_shrink_to_the_voice_of_the_account() {
        let list = voice_list();
        let [only] = list.offered_by(VoiceChoice::AccountSetting) else {
            panic!("one voice is set");
        };
        assert_eq!(only.name, "Sol");
        let unset = ChatgptVoices {
            selected: None,
            ..list
        };
        assert_eq!(unset.offered_by(VoiceChoice::AccountSetting), []);
    }

    #[test]
    fn a_list_comes_back_as_it_was_kept_without_the_accounts_setting() {
        let kept = serde_json::to_string(&voice_list()).unwrap();
        let read: ChatgptVoices = serde_json::from_str(&kept).unwrap();
        assert_eq!(read.selected, None);
        assert_eq!(read.voices, voice_list().voices);
        assert_eq!(kept.matches("glimmer").count(), 1);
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
        let text = format!(r#"{{"selected":null,"voices":[{}]}}"#, voices.join(","));
        let list = ChatgptVoices::from_text(&text).unwrap();
        assert_eq!(list.offered().len(), MOST_VOICES);
        assert_eq!(list.offered()[0].description, None);
        assert_eq!(list.offered()[0].sounds_like(), None);
    }

    #[test]
    fn an_entry_carries_the_services_prefix_and_its_own_words() {
        let list = list_of(
            r#"{"selected":null,"voices":[{"id":"orbit","name":"Spruce","description":"Calm","accent":"American","gender":null}]}"#,
        );
        assert_eq!(
            voice_table(Some(&list)),
            r#"[{"service":"ChatGPT","name":"Spruce","description":"Calm \u00b7 American","id":"chatgpt-orbit","english":"en-US","readsAnyLanguage":false,"tag":"\u2064"}]"#
        );
    }

    #[test]
    fn nothing_that_is_not_ascii_is_left_in_the_script() {
        let list = list_of(
            r#"{"selected":null,"voices":[{"id":"x","name":"Ma\u00eb \ud83d\ude00 \"q\" \\ \u2028","description":null,"accent":null,"gender":"female"}]}"#,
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
        let list = list_of(r#"{"selected":null,"voices":[]}"#);
        assert_eq!(voice_table(Some(&list)), "[]");
    }
}
