//! What is said to the speech service and what it answers.
//!
//! The field numbers were read from the code of Gemini's page; the names are ours.

use super::super::voices::GoogleVoiceId;
use super::protobuf::{Field, Message, MessageWriter};
use crate::speech::SpeechSeconds;

/// Gemini's page asks for "beyond-a2a-narrator" instead, which sends no word timings.
const SERVICE: &str = "synthesizer";
/// The page's own name for itself. Without it the service wants to be told the language, and with it
/// finds out from the text.
const APP_ID: &str = "bard";
const CLIENT_NAME: &str = "bard-web";
const MP3: u64 = 8;
const WORD_TIMINGS: u64 = 1;

/// The fields of each message, with their numbers.
macro_rules! message_fields {
    ($($(#[$doc:meta])* $message:ident { $($field:ident = $number:literal,)+ })+) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy)]
        enum $message {
            $($field,)+
        }

        impl From<$message> for Field {
            fn from(field: $message) -> Self {
                Self(match field {
                    $($message::$field => $number,)+
                })
            }
        }
    )+};
}

message_fields! {
    /// What a request says.
    RequestField {
        Service = 1,
        IsEndOfData = 3,
        ClientInfo = 294_000,
        SpeechRequest = 27_801_516,
    }

    /// Who asks.
    ClientInfoField {
        AppId = 2,
        ClientName = 16,
    }

    /// What to speak, and how.
    SpeechRequestField {
        Text = 1,
        Voice = 4,
        AudioEncoding = 10,
        Timings = 31,
    }

    /// What an answer says.
    ReplyField {
        Status = 1,
        ErrorCode = 2,
        Speech = 28_599_812,
    }

    /// A piece of the speech.
    SpeechField {
        Audio = 1,
        IsEndOfData = 2,
        Timing = 5,
        Speaker = 6,
    }

    /// What is said of the voice that speaks.
    SpeakerField {
        Gender = 4,
    }

    /// One end of a word.
    TimingField {
        Position = 2,
        Kind = 3,
        Seconds = 4,
    }

    /// A place in the text.
    PositionField {
        Character = 3,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReplyStatus {
    Done,
    Error,
}

impl ReplyStatus {
    fn from_wire(status: u64) -> Option<Self> {
        match status {
            1 => Some(Self::Done),
            2 => Some(Self::Error),
            _ => None,
        }
    }
}

/// The messages that ask for `text` to be spoken, always at normal speed: the service ignores a
/// rate.
pub fn speech_messages(text: &str, voice: GoogleVoiceId) -> [Vec<u8>; 3] {
    let client_info = MessageWriter::default()
        .text(ClientInfoField::AppId, APP_ID)
        .text(ClientInfoField::ClientName, CLIENT_NAME)
        .into_bytes();
    let speech = MessageWriter::default()
        .text(SpeechRequestField::Text, text)
        .text(SpeechRequestField::Voice, voice.as_str())
        .number(SpeechRequestField::AudioEncoding, MP3)
        .number(SpeechRequestField::Timings, WORD_TIMINGS)
        .into_bytes();
    [
        MessageWriter::default()
            .text(RequestField::Service, SERVICE)
            .block(RequestField::ClientInfo, &client_info)
            .into_bytes(),
        MessageWriter::default()
            .block(RequestField::SpeechRequest, &speech)
            .into_bytes(),
        MessageWriter::default()
            .number(RequestField::IsEndOfData, 1)
            .into_bytes(),
    ]
}

/// Which end of a word a mark is at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum MarkKind {
    /// Where it starts.
    #[default]
    Start,
    /// Where it ends.
    End,
}

impl MarkKind {
    fn from_wire(kind: u64) -> Option<Self> {
        match kind {
            1 => Some(Self::Start),
            2 => Some(Self::End),
            _ => None,
        }
    }
}

/// Counts the whole characters of a text, an emoji as one, unlike the UTF-16 units used elsewhere.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CharacterIndex(pub(crate) u64);

/// One end of a word: which character it is at, and when.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct WordMark {
    /// Which end.
    pub(crate) kind: MarkKind,
    /// The character it is at.
    pub(crate) character: CharacterIndex,
    /// When, from the start of the speech.
    pub(crate) seconds: SpeechSeconds,
}

/// One answer of the service.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Reply<'a> {
    /// MP3, a view into the bytes the reply was read from; often empty.
    pub(crate) audio: &'a [u8],
    /// The end of a word it tells of.
    pub(crate) mark: Option<WordMark>,
    /// Google's word for the gender of the voice, if it says one.
    pub(crate) gender: Option<&'a str>,
    /// Nothing comes after it.
    pub(crate) is_last: bool,
    /// The service turned the text down.
    pub(crate) error_code: Option<u64>,
}

fn read_gender<'a>(speech: &Message<'a>) -> Option<&'a str> {
    let speaker = speech.child(SpeechField::Speaker)?;
    str::from_utf8(speaker.block(SpeakerField::Gender)?).ok()
}

fn read_mark(timing: &Message) -> Option<WordMark> {
    let position = timing.child(TimingField::Position)?;
    let kind = MarkKind::from_wire(timing.number(TimingField::Kind)?)?;
    let character = position
        .number(PositionField::Character)
        .map_or_default(CharacterIndex);
    let seconds = timing.real(TimingField::Seconds).unwrap_or_default();
    let is_timed = seconds.is_finite() && seconds >= 0.0;
    is_timed.then_some(WordMark {
        kind,
        character,
        seconds: SpeechSeconds(seconds),
    })
}

/// Nothing when the bytes are no reply.
pub(crate) fn read_reply(bytes: &[u8]) -> Option<Reply<'_>> {
    let message = Message::parse(bytes)?;
    let speech = message.child(ReplyField::Speech)?;
    let timing = speech.child(SpeechField::Timing)?;

    let status = message
        .number(ReplyField::Status)
        .and_then(ReplyStatus::from_wire);
    let is_end_of_data = speech.number(SpeechField::IsEndOfData).unwrap_or_default() != 0;
    let is_turned_down = status == Some(ReplyStatus::Error);
    Some(Reply {
        audio: speech.block(SpeechField::Audio).unwrap_or_default(),
        mark: read_mark(&timing),
        gender: read_gender(&speech),
        is_last: is_end_of_data || status == Some(ReplyStatus::Done),
        error_code: is_turned_down
            .then(|| message.number(ReplyField::ErrorCode).unwrap_or_default()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply_with(speech: &[u8]) -> Vec<u8> {
        MessageWriter::default()
            .block(ReplyField::Speech, speech)
            .into_bytes()
    }

    fn mark_with(kind: u64, character: u64, seconds: f64) -> Vec<u8> {
        /// Field 4 as 64 bits, which the writer has no use for.
        const SECONDS_TAG: u8 = 0x21;
        let position = MessageWriter::default()
            .number(PositionField::Character, character)
            .into_bytes();
        let mut timing = MessageWriter::default()
            .block(TimingField::Position, &position)
            .number(TimingField::Kind, kind)
            .into_bytes();
        timing.push(SECONDS_TAG);
        timing.extend(seconds.to_le_bytes());
        reply_with(
            &MessageWriter::default()
                .block(SpeechField::Timing, &timing)
                .into_bytes(),
        )
    }

    #[test]
    fn reads_sound_and_the_end_of_the_data() {
        let speaker = MessageWriter::default()
            .text(SpeakerField::Gender, "female")
            .into_bytes();
        let speech = MessageWriter::default()
            .text(SpeechField::Audio, "mp3")
            .number(SpeechField::IsEndOfData, 1)
            .block(SpeechField::Speaker, &speaker)
            .into_bytes();
        let expected = Reply {
            audio: b"mp3",
            gender: Some("female"),
            is_last: true,
            ..Reply::default()
        };
        assert_eq!(read_reply(&reply_with(&speech)), Some(expected));
        assert_eq!(read_reply(&[]), Some(Reply::default()), "an empty reply");
    }

    #[test]
    fn reads_the_marks_of_a_word() {
        let start = WordMark {
            kind: MarkKind::Start,
            character: CharacterIndex(7),
            seconds: SpeechSeconds(0.25),
        };
        let end = WordMark {
            kind: MarkKind::End,
            ..start
        };
        assert_eq!(
            read_reply(&mark_with(1, 7, 0.25)).unwrap().mark,
            Some(start)
        );
        assert_eq!(read_reply(&mark_with(2, 7, 0.25)).unwrap().mark, Some(end));
    }

    #[test]
    fn skips_marks_that_say_nothing() {
        for (kind, seconds) in [
            (0, 1.0),
            (3, 1.0),
            (1, -1.0),
            (1, f64::NAN),
            (1, f64::INFINITY),
        ] {
            assert_eq!(
                read_reply(&mark_with(kind, 7, seconds)),
                Some(Reply::default())
            );
        }
    }

    #[test]
    fn tells_a_text_turned_down_from_one_that_is_done() {
        let done = MessageWriter::default()
            .number(ReplyField::Status, 1)
            .into_bytes();
        assert_eq!(
            read_reply(&done),
            Some(Reply {
                is_last: true,
                ..Reply::default()
            })
        );
        let bare = MessageWriter::default()
            .number(ReplyField::Status, 2)
            .into_bytes();
        assert_eq!(
            read_reply(&bare),
            Some(Reply {
                error_code: Some(0),
                ..Reply::default()
            })
        );
        let coded = MessageWriter::default()
            .number(ReplyField::Status, 2)
            .number(ReplyField::ErrorCode, 13)
            .into_bytes();
        assert_eq!(
            read_reply(&coded),
            Some(Reply {
                error_code: Some(13),
                ..Reply::default()
            })
        );
    }

    #[test]
    fn rejects_bytes_that_are_no_reply() {
        assert_eq!(read_reply(&[0x08]), None);
        assert_eq!(
            read_reply(&reply_with(&[0x08])),
            None,
            "speech that cannot be read"
        );
    }
}
