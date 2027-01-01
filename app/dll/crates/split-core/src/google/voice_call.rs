//! Asks gemini.google.com for the voices as Gemini's own picker does, with batched calls in one
//! request, and for nothing else: no voice is picked, no setting written, no text sent.

use serde::Serialize;

use super::app_page::{AppPage, fetch_from_site};
use super::voice_reply::{LIST_CALL, answer_lines};
use crate::service_network::boundary::HttpMethod;
use crate::service_network::edge_network::ProfileNetwork;
use crate::service_network::exchange::patience::Patience;
use crate::service_network::exchange::request::HttpRequest;
use crate::service_network::failure::ServiceFailure;
use crate::service_network::secrets::SecretBytes;
use crate::service_network::site::Site;
use crate::voice_lists::language_code::LanguageTag;

#[cfg(test)]
mod tests;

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
    fn read(page: &AppPage) -> Option<Self> {
        let text = |name| page.value(name).unwrap_or_default();
        Some(Self {
            request_token: page.request_token()?,
            session: text(page_name::SESSION),
            build: text(page_name::BUILD),
            language: LanguageTag::try_from(text(page_name::LANGUAGE)).ok(),
        })
    }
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

/// Blocks until the lists for Gemini's own language and for each of `wanted` are there, for the
/// account that `page` is of: the lines of the answer that hold them. Whatever else came with them could hold a token.
///
/// # Errors
/// When nobody is signed in, or the site gives no list.
pub(super) fn fetch_lists(
    network: &ProfileNetwork,
    page: &AppPage,
    wanted: &[LanguageTag],
    patience: &Patience<'_>,
) -> Result<Vec<String>, ServiceFailure> {
    let values = PageValues::read(page).ok_or(ServiceFailure::NotSignedIn)?;
    let languages = languages_to_ask_for(values.language.as_ref(), wanted);
    let words_in = languages.first().map_or(ENGLISH, LanguageTag::as_str);
    let query = [
        ("rpcids", LIST_CALL),
        ("source-path", &page.path()),
        ("bl", &values.build),
        ("f.sid", &values.session),
        ("hl", words_in),
        ("rt", "c"),
    ];
    let call = HttpRequest::new(
        Site::Gemini,
        HttpMethod::Post,
        &page.account().path(CALL_PATH),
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
