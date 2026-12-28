//! What the script in a page of a service's site is told, and what it says.

use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::failure::ServiceFailure;
use super::script_request::Site;
use crate::google::wire::base64::decode_base64;
use crate::voice_lists::language_code::LanguageCode;

/// What every service's script shares: how a request begins, is drained and ends. Gives a function
/// that takes the service's own script and a [`PageRequest`].
const TASK_SCRIPT: &str = include_str!("page_task.js");

/// A page that gets to a drain later than this doesn't take it for a sign that somebody waits. Less
/// than C++ waits for an answer, so that no page sends a text for a request that was given up.
const DRAIN_FRESHNESS: Duration = Duration::from_secs(2);

/// Tells apart what a page was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct RequestId(pub u32);

/// How a service is asked in a page: all that [`PageRequest`] has to know of it.
#[derive(Debug)]
pub struct PageScript {
    /// Whose page it runs in.
    pub(crate) site: Site,
    /// Gives a function that takes `page_task.js`'s `PageTask` and gives the service's own kind.
    pub(crate) source: &'static str,
    /// The first answer takes the sign-in to be looked up and the speech to be made.
    pub(crate) patience_at_first: Duration,
}

/// What a page can be asked for. It works on one of each at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum RequestKind {
    Speech,
    Voices,
}

impl RequestKind {
    const fn script_name(self) -> &'static str {
        match self {
            Self::Speech => "speech",
            Self::Voices => "voices",
        }
    }
}

/// What a page is told. One without a text is for the list of voices.
#[derive(Debug, Serialize)]
pub(crate) struct PageRequest {
    #[serde(skip)]
    script: &'static PageScript,
    outcomes: PageOutcomes,
    id: RequestId,
    kind: RequestKind,
    origin: &'static str,
    /// The languages to list voices for, besides the ones the page knows of.
    languages: Vec<LanguageCode>,
    voice: Option<String>,
    text: Option<String>,
}

impl PageRequest {
    /// For `text`, in UTF-16, in the voice the service knows by `voice`, or in its own choice.
    pub(crate) fn for_speech(
        script: &'static PageScript,
        id: RequestId,
        voice: Option<String>,
        text: &[u16],
    ) -> Self {
        Self {
            voice,
            text: Some(String::from_utf16_lossy(text)),
            ..Self::empty(script, id, RequestKind::Speech)
        }
    }

    pub(crate) fn for_voices(
        script: &'static PageScript,
        id: RequestId,
        languages: Vec<LanguageCode>,
    ) -> Self {
        Self {
            languages,
            ..Self::empty(script, id, RequestKind::Voices)
        }
    }

    const fn empty(script: &'static PageScript, id: RequestId, kind: RequestKind) -> Self {
        Self {
            script,
            outcomes: PAGE_OUTCOMES,
            id,
            kind,
            origin: script.site.origin(),
            voice: None,
            text: None,
            languages: Vec::new(),
        }
    }

    pub(super) const fn patience_at_first(&self) -> Duration {
        self.script.patience_at_first
    }

    /// The script that has the page hold the request, and gives nothing. It ends the one of the same
    /// kind before it. The service is asked from the first [`drain_script`](Self::drain_script) on.
    /// None when the request can't be written down.
    pub(crate) fn start_script(&self) -> Option<String> {
        // JSON is JavaScript.
        let request = serde_json::to_string(self).ok()?;
        let service_script = self.script.source.trim_end();
        Some(format!("({TASK_SCRIPT})({service_script}, {request})"))
    }

    /// The script that gives the [`PageNews`] since the last time, or nothing in a page that wasn't
    /// asked or was loaded again since. It is meant to run at once, `now`.
    pub(crate) fn drain_script(&self, now: SystemTime) -> String {
        let since_epoch = now.duration_since(UNIX_EPOCH).unwrap_or_default();
        let fresh_until = since_epoch.saturating_add(DRAIN_FRESHNESS).as_millis();
        self.call(&format!("drain({}, {fresh_until})", self.id.0))
    }

    /// The script that ends the request, and gives nothing.
    pub(crate) fn stop_script(&self) -> String {
        self.call(&format!("stop({})", self.id.0))
    }

    fn call(&self, method: &str) -> String {
        let kind = self.kind.script_name();
        format!("globalThis.edgePlusPage?.tasks.{kind}?.{method} ?? \"\"")
    }
}

/// What arrived at the page, and how the request ended if it did.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(crate) struct PageNews<Content> {
    #[serde(flatten)]
    pub(crate) content: Content,
    pub(crate) outcome: Option<PageOutcome>,
}

impl<Content: DeserializeOwned + Default + PartialEq> PageNews<Content> {
    /// None when it can't be read.
    pub(crate) fn read(answer: &str) -> Option<Self> {
        serde_json::from_str(answer).ok()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.outcome.is_none() && self.content == Content::default()
    }
}

/// The sound of a text that arrived.
#[derive(Debug, Default, PartialEq, Eq, Deserialize)]
pub(crate) struct ArrivedSound {
    pub(crate) sound: Vec<SoundPiece>,
}

/// The list of voices that arrived, as the service's script passes it on.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(crate) struct ArrivedVoices<Answer> {
    pub(crate) voices: Option<Answer>,
}

impl<Answer> Default for ArrivedVoices<Answer> {
    fn default() -> Self {
        Self { voices: None }
    }
}

/// Some sound: a packet of it, or a file cut anywhere. It comes as base64.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub(crate) struct SoundPiece(pub(crate) Vec<u8>);

/// A piece that isn't base64.
#[derive(Debug)]
pub(crate) struct NotBase64;

impl fmt::Display for NotBase64 {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("not base64")
    }
}

impl TryFrom<String> for SoundPiece {
    type Error = NotBase64;

    fn try_from(text: String) -> Result<Self, NotBase64> {
        decode_base64(text.as_bytes()).map(Self).ok_or(NotBase64)
    }
}

/// How the request ended, as the page saw it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum PageOutcome {
    Complete,
    NotSignedIn,
    SeveralOrganizations,
    Refused,
    Challenged,
    LimitReached,
    Closed,
}

impl PageOutcome {
    pub(super) const fn result(self) -> Result<(), ServiceFailure> {
        match self {
            Self::Complete => Ok(()),
            Self::NotSignedIn => Err(ServiceFailure::NotSignedIn),
            Self::SeveralOrganizations => Err(ServiceFailure::SeveralOrganizations),
            Self::Refused => Err(ServiceFailure::Refused),
            Self::Challenged => Err(ServiceFailure::Challenged),
            Self::LimitReached => Err(ServiceFailure::LimitReached),
            Self::Closed => Err(ServiceFailure::Closed),
        }
    }
}

/// What the script is to call each [`PageOutcome`], so that the names are written once.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PageOutcomes {
    complete: PageOutcome,
    not_signed_in: PageOutcome,
    several_organizations: PageOutcome,
    refused: PageOutcome,
    challenged: PageOutcome,
    limit_reached: PageOutcome,
    closed: PageOutcome,
}

const PAGE_OUTCOMES: PageOutcomes = PageOutcomes {
    complete: PageOutcome::Complete,
    not_signed_in: PageOutcome::NotSignedIn,
    several_organizations: PageOutcome::SeveralOrganizations,
    refused: PageOutcome::Refused,
    challenged: PageOutcome::Challenged,
    limit_reached: PageOutcome::LimitReached,
    closed: PageOutcome::Closed,
};

#[cfg(test)]
mod tests {
    use super::*;

    static SCRIPT: PageScript = PageScript {
        site: Site::Chatgpt,
        source: "(PageTask) => PageTask\n",
        patience_at_first: Duration::ZERO,
    };

    #[test]
    fn a_text_can_not_leave_its_string() {
        let text: Vec<u16> = "\"); alert('\\ \u{2028}\n"
            .encode_utf16()
            .chain([0xD800])
            .collect();
        let voice = Some("cove".to_owned());
        let script = PageRequest::for_speech(&SCRIPT, RequestId(7), voice, &text)
            .start_script()
            .unwrap();
        let request = r#""origin":"https://chatgpt.com","languages":[],"voice":"cove","text":"#;
        let (_, text) = script.split_once(request).unwrap();
        assert_eq!(text, "\"\\\"); alert('\\\\ \u{2028}\\n\u{FFFD}\"})");
    }

    #[test]
    fn a_kind_has_one_name() {
        for kind in [RequestKind::Speech, RequestKind::Voices] {
            let name = serde_json::to_string(&kind).unwrap();
            assert_eq!(name, format!("\"{}\"", kind.script_name()));
        }
    }

    #[test]
    fn reads_news() {
        type SoundNews = PageNews<ArrivedSound>;
        let news = SoundNews::read(r#"{"sound":["eAE=","eA=="],"outcome":"complete"}"#).unwrap();
        let pieces = [SoundPiece(vec![0x78, 1]), SoundPiece(vec![0x78])];
        assert_eq!(news.content.sound, pieces);
        assert_eq!(news.outcome, Some(PageOutcome::Complete));
        let nothing = SoundNews::read(r#"{"sound":[],"outcome":null}"#).unwrap();
        assert!(nothing.is_empty());
        for unreadable in ["", "null", r#"{"sound":["*"],"outcome":null}"#] {
            assert_eq!(SoundNews::read(unreadable), None);
        }
    }

    #[test]
    fn reads_news_of_voices() {
        type VoicesNews = PageNews<ArrivedVoices<String>>;
        let news = VoicesNews::read(r#"{"voices":"rows","outcome":"complete"}"#).unwrap();
        assert_eq!(news.content.voices.as_deref(), Some("rows"));
        assert!(!news.is_empty());
        let nothing = VoicesNews::read(r#"{"voices":null,"outcome":null}"#).unwrap();
        assert!(nothing.is_empty());
    }
}
