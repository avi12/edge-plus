//! The voice the user last picked in a reader. Edge saves a pick for each language of a page and
//! writes one of Microsoft's over it when the voice is missing for a moment; Edge+ keeps the pick
//! itself and the reader's script puts it back over Edge's own, for as long as Edge+ runs.

use serde::{Deserialize, Serialize};

use crate::online_voices::Service;
use crate::voice_lists::ascii_json;

/// No voice has a name or an id as long as this.
const LONGEST_VOICE: usize = 256;

/// The file of Edge+'s data folder that keeps the pick.
pub const CHOICE_FILE_NAME: &str = "voice-choice.json";

/// Which voice it was. The reader's script tells it in this shape and is given it back so.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VoiceChoice {
    /// One of the voices Edge+ adds, by the id a marked text carries (`google-nova`): it stays when
    /// the name the list shows changes.
    Added(String),
    /// One that Edge lists itself, by its `voiceURI`.
    Edges(String),
}

impl VoiceChoice {
    /// None when `text` names no voice that could be one.
    pub fn from_text(text: &str) -> Option<Self> {
        let choice: Self = serde_json::from_str(text).ok()?;
        choice.is_plausible().then_some(choice)
    }

    /// The choice as a literal of the reader's script, in plain ASCII.
    pub fn to_literal(&self) -> Option<String> {
        ascii_json(self)
    }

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
            r#"{"edges":"Microsoft Hila Online (Natural) - Hebrew (Israel)"}"#,
        ] {
            let choice = VoiceChoice::from_text(text).unwrap();
            assert_eq!(choice.to_literal().unwrap(), text);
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
        let choice = VoiceChoice::Edges("Microsoft Antônio".to_owned());
        let literal = choice.to_literal().unwrap();
        assert!(literal.is_ascii(), "{literal}");
        assert_eq!(VoiceChoice::from_text(&literal), Some(choice));
    }
}
