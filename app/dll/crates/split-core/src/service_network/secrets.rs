//! What must not lie around: the token of an account, and every answer and request that may have one
//! in it.

use std::hint::black_box;

use serde::Deserialize;

/// Bytes of a signed-in site. They are wiped when they are dropped, and have no `Debug` that could
/// print them.
#[derive(Default)]
pub struct SecretBytes(Vec<u8>);

impl SecretBytes {
    /// `bytes`, which nobody else has.
    pub const fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// To read them.
    pub fn as_slice(&self) -> &[u8] {
        &self.0
    }

    /// The same as a text; an empty one when they are none.
    pub(crate) fn as_text(&self) -> &str {
        str::from_utf8(&self.0).unwrap_or_default()
    }

    /// All of `pieces` in a row. They are written in one place in memory.
    pub(crate) fn joined(pieces: &[Self]) -> Self {
        let length = pieces.iter().map(|piece| piece.0.len()).sum();
        let mut bytes = Vec::with_capacity(length);
        for piece in pieces {
            bytes.extend_from_slice(&piece.0);
        }
        Self(bytes)
    }
}

impl From<String> for SecretBytes {
    fn from(text: String) -> Self {
        Self(text.into_bytes())
    }
}

impl Drop for SecretBytes {
    fn drop(&mut self) {
        self.0.fill(0);
        // Without this the compiler may leave the zeros out: nobody reads them.
        black_box(self.0.as_slice());
    }
}

/// The header that carries the token.
const AUTHORIZATION_START: &str = "Authorization: Bearer ";

/// What `ChatGPT` lets an account's requests in with. It is never printed or written down, and has no
/// way out but [`HttpRequest::authorized`](super::exchange::request::HttpRequest::authorized).
#[derive(Deserialize)]
#[serde(from = "String")]
pub(crate) struct AccessToken(SecretBytes);

impl From<String> for AccessToken {
    fn from(token: String) -> Self {
        Self(token.into())
    }
}

impl AccessToken {
    /// Whether a request can carry it: a line of its own must not end early.
    pub(crate) fn is_usable(&self) -> bool {
        let token = self.0.as_slice();
        !token.is_empty() && token.iter().all(u8::is_ascii_graphic)
    }

    /// How long its header is, without the line break.
    pub(super) fn header_length(&self) -> usize {
        AUTHORIZATION_START.len() + self.0.as_slice().len()
    }

    /// Adds its header to `lines`, without the line break.
    pub(super) fn push_header(&self, lines: &mut Vec<u8>) {
        lines.extend_from_slice(AUTHORIZATION_START.as_bytes());
        lines.extend_from_slice(self.0.as_slice());
    }
}
