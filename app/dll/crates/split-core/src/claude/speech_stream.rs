//! The connection that a text goes through and comes back as sound.

use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};

use super::organization::{OrganizationId, find_organization};
use super::voices::ClaudeVoiceId;
use crate::service_network::edge_network::ProfileNetwork;
use crate::service_network::exchange::patience::Patience;
use crate::service_network::exchange::request::SocketAddress;
use crate::service_network::exchange::socket::{Socket, SocketNews};
use crate::service_network::failure::ServiceFailure;
use crate::service_network::site::Site;
use crate::service_network::speech::TakeSound;

const STREAM_PATH: &str = "/api/ws/text_to_speech/text_stream";
/// A text of the longest kind is a minute or two at 4 KB a second.
const MOST_BYTES: usize = 32 * 1024 * 1024;
/// Who makes the speech, as claude.ai names it.
const SPEECH_BACKEND: (&str, &str) = ("speech_backend", "claudeai-speech");
/// How the service ends a connection that all was said through.
const CLOSED_NORMALLY: i32 = 1000;
/// How it ends one that names a backend it doesn't know.
const CLOSED_FOR_UNKNOWN_BACKEND: i32 = 4421;
/// The kind of error of an account that asked for too much.
const RATE_LIMIT_ERROR: &str = "rate_limit_error";

/// What is sent.
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ToService<'text> {
    TextChunk { text: &'text str },
    CloseStream,
}

/// What comes back beside the sound.
#[derive(Deserialize)]
#[serde(tag = "type")]
enum FromService {
    SpeechComplete,
    SpeechError {
        /// Stands there when the account reached one.
        limit: Option<IgnoredAny>,
    },
    #[serde(rename = "error")]
    Error {
        error: Option<ErrorKind>,
    },
    #[serde(other)]
    SomethingElse,
}

#[derive(Deserialize)]
struct ErrorKind {
    #[serde(rename = "type")]
    name: Option<String>,
}

/// How a connection ended that didn't fail.
#[derive(Clone, Copy, PartialEq, Eq)]
enum StreamEnd {
    Said,
    UnknownBackend,
}

/// Blocks until the service said all of `text` in `voice`. Each piece that `take` gets is a packet.
///
/// # Errors
/// When it didn't, or `take` found the sound unfit.
pub(super) fn say(
    text: &str,
    voice: ClaudeVoiceId,
    network: &ProfileNetwork,
    mut patience: Patience<'_>,
    take: &mut TakeSound<'_>,
) -> Result<(), ServiceFailure> {
    let organization = find_organization(network, &patience)?;
    let named = address_of(voice, &organization, Some(SPEECH_BACKEND));
    let mut connection = network.connect(&named, &patience)?;
    if say_through(&mut connection, text, &mut patience, take)? == StreamEnd::Said {
        return Ok(());
    }
    // claude.ai itself then asks again without naming the backend.
    drop(connection);
    let unnamed = address_of(voice, &organization, None);
    let mut connection = network.connect(&unnamed, &patience)?;
    match say_through(&mut connection, text, &mut patience, take)? {
        StreamEnd::Said => Ok(()),
        StreamEnd::UnknownBackend => Err(ServiceFailure::Refused),
    }
}

fn address_of(
    voice: ClaudeVoiceId,
    organization: &OrganizationId,
    backend: Option<(&str, &str)>,
) -> SocketAddress {
    let mut query = vec![
        ("output_format", "opus_48000_32"),
        ("voice", voice.as_str()),
        ("tts_speed", "1.00"),
        ("client_platform", "web_claude_ai"),
    ];
    query.extend(backend);
    query.push(("organization_uuid", organization.as_str()));
    SocketAddress::new(Site::Claude, STREAM_PATH, &query, MOST_BYTES)
}

/// The text leaves once the connection is open, if somebody still waits for it.
fn say_through(
    connection: &mut Socket,
    text: &str,
    patience: &mut Patience<'_>,
    take: &mut TakeSound<'_>,
) -> Result<StreamEnd, ServiceFailure> {
    let mut has_sound = false;
    loop {
        match connection.next(patience)? {
            SocketNews::Opened => {
                for message in [ToService::TextChunk { text }, ToService::CloseStream] {
                    let message = serde_json::to_string(&message)
                        .map_err(|_unwritable| ServiceFailure::Unreadable)?;
                    connection.send_text(&message, patience)?;
                }
            }
            SocketNews::Binary(packet) => {
                has_sound = true;
                take(packet.as_slice())?;
                patience.renew();
            }
            SocketNews::Text(message) => {
                // One that can't be read says nothing we know.
                if let Ok(message) = serde_json::from_slice(message.as_slice())
                    && let Some(end) = end_in(&message)
                {
                    return end.map(|()| StreamEnd::Said);
                }
            }
            SocketNews::Closed(code) => {
                let is_backend_unknown = code == CLOSED_FOR_UNKNOWN_BACKEND && !has_sound;
                if is_backend_unknown {
                    return Ok(StreamEnd::UnknownBackend);
                }
                let is_lost = has_sound || code == CLOSED_NORMALLY;
                return Err(if is_lost {
                    ServiceFailure::Closed
                } else {
                    ServiceFailure::Refused
                });
            }
        }
    }
}

/// How the speech ended, if `message` says that it did.
fn end_in(message: &FromService) -> Option<Result<(), ServiceFailure>> {
    let is_limit = match message {
        FromService::SpeechComplete => return Some(Ok(())),
        FromService::SomethingElse => return None,
        FromService::SpeechError { limit } => limit.is_some(),
        FromService::Error { error } => {
            let name = error.as_ref().and_then(|error| error.name.as_deref());
            name == Some(RATE_LIMIT_ERROR)
        }
    };
    Some(Err(if is_limit {
        ServiceFailure::LimitReached
    } else {
        ServiceFailure::Refused
    }))
}
