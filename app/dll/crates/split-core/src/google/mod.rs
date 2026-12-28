//! What Google's speech service is asked and what it answers. Its speech needs neither a page nor a
//! sign-in; only its list of voices is read through a page of Gemini.

pub mod api_key_page;
#[cfg(test)]
mod asking;
pub mod speech_receiver;
pub mod spoken_text;
pub mod text_chunks;
pub mod voice_list;
mod voice_reply;
pub mod voices;
pub mod wire;
pub mod words;

use std::time::Duration;

use crate::service_page::messages::PageScript;
use crate::service_page::script_request::Site;

static PAGE_SCRIPT: PageScript = PageScript {
    site: Site::Gemini,
    source: include_str!("page_script.js"),
    patience_at_first: Duration::from_secs(10),
};
