//! What chatgpt.com is asked for: a text to be read, or the list of its voices.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::account::{ChatgptAccount, ReadAloudModel};
use super::voices::ChatgptVoiceChoice;
use crate::service_network::boundary::HttpMethod;
use crate::service_network::edge_network::ProfileNetwork;
use crate::service_network::exchange::patience::Patience;
use crate::service_network::exchange::request::HttpRequest;
use crate::service_network::exchange::response::Response;
use crate::service_network::failure::ServiceFailure;
use crate::service_network::lenient::{known_entries, known_or_none};
use crate::service_network::site::Site;
use crate::service_network::speech::TakeSound;

const SPEECH_PATH: &str = "/backend-api/read-aloud/synthesize";
const VOICES_PATH: &str = "/backend-api/settings/voices";
/// A text of the longest kind is some minutes at 20 KB a second.
const MOST_SPEECH_BYTES: usize = 64 * 1024 * 1024;
const MOST_LIST_BYTES: usize = 4 * 1024 * 1024;

const MODEL_HEADER: &str = "OAI-Read-Aloud-Model";
const CONTENT_TYPE_HEADER: &str = "Content-Type";
/// The site's own pages are HTML, so nothing but sound is taken for sound.
const SOUND_TYPES: [&str; 2] = ["audio/", "application/octet-stream"];
/// What an MP3 file begins with: a tag, or the bits that start a frame.
const TAG_MARK: [u8; 3] = *b"ID3";
const FRAME_SYNC: [u8; 2] = [0xFF, 0xE0];

#[derive(Serialize)]
struct TextToRead<'text> {
    text: &'text str,
}

/// The voices as the service returns them: any field may be missing.
#[derive(Deserialize)]
pub(super) struct ReturnedVoices {
    /// The one that is set in the account.
    #[serde(default, deserialize_with = "known_or_none")]
    pub(super) selected: Option<String>,
    /// Without it, this is no list of voices.
    #[serde(deserialize_with = "known_entries")]
    pub(super) voices: Vec<ReturnedVoice>,
}

#[derive(Deserialize)]
pub(super) struct ReturnedVoice {
    #[serde(default, deserialize_with = "known_or_none")]
    pub(super) voice: Option<String>,
    #[serde(default, deserialize_with = "known_or_none")]
    pub(super) name: Option<String>,
    #[serde(default, deserialize_with = "known_or_none")]
    pub(super) description: Option<String>,
    #[serde(default, deserialize_with = "known_or_none")]
    pub(super) accent: Option<String>,
    #[serde(default, deserialize_with = "known_or_none")]
    pub(super) gender: Option<String>,
}

/// Blocks until the list is there.
///
/// # Errors
/// When it can't be had.
pub(super) fn fetch_voices(
    network: &ProfileNetwork,
    patience: &Patience<'_>,
) -> Result<ReturnedVoices, ServiceFailure> {
    let answer = signed_in(network, patience, |account| {
        let request = HttpRequest::new(
            Site::Chatgpt,
            HttpMethod::Get,
            VOICES_PATH,
            &[],
            MOST_LIST_BYTES,
        );
        account.fetch(request, network, patience)
    })?;
    answer.json(patience)
}

/// Blocks until the service said all of `text` in `voice`.
///
/// # Errors
/// When it didn't, or `take` found the sound unfit.
pub(super) fn say(
    text: &str,
    voice: ChatgptVoiceChoice,
    network: &ProfileNetwork,
    patience: Patience<'_>,
    take: &mut TakeSound<'_>,
) -> Result<(), ServiceFailure> {
    let answer = signed_in(network, &patience, |account| {
        match voice {
            ChatgptVoiceChoice::Picked(voice) => account.set_voice(voice, network, &patience)?,
            ChatgptVoiceChoice::SetInAccount => account.leave_voice(&patience)?,
        }
        fetch_speech(text, account, network, &patience)
    })?;
    read_sound(answer, patience, take)
}

/// Has `ask` done with a sign-in. When the site turns the first one down it may just be old, and is
/// looked up once more.
fn signed_in(
    network: &ProfileNetwork,
    patience: &Patience<'_>,
    ask: impl Fn(&ChatgptAccount) -> Result<Response, ServiceFailure>,
) -> Result<Response, ServiceFailure> {
    let (accounts, profile) = network.chatgpt_accounts();
    let account = accounts.of(profile);
    let sign_in_if_needed = |account: &Arc<ChatgptAccount>| {
        if !account.is_signed_in() {
            account.sign_in(network, patience)?;
            accounts.forget_in_time(account);
        }
        Ok::<_, ServiceFailure>(())
    };
    sign_in_if_needed(&account)?;
    let answer = ask(&account);
    let is_sign_in_old = matches!(answer, Err(ServiceFailure::NotSignedIn));
    if !is_sign_in_old {
        return answer;
    }
    account.forget_sign_in();
    sign_in_if_needed(&account)?;
    ask(&account)
}

/// Blocks until the sound of `text` begins to come.
fn fetch_speech(
    text: &str,
    account: &ChatgptAccount,
    network: &ProfileNetwork,
    patience: &Patience<'_>,
) -> Result<Response, ServiceFailure> {
    let text = serde_json::to_string(&TextToRead { text })
        .map_err(|_unwritable| ServiceFailure::Unreadable)?;
    let request = HttpRequest::new(
        Site::Chatgpt,
        HttpMethod::Post,
        SPEECH_PATH,
        &[("format", "mp3")],
        MOST_SPEECH_BYTES,
    )
    .with_json(text);
    let model = account.state().model;
    let request = match model {
        Some(model) => request.with_header((MODEL_HEADER, model.name())),
        None => request,
    };
    let answer = account.fetch(request, network, patience);
    // The first answer says it, and the later texts ask for the same, as the site's do.
    account.state().model = answer.as_ref().ok().and_then(|answer| {
        let stated = answer.head.header(MODEL_HEADER);
        model.or_else(|| stated.and_then(ReadAloudModel::named))
    });
    answer
}

fn read_sound(
    mut answer: Response,
    mut patience: Patience<'_>,
    take: &mut TakeSound<'_>,
) -> Result<(), ServiceFailure> {
    let content_type = answer.head.header(CONTENT_TYPE_HEADER).unwrap_or_default();
    let is_sound = SOUND_TYPES
        .iter()
        .any(|kind| content_type.starts_with(kind));
    if !is_sound {
        return Err(ServiceFailure::Refused);
    }
    let mut start = Vec::with_capacity(TAG_MARK.len());
    while start.len() < TAG_MARK.len() {
        let Some(piece) = answer.next_piece(&patience)? else {
            let is_empty = start.is_empty();
            return Err(if is_empty {
                ServiceFailure::Closed
            } else {
                ServiceFailure::Refused
            });
        };
        start.extend_from_slice(piece.as_slice());
    }
    // Whatever the answer calls itself, only what begins like MP3 is passed on.
    if !looks_like_mp3(&start) {
        return Err(ServiceFailure::Refused);
    }
    take(&start)?;
    patience.renew();
    while let Some(piece) = answer.next_piece(&patience)? {
        take(piece.as_slice())?;
        patience.renew();
    }
    Ok(())
}

fn looks_like_mp3(start: &[u8]) -> bool {
    let [first_sync, second_sync] = FRAME_SYNC;
    let is_frame = matches!(
        start,
        [first, second, ..] if *first == first_sync && second & second_sync == second_sync
    );
    is_frame || start.starts_with(&TAG_MARK)
}
