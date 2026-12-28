//! The id a service knows one of its voices by, when only the service says which there are.

use std::fmt;

use serde::{Deserialize, Serialize, Serializer};

/// More than any id seen; they are short words.
const LONGEST_ID: usize = 32;

/// ASCII letters, digits, `-` and `_`. Which service's it is, the types around it say.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(try_from = "String")]
pub struct ServiceVoiceId {
    /// Zeros behind the id.
    characters: [u8; LONGEST_ID],
}

impl ServiceVoiceId {
    /// None for what can't be an id.
    pub fn new(id: &str) -> Option<Self> {
        let is_id_character =
            |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_');
        let is_id = !id.is_empty() && id.bytes().all(is_id_character);
        if !is_id {
            return None;
        }
        let mut characters = [0; LONGEST_ID];
        characters
            .get_mut(..id.len())?
            .copy_from_slice(id.as_bytes());
        Some(Self { characters })
    }

    /// As the service writes it.
    pub fn as_str(&self) -> &str {
        let text = str::from_utf8(&self.characters).unwrap_or_default();
        text.trim_end_matches('\0')
    }
}

/// A text that can't be a voice's id.
#[derive(Debug)]
pub struct NotAVoiceId;

impl fmt::Display for NotAVoiceId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("not the id of a voice")
    }
}

impl TryFrom<String> for ServiceVoiceId {
    type Error = NotAVoiceId;

    fn try_from(id: String) -> Result<Self, NotAVoiceId> {
        Self::new(&id).ok_or(NotAVoiceId)
    }
}

impl fmt::Debug for ServiceVoiceId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "ServiceVoiceId({})", self.as_str())
    }
}

impl Serialize for ServiceVoiceId {
    fn serialize<Target: Serializer>(&self, target: Target) -> Result<Target::Ok, Target::Error> {
        target.serialize_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_a_short_word() {
        let longest = "x".repeat(LONGEST_ID);
        for id in ["cove", "voice_2-b", &longest] {
            assert_eq!(ServiceVoiceId::new(id).unwrap().as_str(), id);
        }
        for id in ["", "a b", "a\0", "\u{E9}", &"x".repeat(LONGEST_ID + 1)] {
            assert_eq!(ServiceVoiceId::new(id), None, "{id:?}");
        }
    }
}
