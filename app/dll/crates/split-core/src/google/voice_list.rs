//! Gemini's own list of voices, the only source of Google's: no voice is written here.
//!
//! Every voice Google has is asked for: Gemini Live's own picker leaves out two for each language.
//! A voice Google no longer names goes. That needs a sign-in, without which only
//! Gemini's list for visitors is to be had ([`visitor_voices`]), and changes its order from one
//! answer to the next. English is asked for twice, as Google words it for everybody and as America's:
//! only the second names the accent of a voice that has another, and leaves other words out for it.
//! Of no other voice does Google state the accent, by this call or any other. So each of those says a
//! text once, and its sound tells ([`english_of_speech`]); with the sound comes the voice's gender, which
//! the list for visitors leaves out. A voice reads whatever language the text is
//! in, as the service does.

use std::collections::HashMap;
use std::ops::Not;
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::app_page::AppPage;
use super::visitor_voices;
use super::voice_call::fetch_lists;
use super::voice_reply::read_voices;
use super::voices::GoogleVoiceId;
use crate::online_voices::Service;
use crate::service_network::edge_network::ProfileNetwork;
use crate::service_network::exchange::patience::Patience;
use crate::service_network::failure::ServiceFailure;
use crate::speech::accent::{ACCENT_TEXT, english_of_speech};
use crate::voice_lists::language_code::{LanguageCode, LanguageTag};
use crate::voice_lists::{
    EnglishLocale, MOST_VOICES, ServiceVoices, TableEntry, VoiceSample, VoiceWords,
    accent_named_in, english_of_description, joined_words, kept_words,
};

#[cfg(test)]
mod tests;

/// The most entries that are kept, of every language together.
const MOST_ENTRIES: usize = 4 * MOST_VOICES;
/// How many voices say their text at the same time: each takes more than a second.
const HEARD_AT_ONCE: usize = 6;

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
    fn is_same_entry(&self, other: &Self) -> bool {
        let is_same_voice = self
            .server_id
            .as_str()
            .eq_ignore_ascii_case(other.server_id.as_str());
        is_same_voice && self.language == other.language
    }

    /// Adds what another answer says of the same voice for the same language. Whichever came first,
    /// the words of the one that names no accent stand in front.
    fn merge(&mut self, other: Self) {
        let descriptions = [self.description.as_deref(), other.description.as_deref()];
        let mut descriptions: Vec<&str> = descriptions.into_iter().flatten().collect();
        descriptions.sort_by_key(|words| (accent_named_in(words).is_some(), *words));
        self.description = kept_words(Some(joined_words(descriptions)));
        self.gender = self.gender.take().or(other.gender);
    }
}

/// The voices the server has returned, each once for every language it was listed for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct GoogleVoices {
    voices: Vec<ServerVoice>,
    /// Of the voices of which Google's list doesn't say all.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    heard: HashMap<GoogleVoiceId, HeardVoice>,
    /// Whether it is the list for visitors.
    #[serde(default, skip_serializing_if = "Not::not")]
    is_of_visitor: bool,
}

/// What a voice told by saying a text.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
struct HeardVoice {
    english: EnglishLocale,
    /// Google's word for it.
    gender: Option<String>,
}

impl GoogleVoices {
    /// What the `lines` of Gemini's reply say.
    fn read<'line>(lines: impl IntoIterator<Item = &'line str>) -> Result<Self, ServiceFailure> {
        Ok(Self::of(read_voices(lines)?))
    }

    fn of(voices: Vec<ServerVoice>) -> Self {
        let mut list = Self::default();
        for voice in voices {
            list.add(voice);
        }
        list
    }

    /// Blocks until the list for visitors is there, which the script of `page` has.
    ///
    /// # Errors
    /// When it can't be had. That nobody is signed in is all that is known when it isn't where it was.
    fn fetch_for_visitor(
        network: &ProfileNetwork,
        page: &AppPage,
        patience: &Patience<'_>,
    ) -> Result<Self, ServiceFailure> {
        match visitor_voices::fetch(network, page, patience) {
            Ok(voices) => Ok(Self {
                is_of_visitor: true,
                ..Self::of(voices)
            }),
            Err(ServiceFailure::Refused | ServiceFailure::Unreadable) => {
                Err(ServiceFailure::NotSignedIn)
            }
            Err(failure) => Err(failure),
        }
    }

    fn add(&mut self, voice: ServerVoice) {
        let mut kept = self.voices.iter_mut();
        if let Some(same) = kept.find(|kept| kept.is_same_entry(&voice)) {
            same.merge(voice);
            return;
        }
        if self.voices.len() < MOST_ENTRIES {
            self.voices.push(voice);
        }
    }

    /// What Google says of the voice, in every language it was listed for.
    fn descriptions_of(&self, id: GoogleVoiceId) -> impl Iterator<Item = &str> {
        let entries = self
            .voices
            .iter()
            .filter(move |voice| voice.server_id == id);
        entries.filter_map(|voice| voice.description.as_deref())
    }

    /// The accent that Google's words for any language name.
    fn named_accent_of(&self, id: GoogleVoiceId) -> Option<&str> {
        self.descriptions_of(id).find_map(accent_named_in)
    }

    /// The English whose accent the words for any language name, else the one that was heard. Where
    /// the sound doesn't tell, words that name no accent mean America's.
    fn english_of(&self, id: GoogleVoiceId) -> EnglishLocale {
        if let Some(named) = self.descriptions_of(id).find_map(english_of_description) {
            return named;
        }
        match self.heard.get(&id).map(|heard| heard.english) {
            Some(heard) if heard != EnglishLocale::Unstated => heard,
            _ if self.descriptions_of(id).next().is_some() => EnglishLocale::default(),
            _ => EnglishLocale::Unstated,
        }
    }

    /// The accent that Google's words name, else that of the English it speaks. None before it was
    /// heard: words for another language than America's English leave an accent out.
    fn accent_of(&self, id: GoogleVoiceId) -> Option<&str> {
        self.named_accent_of(id).or_else(|| {
            let is_heard = self.heard.contains_key(&id);
            is_heard.then(|| self.english_of(id).accent()).flatten()
        })
    }

    /// Google's word for the gender, from its list for any language or with the sound.
    fn gender_of(&self, id: GoogleVoiceId) -> Option<&str> {
        let mut entries = self.voices.iter().filter(|voice| voice.server_id == id);
        let listed = entries.find_map(|voice| voice.gender.as_deref());
        listed.or_else(|| self.heard.get(&id)?.gender.as_deref())
    }

    /// The voices whose accent or gender is neither named nor was heard, each once.
    fn unheard(&self) -> Vec<GoogleVoiceId> {
        let mut unheard = Vec::new();
        for id in self.voices.iter().map(|voice| voice.server_id) {
            let is_named = self.named_accent_of(id).is_some() && self.gender_of(id).is_some();
            let is_known = self.heard.contains_key(&id) || is_named;
            if !is_known && !unheard.contains(&id) {
                unheard.push(id);
            }
        }
        unheard
    }

    fn entry_of(&self, voice: &ServerVoice) -> TableEntry {
        TableEntry::new(
            Service::Google,
            voice.server_id.as_str(),
            voice.name.clone(),
        )
        .with_words(&VoiceWords {
            gender: self.gender_of(voice.server_id),
            description: voice.description.as_deref(),
            accent: self.accent_of(voice.server_id),
        })
        .with_languages(self.english_of(voice.server_id), true)
        .with_stated_language(voice.language.clone().map(LanguageTag::from))
    }
}

impl ServiceVoices for GoogleVoices {
    const SERVICE: Service = Service::Google;
    const PATIENCE_AT_FIRST: Duration = Duration::from_secs(10);
    /// The catalogue is the same for everybody, and speaking with a voice needs no account.
    const IS_SHOWN_SIGNED_OUT: bool = true;

    fn fetch(
        network: &ProfileNetwork,
        languages: &[LanguageTag],
        patience: &Patience<'_>,
    ) -> Result<Self, ServiceFailure> {
        let page = AppPage::fetch(network, patience)?;
        if page.request_token().is_none() {
            return Self::fetch_for_visitor(network, &page, patience);
        }
        let lines = fetch_lists(network, &page, languages, patience)?;
        Self::read(lines.iter().map(String::as_str))
    }

    fn is_of_visitor(&self) -> bool {
        self.is_of_visitor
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
        if let Some(kept) = kept {
            // Also of a voice that isn't in this list: an account has more of them than a visitor.
            let heard = kept.heard.iter();
            self.heard
                .extend(heard.map(|(id, heard)| (*id, heard.clone())));
        }
        for voices in self.unheard().chunks(HEARD_AT_ONCE) {
            let heard = heard_of(voices, sample);
            let is_each_heard = heard.len() == voices.len();
            self.heard.extend(heard);
            if !is_each_heard {
                // Google can't be reached now. The next reading of the list asks again.
                return;
            }
        }
    }

    fn entries(&self) -> Vec<TableEntry> {
        let voices = self.voices.iter();
        voices.map(|voice| self.entry_of(voice)).collect()
    }
}

/// What each of `voices` tells, which say their text at the same time. One that can't is left out.
fn heard_of(
    voices: &[GoogleVoiceId],
    sample: &VoiceSample<'_>,
) -> Vec<(GoogleVoiceId, HeardVoice)> {
    let hear = |id| {
        let spoken = sample(id, ACCENT_TEXT)?;
        let heard = HeardVoice {
            english: english_of_speech(&spoken.sound),
            gender: kept_words(spoken.gender),
        };
        Some((id, heard))
    };
    thread::scope(|scope| {
        let voices = voices.iter().copied();
        let listeners: Vec<_> = voices.map(|id| scope.spawn(move || hear(id))).collect();
        let heard = listeners.into_iter().map(thread::ScopedJoinHandle::join);
        heard.filter_map(|heard| heard.ok().flatten()).collect()
    })
}
