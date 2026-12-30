//! Gemini's reply to a call for its voices (`ehqUIc`, `GetAvailableVoices`), as the endpoint for
//! batched calls frames it: lines of JSON rows, the answer a text of JSON inside one of them.

use serde::Deserialize;
use serde::de::IgnoredAny;

use super::voice_list::ServerVoice;
use super::voices::GoogleVoiceId;
use crate::service_network::failure::ServiceFailure;
use crate::voice_lists::kept_words;
use crate::voice_lists::language_code::LanguageCode;

/// The id of the call that lists the voices.
pub(super) const LIST_CALL: &str = "ehqUIc";
/// The tag of the row that holds a call's answer.
const ANSWER_ROW_TAG: &str = "wrb.fr";
/// The status of a call that needs somebody to be signed in: gRPC's `PERMISSION_DENIED`.
const PERMISSION_DENIED: i64 = 7;

/// A value of a row. The rows are lists without names, and Google adds to their ends, so each is
/// read on its own and one of another kind spoils only itself.
#[derive(Deserialize)]
#[serde(untagged)]
enum Cell {
    Text(String),
    Number(i64),
    List(Vec<Self>),
    Other(IgnoredAny),
}

impl Cell {
    fn into_text(self) -> Option<String> {
        match self {
            Self::Text(text) => Some(text),
            Self::Number(_) | Self::List(_) | Self::Other(_) => None,
        }
    }
}

/// The lines of `reply` that hold an answer.
pub(super) fn answer_lines(reply: &str) -> Vec<String> {
    let start = format!(r#"[["{ANSWER_ROW_TAG}","{LIST_CALL}","#);
    let lines = reply.lines().filter(|line| line.starts_with(&start));
    lines.map(str::to_owned).collect()
}

/// The voices in `lines`, which have a list for each language that was asked for, in the server's
/// order. A voice of another shape is left out, and so is a language the server has no list for.
///
/// # Errors
/// When there is no list in them.
pub(super) fn read_voices<'line>(
    lines: impl IntoIterator<Item = &'line str>,
) -> Result<Vec<ServerVoice>, ServiceFailure> {
    let mut lists = Vec::new();
    let mut failure = ServiceFailure::Unreadable;
    for answer in lines.into_iter().filter_map(answer_in) {
        match answer.and_then(|text| voices_in(&text)) {
            Ok(voices) => lists.push(voices),
            Err(reason) => failure = reason,
        }
    }
    if lists.is_empty() {
        return Err(failure);
    }
    Ok(lists.into_iter().flatten().collect())
}

fn voices_in(answer: &str) -> Result<Vec<ServerVoice>, ServiceFailure> {
    let parts: Vec<Cell> =
        serde_json::from_str(answer).map_err(|_unreadable| ServiceFailure::Unreadable)?;
    let Some(Cell::List(voices)) = parts.into_iter().next() else {
        return Err(ServiceFailure::Unreadable);
    };
    Ok(voices.into_iter().filter_map(read_voice).collect())
}

/// The text of the answer, when `line` has the row that holds it.
fn answer_in(line: &str) -> Option<Result<String, ServiceFailure>> {
    let rows: Vec<Cell> = serde_json::from_str(line).ok()?;
    rows.into_iter().find_map(|row| {
        let Cell::List(row) = row else {
            return None;
        };
        // [tag, call, answer, null, null, [status], ...]
        let [Cell::Text(tag), Cell::Text(call), answer, rest @ ..] = row.as_slice() else {
            return None;
        };
        let is_answer = tag == ANSWER_ROW_TAG && call == LIST_CALL;
        is_answer.then(|| match answer {
            Cell::Text(text) => Ok(text.clone()),
            Cell::Number(_) | Cell::List(_) | Cell::Other(_) => Err(failure_of(rest)),
        })
    })
}

fn failure_of(rest: &[Cell]) -> ServiceFailure {
    let [_, _, Cell::List(status), ..] = rest else {
        return ServiceFailure::Refused;
    };
    match status.first() {
        Some(Cell::Number(PERMISSION_DENIED)) => ServiceFailure::NotSignedIn,
        _ => ServiceFailure::Refused,
    }
}

/// `[id, language, name, description, [samples], gender, closing line, whether it is the voice in
/// use, false]`. None without an id to ask for or a name to show.
fn read_voice(voice: Cell) -> Option<ServerVoice> {
    let Cell::List(cells) = voice else {
        return None;
    };
    let mut cells = cells.into_iter();
    let mut next_text = || cells.next().and_then(Cell::into_text);
    let server_id = GoogleVoiceId::new(&next_text()?)?;
    let language = next_text().and_then(|tag| LanguageCode::of_tag(&tag));
    let name = kept_words(next_text())?;
    let description = kept_words(next_text());
    let _samples = next_text();
    let gender = kept_words(next_text());
    Some(ServerVoice {
        server_id,
        name,
        description,
        gender,
        language,
    })
}
