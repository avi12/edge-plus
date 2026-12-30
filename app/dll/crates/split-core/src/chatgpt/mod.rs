//! `ChatGPT`'s read-aloud voices.
//!
//! The service is the one behind the Read aloud button of chatgpt.com. It is private to `OpenAI` and
//! can change at any time. It speaks to somebody who is signed in to chatgpt.com, so Edge's own
//! network code sends the requests and adds the cookies, which are never seen here. The account's
//! access token is: it is kept for a minute, wiped then, and goes nowhere but back to chatgpt.com.
//! A text goes there only when the user picked one of these voices.
//!
//! The service reads in the voice that is set in the account, so the picked one is set there first.
//! Nothing here changes another setting, sends a chat message or answers a challenge.

mod account;
pub(crate) mod accounts;
pub(crate) mod identity;
pub mod mp3_frames;
mod read_aloud;
#[cfg(test)]
mod tests;
mod voice_change;
pub mod voices;

use std::time::Duration;

/// Until the first sound, or all of the list.
const PATIENCE_AT_FIRST: Duration = Duration::from_secs(10);
