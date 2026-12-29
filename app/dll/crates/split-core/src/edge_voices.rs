//! What Microsoft's servers say of the voices in Edge's own list: whose voice each sounds like, and
//! the words for it. No voice is written here.
//!
//! There are two servers, and Edge lists what either of them named, so the names of both are known
//! here. The older one says of a voice what Microsoft shows of it; the newer one has other words, used
//! only for a voice that the older one hasn't.

pub mod request;

use std::collections::{BTreeMap, HashMap};

use serde::Deserialize;
use serde::de::IgnoredAny;

use crate::voice_lists::{ascii_json, capitalized, joined_words, kept_words};
use request::VoiceServer;

#[cfg(test)]
mod tests;

/// The most voices of a server that are kept. Each has some 300.
const MOST_SERVER_VOICES: usize = 1000;

/// The details as long as none are known.
pub const NO_DETAILS: &str = "{}";

/// A voice as a server lists it. The id is the same in both.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ServerVoice {
    #[serde(rename = "Name")]
    id: String,
    #[serde(flatten)]
    name: ServerName,
    gender: Option<String>,
    voice_tag: Option<VoiceTag>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct VoiceTag {
    voice_personalities: Vec<String>,
}

#[derive(Deserialize)]
#[serde(untagged, rename_all_fields = "PascalCase")]
enum ServerName {
    /// The older server's: as Edge lists it.
    Whole { friendly_name: String },
    /// The newer server's, of which Edge makes the name it lists.
    Parts {
        local_name: String,
        locale_name: String,
    },
}

impl ServerName {
    fn listed(self) -> String {
        match self {
            Self::Whole { friendly_name } => friendly_name,
            Self::Parts {
                local_name,
                locale_name,
            } => format!("Microsoft {local_name} Online (Natural) - {locale_name}"),
        }
    }
}

/// One entry of a server's list: a voice of another shape spoils only itself.
#[derive(Deserialize)]
#[serde(untagged)]
enum ServerEntry {
    Voice(Box<ServerVoice>),
    Malformed(IgnoredAny),
}

/// A voice that a server says something of.
#[derive(Debug, PartialEq, Eq)]
struct EdgeVoice {
    id: String,
    listed_name: String,
    details: String,
}

impl EdgeVoice {
    /// None when the server says nothing of it. The newer one writes its words in lower case.
    fn of_entry(entry: ServerEntry) -> Option<Self> {
        let ServerEntry::Voice(voice) = entry else {
            return None;
        };
        let personalities = voice.voice_tag.unwrap_or_default().voice_personalities;
        let words: Vec<String> = voice
            .gender
            .into_iter()
            .chain(personalities)
            .filter_map(|word| kept_words(Some(word)))
            .map(|word| capitalized(&word))
            .collect();
        Some(Self {
            id: kept_words(Some(voice.id))?,
            listed_name: kept_words(Some(voice.name.listed()))?,
            details: kept_words(Some(joined_words(words.iter().map(String::as_str))))?,
        })
    }
}

/// What the servers that answered said.
#[derive(Debug, Default)]
pub struct EdgeVoices {
    lists: HashMap<VoiceServer, Vec<EdgeVoice>>,
}

impl EdgeVoices {
    /// The servers without an answer yet.
    pub fn missing(&self) -> impl Iterator<Item = VoiceServer> {
        let servers = VoiceServer::ALL.into_iter();
        servers.filter(|server| !self.lists.contains_key(server))
    }

    /// Takes the server's answer. False when there is no voice in it.
    #[must_use]
    pub fn take_answer(&mut self, server: VoiceServer, answer: &[u8]) -> bool {
        let entries: Vec<ServerEntry> = serde_json::from_slice(answer).unwrap_or_default();
        let voices: Vec<EdgeVoice> = entries
            .into_iter()
            .filter_map(EdgeVoice::of_entry)
            .take(MOST_SERVER_VOICES)
            .collect();
        let has_voices = !voices.is_empty();
        if has_voices {
            self.lists.insert(server, voices);
        }
        has_voices
    }

    /// The details of each voice by its name in Edge's list, as an object literal of a script in
    /// plain ASCII: `{"Microsoft …": "Female · Positive"}`.
    pub fn details_literal(&self) -> String {
        let voices_of = |server| self.lists.get(&server).into_iter().flatten();
        let words: HashMap<&str, &str> = voices_of(VoiceServer::Older)
            .map(|voice| (voice.id.as_str(), voice.details.as_str()))
            .collect();
        let voices = voices_of(VoiceServer::Newer).chain(voices_of(VoiceServer::Older));
        let details: BTreeMap<&str, &str> = voices
            .map(|voice| {
                let details = words.get(voice.id.as_str()).copied();
                (
                    voice.listed_name.as_str(),
                    details.unwrap_or(&voice.details),
                )
            })
            .collect();
        ascii_json(&details).unwrap_or_else(|| NO_DETAILS.to_owned())
    }
}
