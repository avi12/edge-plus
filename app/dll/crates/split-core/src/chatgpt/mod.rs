//! `ChatGPT`'s read-aloud voices.
//!
//! The service is the one behind the Read aloud button of chatgpt.com. It is private to `OpenAI` and
//! can change at any time. It speaks to a signed-in page of chatgpt.com and to nobody else, so a
//! script in such a page does the asking. Edge's own network code adds the cookies. The account's
//! access token is read and used inside the page only: none of it is ever seen here. A text goes
//! there only when the user picked one of these voices.
//!
//! The service reads in the voice that is set in the account, so the script sets the picked one there.
//! Nothing here changes another setting, sends a chat message or answers a challenge.

#[cfg(test)]
mod asking;
pub mod mp3_frames;
pub mod voices;

use std::time::Duration;

use crate::service_page::messages::PageScript;
use crate::service_page::script_request::Site;

static PAGE_SCRIPT: PageScript = PageScript {
    site: Site::Chatgpt,
    source: include_str!("page_script.js"),
    patience_at_first: Duration::from_secs(10),
};
