//! One voice as the script in Read Aloud's page takes it, and the table of them, written as a
//! JavaScript array. A service's words are inside a script there, so every character that is not
//! plain ASCII is written as an escape.

use std::io;

use serde::Serialize;
use serde_json::ser::{Formatter, Serializer};

use super::language_code::LanguageTag;
use super::spoken_words::gender_of_word;
use super::{EnglishLocale, VoiceWords};
use crate::google::voices::Gender;
use crate::online_voices::Service;

/// One voice, as the table of Read Aloud's script has it.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableEntry {
    service: &'static str,
    name: String,
    /// What follows the name in its row. Empty when the service says nothing of the voice.
    description: String,
    /// What a marked text carries behind the mark: the service's prefix, then the voice's id.
    id: String,
    /// Left out when nobody knows; the page reads that as undefined.
    #[serde(skip_serializing_if = "Option::is_none")]
    is_female: Option<bool>,
    english: EnglishLocale,
    /// The language the service lists the voice for: the reader lists it on pages of that language.
    /// Left out when the service states none.
    #[serde(skip_serializing_if = "Option::is_none")]
    language: Option<LanguageTag>,
    /// Whether it is listed on pages of other languages too, its language ending its name for the
    /// box's list of languages ([`Service::has_language_list`]).
    has_language_list: bool,
    /// Whether the voice is known to read other languages too.
    reads_any_language: bool,
    /// For the voice set in the account only, in which the service reads until another is picked: the
    /// id a marked text carries to be read in whichever is set there. The reader goes over to it when
    /// the voice that was picked is gone.
    #[serde(skip_serializing_if = "Option::is_none")]
    account_voice_id: Option<String>,
    /// What ends its name in the list ([`Service::name_tag`]).
    tag: &'static str,
}

impl TableEntry {
    /// A voice of `service` with the id it knows it by, of which nothing else is known.
    pub(crate) fn new(service: Service, id: &str, name: String) -> Self {
        Self {
            service: service.name(),
            name,
            description: String::new(),
            id: format!("{}{id}", service.mark_prefix()),
            is_female: None,
            english: EnglishLocale::default(),
            language: None,
            has_language_list: service.has_language_list(),
            reads_any_language: false,
            account_voice_id: None,
            tag: service.name_tag(),
        }
    }

    pub(crate) fn with_words(self, words: &VoiceWords<'_>) -> Self {
        Self {
            description: words.row(),
            is_female: gender_of_word(words.gender).map(|gender| gender == Gender::Female),
            ..self
        }
    }

    pub(crate) fn with_languages(self, english: EnglishLocale, reads_any_language: bool) -> Self {
        Self {
            english,
            reads_any_language,
            ..self
        }
    }

    pub(crate) fn with_stated_language(self, language: Option<LanguageTag>) -> Self {
        Self { language, ..self }
    }

    /// It is the voice set in the account; `id` asks for that one, whichever it is by then.
    pub(crate) fn set_in_account(self, service: Service, id: &str) -> Self {
        Self {
            account_voice_id: Some(format!("{}{id}", service.mark_prefix())),
            ..self
        }
    }

    /// Its place in the list: by name, so that it stays when the service's own order changes.
    fn place(&self) -> (&str, Option<&LanguageTag>, &str) {
        (&self.name, self.language.as_ref(), &self.id)
    }
}

/// Writes what isn't ASCII as `\uXXXX`, a character beyond the first plane as its two halves.
struct AsciiFormatter;

impl Formatter for AsciiFormatter {
    fn write_string_fragment<Writer: ?Sized + io::Write>(
        &mut self,
        writer: &mut Writer,
        fragment: &str,
    ) -> io::Result<()> {
        let mut plain_start = 0;
        for (place, character) in fragment.char_indices() {
            if character.is_ascii() {
                continue;
            }
            writer.write_all(
                fragment
                    .get(plain_start..place)
                    .unwrap_or_default()
                    .as_bytes(),
            )?;
            let mut halves = [0; 2];
            for half in character.encode_utf16(&mut halves) {
                write!(writer, "\\u{half:04x}")?;
            }
            plain_start = place + character.len_utf8();
        }
        writer.write_all(fragment.get(plain_start..).unwrap_or_default().as_bytes())
    }
}

/// `value` as a literal of a script, in plain ASCII. None when it can't be written.
pub(crate) fn ascii_json<Value: Serialize + ?Sized>(value: &Value) -> Option<String> {
    let mut written = Vec::new();
    let mut serializer = Serializer::with_formatter(&mut written, AsciiFormatter);
    value.serialize(&mut serializer).ok()?;
    String::from_utf8(written).ok()
}

/// The entries by name, as a JavaScript array in plain ASCII. `[]` for none.
pub(super) fn array_of(mut entries: Vec<TableEntry>) -> String {
    entries.sort_unstable_by(|one, other| one.place().cmp(&other.place()));
    ascii_json(&entries).unwrap_or_else(|| "[]".to_owned())
}
