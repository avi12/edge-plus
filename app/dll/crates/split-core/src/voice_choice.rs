//! The voice the user last picked in a reader. Edge saves a pick for each language of a page and
//! writes one of Microsoft's over it when the voice is missing for a moment; Edge+ keeps the pick
//! itself and the reader's script puts it back over Edge's own, for as long as Edge+ runs.

use serde::{Deserialize, Deserializer, Serialize};

use crate::online_voices::Service;
use crate::voice_lists::ascii_json;
use crate::voice_lists::language_code::LanguageCode;

/// No voice has a name or an id as long as this.
const LONGEST_VOICE: usize = 256;

/// The file of Edge+'s data folder that keeps the pick.
pub const CHOICE_FILE_NAME: &str = "voice-choice.json";

/// The pick. The reader's script tells it in this shape and is given it back so.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceChoice {
    /// Which voice it was.
    #[serde(flatten)]
    pub voice: PickedVoice,
    /// The language of the page it was picked on, of a voice that was chosen by its own language: the
    /// two may differ, and only for pages in this one that was meant.
    #[serde(
        default,
        deserialize_with = "language_if_any",
        skip_serializing_if = "Option::is_none"
    )]
    pub page_language: Option<LanguageCode>,
}

/// A voice in Edge's list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PickedVoice {
    /// One of the voices Edge+ adds, by the id a marked text carries (`google-nova`): it stays when
    /// the name the list shows changes.
    Added(String),
    /// One that Edge lists itself, by its `voiceURI`.
    Edges(String),
}

/// A page may state anything for its language: what is none doesn't cost the user the pick.
fn language_if_any<'de, Source: Deserializer<'de>>(
    source: Source,
) -> Result<Option<LanguageCode>, Source::Error> {
    let stated = Option::<String>::deserialize(source)?;
    Ok(stated.and_then(|tag| LanguageCode::of_tag(&tag)))
}

impl VoiceChoice {
    /// None when `text` names no voice that could be one.
    pub fn from_text(text: &str) -> Option<Self> {
        let choice: Self = serde_json::from_str(text).ok()?;
        choice.voice.is_plausible().then_some(choice)
    }

    /// The choice as a literal of the reader's script, in plain ASCII.
    pub fn to_literal(&self) -> Option<String> {
        ascii_json(self)
    }
}

impl PickedVoice {
    /// Whose it is of the voices Edge+ adds; none for one of Edge's own.
    pub fn service(&self) -> Option<Service> {
        let Self::Added(id) = self else {
            return None;
        };
        let mut services = Service::ALL.into_iter();
        services.find(|service| {
            id.strip_prefix(service.mark_prefix())
                .is_some_and(|own| !own.is_empty())
        })
    }

    fn is_plausible(&self) -> bool {
        let (voice, is_known_shape) = match self {
            Self::Added(id) => (id, self.service().is_some()),
            Self::Edges(uri) => (uri, !uri.is_empty()),
        };
        is_known_shape && voice.len() <= LONGEST_VOICE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pick_is_read_again_as_it_was_written() {
        for text in [
            r#"{"added":"google-nova"}"#,
            r#"{"added":"claude-buttery"}"#,
            r#"{"added":"claude-fr-a","pageLanguage":"en"}"#,
            r#"{"edges":"Microsoft Hila Online (Natural) - Hebrew (Israel)"}"#,
        ] {
            let choice = VoiceChoice::from_text(text).unwrap();
            assert_eq!(choice.to_literal().unwrap(), text);
        }
    }

    #[test]
    fn a_page_that_states_no_language_costs_no_pick() {
        for stated in [r#""english""#, r#""""#, "null"] {
            let text = format!(r#"{{"added":"claude-fr-a","pageLanguage":{stated}}}"#);
            let choice = VoiceChoice::from_text(&text).unwrap();
            assert_eq!(choice.page_language, None, "{stated}");
        }
    }

    #[test]
    fn what_names_no_voice_is_no_pick() {
        let endless = format!(r#"{{"edges":"{}"}}"#, "a".repeat(LONGEST_VOICE + 1));
        for text in [
            "",
            "null",
            r#"{"added":""}"#,
            r#"{"added":"google-"}"#,
            r#"{"added":"nova"}"#,
            r#"{"edges":""}"#,
            r#"{"other":"google-nova"}"#,
            endless.as_str(),
        ] {
            assert_eq!(VoiceChoice::from_text(text), None, "{text}");
        }
    }

    #[test]
    fn a_name_beyond_ascii_is_escaped_in_the_script() {
        let choice = VoiceChoice {
            voice: PickedVoice::Edges("Microsoft Antônio".to_owned()),
            page_language: None,
        };
        let literal = choice.to_literal().unwrap();
        assert!(literal.is_ascii(), "{literal}");
        assert_eq!(VoiceChoice::from_text(&literal), Some(choice));
    }
}
