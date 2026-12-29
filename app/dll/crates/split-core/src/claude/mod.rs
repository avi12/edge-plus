//! Claude's read-aloud voices.
//!
//! The service is the one behind the Read aloud button of claude.ai. It is private to Anthropic and
//! can change at any time. It speaks to a signed-in page of claude.ai and to nobody else, so a
//! script in such a page does the asking, and Edge's own network code adds the cookies: none is
//! ever seen here. A text goes there only when the user picked one of these voices.

#[cfg(test)]
mod asking;
pub mod voice_list;
pub mod voices;

use std::time::Duration;

use crate::service_page::messages::PageScript;
use crate::service_page::script_request::Site;

static PAGE_SCRIPT: PageScript = PageScript {
    site: Site::Claude,
    source: include_str!("page_script.js"),
    patience_at_first: Duration::from_secs(5),
};
