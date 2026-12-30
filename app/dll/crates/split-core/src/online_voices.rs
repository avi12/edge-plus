//! The voices of all services under one type, for the one speaker that reads with them.

use serde::{Deserialize, Serialize};

use crate::audio::sound_format::SoundFormat;
use crate::chatgpt::voices::ChatgptVoiceId;
use crate::claude::voices::ClaudeVoiceId;
use crate::google::voices::GoogleVoiceId;
use crate::service_page::script_request::{ProfileId, Site};
use crate::service_page::speech::ProfileVoice;
use crate::speech::voice::Voice;

/// Who owns a voice, and gets the texts it reads. The DLL's C++ knows it by its number.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Service {
    /// The voices of Gemini.
    Google = 1,
    /// The voices of claude.ai.
    Claude = 2,
    /// The voices of chatgpt.com.
    Chatgpt = 3,
}

impl Service {
    /// Each of them, in the order their voices are listed.
    pub const ALL: [Self; 3] = [Self::Google, Self::Claude, Self::Chatgpt];

    /// Whose voices they are, as the lists say it: the company, not the site they come from.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Google => "Google",
            Self::Claude => "Anthropic",
            Self::Chatgpt => "OpenAI",
        }
    }

    /// Ends the name of each of its voices in Edge's list: an invisible character, since the box
    /// already says whose voices it shows. Edge takes a voice's name for its id, so the name is
    /// all that can tell.
    pub const fn name_tag(self) -> &'static str {
        match self {
            Self::Google => "\u{2063}",
            Self::Claude => "\u{2062}",
            Self::Chatgpt => "\u{2064}",
        }
    }

    /// What stands in front of a voice's id in the mark of a text, so that an id of one service
    /// is never an id of another: Google's `orbit` and `ChatGPT`'s are both words of their own. No
    /// prefix is the start of another.
    pub const fn mark_prefix(self) -> &'static str {
        match self {
            Self::Google => "google-",
            Self::Claude => "claude-",
            Self::Chatgpt => "chatgpt-",
        }
    }

    /// Whether its voices speak through the user's sign-in, and a text goes out under it. Google's
    /// speech needs none.
    pub const fn uses_account(self) -> bool {
        match self {
            Self::Google => false,
            Self::Claude | Self::Chatgpt => true,
        }
    }

    /// Whether the user picks a language before the voice, as each of the voices is of one. Google has
    /// the same voices for every language, and `ChatGPT` states none.
    pub const fn has_language_list(self) -> bool {
        match self {
            Self::Claude => true,
            Self::Google | Self::Chatgpt => false,
        }
    }

    /// The site whose page the service is asked through: Google's only for its list of voices, the
    /// others' for their speech too.
    pub const fn site(self) -> Site {
        match self {
            Self::Google => Site::Gemini,
            Self::Claude => Site::Claude,
            Self::Chatgpt => Site::Chatgpt,
        }
    }

    /// The file of Edge+'s data folder that keeps the voices the service said it has.
    pub const fn voices_file_name(self) -> &'static str {
        match self {
            Self::Google => "google-voices.json",
            Self::Claude => "claude-voices.json",
            Self::Chatgpt => "chatgpt-voices.json",
        }
    }
}

/// A voice, and all its service needs to know to speak with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnlineVoice {
    /// One of Google's.
    Google(GoogleVoiceId),
    /// One of Claude's.
    Claude(ProfileVoice<ClaudeVoiceId>),
    /// One of `ChatGPT`'s.
    Chatgpt(ProfileVoice<ChatgptVoiceId>),
}

impl OnlineVoice {
    /// The voice `service` knows by `id`, read in a window of `profile`. None when it can't be one.
    pub fn named(service: Service, id: &str, profile: ProfileId) -> Option<Self> {
        match service {
            Service::Google => GoogleVoiceId::new(id).map(Self::Google),
            Service::Claude => {
                ClaudeVoiceId::new(id).map(|voice| Self::Claude(ProfileVoice { voice, profile }))
            }
            Service::Chatgpt => {
                ChatgptVoiceId::new(id).map(|voice| Self::Chatgpt(ProfileVoice { voice, profile }))
            }
        }
    }
}

impl Voice for OnlineVoice {
    fn sound_format(self) -> SoundFormat {
        match self {
            Self::Google(voice) => voice.sound_format(),
            Self::Claude(ProfileVoice { voice, .. }) => voice.sound_format(),
            Self::Chatgpt(ProfileVoice { voice, .. }) => voice.sound_format(),
        }
    }

    fn longest_request(self) -> usize {
        match self {
            Self::Google(voice) => voice.longest_request(),
            Self::Claude(ProfileVoice { voice, .. }) => voice.longest_request(),
            Self::Chatgpt(ProfileVoice { voice, .. }) => voice.longest_request(),
        }
    }

    fn first_request(self) -> usize {
        match self {
            Self::Google(voice) => voice.first_request(),
            Self::Claude(ProfileVoice { voice, .. }) => voice.first_request(),
            Self::Chatgpt(ProfileVoice { voice, .. }) => voice.first_request(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// A mark names the service first, so no id of one can name a voice of another, whatever its
    /// letters are.
    #[test]
    fn no_mark_prefix_starts_another() {
        for first in Service::ALL {
            for second in Service::ALL {
                let is_other = first != second;
                let is_start = second.mark_prefix().starts_with(first.mark_prefix());
                assert!(!(is_other && is_start), "{first:?} and {second:?}");
            }
        }
    }

    /// A page's site is the one that its own service's voices are asked at.
    #[test]
    fn a_service_has_its_own_site() {
        let sites: HashSet<_> = Service::ALL.iter().map(|service| service.site()).collect();
        assert_eq!(sites.len(), Service::ALL.len());
    }

    /// Which voices there are only the services know, so any id they may use is asked for as it is.
    #[test]
    fn a_voice_is_named_by_the_id_of_its_service() {
        let profile = ProfileId(7);
        let named = |service, id| OnlineVoice::named(service, id, profile);
        let new_voice = GoogleVoiceId::new("koda").unwrap();
        assert_eq!(
            named(Service::Google, "koda"),
            Some(OnlineVoice::Google(new_voice))
        );
        let voice = ChatgptVoiceId::new("orbit").unwrap();
        let expected = OnlineVoice::Chatgpt(ProfileVoice { voice, profile });
        assert_eq!(named(Service::Chatgpt, "orbit"), Some(expected));
        let voice = ClaudeVoiceId::new("orbit").unwrap();
        let expected = OnlineVoice::Claude(ProfileVoice { voice, profile });
        assert_eq!(named(Service::Claude, "orbit"), Some(expected));
        for service in Service::ALL {
            assert_eq!(named(service, "../orbit"), None);
            assert_eq!(named(service, ""), None);
        }
    }
}
