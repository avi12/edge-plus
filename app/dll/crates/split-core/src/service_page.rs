//! How the DLL reaches a service that only speaks to a signed-in page of its own site: one hidden
//! page per profile and site, scripts run in it, the answers handed back. Every service asks this
//! way; what is its own is a [`PageScript`](messages::PageScript), how it frames sound
//! ([`PageVoice`](speech::PageVoice)) and how its list of voices is read
//! ([`ServiceVoices`](crate::voice_lists::ServiceVoices)).

pub(crate) mod asking;
pub mod failure;
pub mod messages;
#[cfg(test)]
pub(crate) mod node_page;
pub mod page;
pub mod script_request;
pub mod speech;
#[cfg(test)]
pub(crate) mod speech_test;
