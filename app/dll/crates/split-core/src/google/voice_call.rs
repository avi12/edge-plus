//! Asks gemini.google.com for the voices as Gemini's own picker does, with batched calls in one
//! request, and for nothing else: no voice is picked, no setting written, no text sent.

use serde::Serialize;

use super::voice_reply::{LIST_CALL, answer_lines};
use crate::service_network::boundary::HttpMethod;
use crate::service_network::edge_network::ProfileNetwork;
use crate::service_network::exchange::patience::Patience;
use crate::service_network::exchange::request::HttpRequest;
use crate::service_network::exchange::response::Response;
use crate::service_network::failure::ServiceFailure;
use crate::service_network::secrets::SecretBytes;
use crate::service_network::site::Site;
use crate::voice_lists::language_code::LanguageTag;

#[cfg(test)]
mod tests;

/// The site's app, which holds what its calls have to carry.
const APP_PATH: &str = "/app";
/// It has less than one.
const MOST_APP_BYTES: usize = 8 * 1024 * 1024;
const CALL_PATH: &str = "/_/BardChatUi/data/batchexecute";
const MOST_ANSWER_BYTES: usize = 16 * 1024 * 1024;

const ENGLISH: &str = "en";
/// Only for America's English does Google name the accent of a voice that has another, and there it
/// leaves out a word that it has for everybody's. So English is asked for as both.
const ENGLISHES: [&str; 2] = [ENGLISH, "en-US"];
/// Without this Google leaves two voices out of the list for each language.
const IS_EVERY_VOICE_LISTED: bool = true;

/// The values of the app's page, by the names Google gives them.
mod page_name {
    /// There for a signed-in account only.
    pub(super) const REQUEST_TOKEN: &str = "SNlM0e";
    pub(super) const SESSION: &str = "FdrFJe";
    pub(super) const BUILD: &str = "cfb2h";
    pub(super) const LANGUAGE: &str = "TuX5cc";
}

/// What a call has to carry. It has no `Debug` that could print the token, which goes nowhere but back
/// to the site.
struct PageValues {
    request_token: SecretBytes,
    session: String,
    build: String,
    language: Option<LanguageTag>,
}

impl PageValues {
    /// None when nobody is signed in.
    fn read(page: &[u8]) -> Option<Self> {
        let text = |name| value_in(page, name).unwrap_or_default();
        Some(Self {
            request_token: value_in(page, page_name::REQUEST_TOKEN)
                .filter(|token| !token.is_empty())?
                .into(),
            session: text(page_name::SESSION),
            build: text(page_name::BUILD),
            language: LanguageTag::try_from(text(page_name::LANGUAGE)).ok(),
        })
    }
}

/// The text that the page's script calls `name`.
fn value_in(page: &[u8], name: &str) -> Option<String> {
    let marker = format!("\"{name}\":");
    let start = page
        .windows(marker.len())
        .position(|window| window == marker.as_bytes())?;
    let rest = page.get(start + marker.len()..)?;
    let mut texts = serde_json::Deserializer::from_slice(rest).into_iter::<String>();
    texts.next()?.ok()
}

/// One call: what it is, its arguments as JSON, nothing, and its number.
#[derive(Serialize)]
struct Call<'call>(&'call str, String, Option<()>, String);

/// The words that describe a voice are in the language it is listed for. So the list is asked for in
/// Gemini's own language, as its picker does, and then in each other one of `wanted`; in English when
/// there is none.
fn languages_to_ask_for(gemini: Option<&LanguageTag>, wanted: &[LanguageTag]) -> Vec<LanguageTag> {
    let mut asked = Vec::new();
    let mut known = Vec::new();
    for tag in gemini.into_iter().chain(wanted) {
        let language = tag.language();
        if !known.contains(&language) {
            known.push(language);
            asked.push(tag.clone());
        }
    }
    if asked.is_empty() {
        asked.extend(LanguageTag::try_from(ENGLISH.to_owned()));
    }
    asked
}

fn calls_for(languages: &[LanguageTag]) -> Result<String, ServiceFailure> {
    let is_english = |tag: &LanguageTag| tag.as_str().split('-').next() == Some(ENGLISH);
    let tags = languages.iter().flat_map(|tag| {
        if is_english(tag) {
            ENGLISHES.to_vec()
        } else {
            vec![tag.as_str()]
        }
    });
    let calls = tags.enumerate().map(|(i, tag)| {
        let arguments = serde_json::to_string(&(tag, IS_EVERY_VOICE_LISTED))?;
        Ok(Call(LIST_CALL, arguments, None, (i + 1).to_string()))
    });
    let calls: serde_json::Result<Vec<Call<'_>>> = calls.collect();
    calls
        .and_then(|calls| serde_json::to_string(&[calls]))
        .map_err(|_unwritable| ServiceFailure::Unreadable)
}

fn fetch_from_site(
    network: &ProfileNetwork,
    request: &HttpRequest,
    patience: &Patience<'_>,
) -> Result<Response, ServiceFailure> {
    let response = network.fetch(request, patience)?;
    response.head.check(|_status| ServiceFailure::Refused)?;
    Ok(response)
}

/// Blocks until the lists for Gemini's own language and for each of `wanted` are there: the lines of
/// the answer that hold them. Whatever else came with them could hold a token.
///
/// # Errors
/// When nobody is signed in, or the site gives no list.
pub(super) fn fetch_lists(
    network: &ProfileNetwork,
    wanted: &[LanguageTag],
    patience: &Patience<'_>,
) -> Result<Vec<String>, ServiceFailure> {
    let app = HttpRequest::new(Site::Gemini, HttpMethod::Get, APP_PATH, &[], MOST_APP_BYTES);
    let page = fetch_from_site(network, &app, patience)?.whole(patience)?;
    let values = PageValues::read(page.as_slice()).ok_or(ServiceFailure::NotSignedIn)?;
    drop(page);

    let languages = languages_to_ask_for(values.language.as_ref(), wanted);
    let words_in = languages.first().map_or(ENGLISH, LanguageTag::as_str);
    let query = [
        ("rpcids", LIST_CALL),
        ("source-path", APP_PATH),
        ("bl", &values.build),
        ("f.sid", &values.session),
        ("hl", words_in),
        ("rt", "c"),
    ];
    let call = HttpRequest::new(
        Site::Gemini,
        HttpMethod::Post,
        CALL_PATH,
        &query,
        MOST_ANSWER_BYTES,
    )
    .with_form(&[
        ("f.req", &calls_for(&languages)?),
        ("at", values.request_token.as_text()),
    ]);
    let answer = fetch_from_site(network, &call, patience)?.whole(patience)?;
    let lines = answer_lines(answer.as_text());
    if lines.is_empty() {
        return Err(ServiceFailure::Refused);
    }
    Ok(lines)
}
