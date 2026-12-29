//! Asking a server over HTTPS, with nothing of the user's.

mod internet;
mod stream;

pub(crate) use stream::{HttpStatus, HttpsRequest, HttpsStream, Redirects, StreamEnd};
