//! How the DLL asks a service that only speaks to somebody who is signed in to its site: Edge's own
//! network code sends the requests of the reader's profile and adds its cookies, which nothing here
//! ever sees. The one exception is claude.ai's "last used organization", asked for by itself.
//!
//! The thread that wants an answer sends the request and pulls what arrives, with a bound on how
//! long it waits and on how much may come ([`exchange`]). Leaving it, however that happens, takes
//! back what was not sent yet. What a service is asked, and what its answers mean, is each one's
//! own ([`ServiceVoice`](speech::ServiceVoice), [`ServiceVoices`](crate::voice_lists::ServiceVoices)).

pub mod boundary;
pub mod edge_network;
pub mod exchange;
pub mod failure;
pub(crate) mod lenient;
pub(crate) mod public_address;
pub mod secrets;
pub mod site;
pub mod speech;
#[cfg(test)]
pub(crate) mod testing;
