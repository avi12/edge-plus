//! Claude's read-aloud voices.
//!
//! The service is the one behind the Read aloud button of claude.ai. It is private to Anthropic and
//! can change at any time. It speaks to somebody who is signed in to claude.ai, so Edge's own network
//! code sends the requests and adds the cookies: none is ever seen here but the one that names the
//! organization used last, and that only when the account has several that chat. A text goes there
//! only when the user picked one of these voices.

mod app_start;
pub(crate) mod identity;
mod organization;
mod speech_stream;
#[cfg(test)]
mod tests;
pub mod voice_list;
pub mod voices;

use std::time::Duration;

/// Until the first sound, or all of the list.
const PATIENCE_AT_FIRST: Duration = Duration::from_secs(5);
