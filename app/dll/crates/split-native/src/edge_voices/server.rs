//! One of Microsoft's lists of voices, as its server sends it.

use std::fmt;
use std::ptr;
use std::time::{Duration, Instant, SystemTime};

use split_core::edge_voices::request::VoiceServer;
use split_core::stop::StopToken;
use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};

use crate::https::{HttpStatus, HttpsRequest, HttpsStream, Redirects, StreamEnd};

/// How long a server has for all of its list. Either takes about a second.
const LIST_TIMEOUT: Duration = Duration::from_secs(10);
/// The longest list that is read, in bytes. The newer server's has 280 KB.
const LONGEST_LIST: usize = 2 * 1024 * 1024;

/// Why there is no list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ListFailure {
    /// A stop was asked for.
    Stopped,
    /// The log has said why.
    Unreached,
    TimedOut,
    Refused {
        http_status: u32,
    },
    TooLong,
    /// There is no voice in what came.
    Unreadable,
    /// Windows could not hash the proof the server wants.
    Unproved,
}

impl fmt::Display for ListFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stopped => formatter.write_str("stopped"),
            Self::Unreached => formatter.write_str("not reached"),
            Self::TimedOut => formatter.write_str("no answer in time"),
            Self::Refused { http_status } => write!(formatter, "HTTP status {http_status}"),
            Self::TooLong => formatter.write_str("too long"),
            Self::Unreadable => formatter.write_str("no voice in it"),
            Self::Unproved => formatter.write_str("Windows could not hash"),
        }
    }
}

impl From<StreamEnd> for ListFailure {
    fn from(end: StreamEnd) -> Self {
        match end {
            StreamEnd::Complete => Self::Unreadable,
            StreamEnd::Stopped => Self::Stopped,
            StreamEnd::TimedOut => Self::TimedOut,
            StreamEnd::Failed => Self::Unreached,
        }
    }
}

/// Blocks until the server sent all of its list. A stop request ends it at once.
pub(super) fn list_of(
    server: VoiceServer,
    edge_version: &str,
    stop: &StopToken,
) -> Result<Vec<u8>, ListFailure> {
    let deadline = Instant::now() + LIST_TIMEOUT;
    let address = server
        .list_address(edge_version, SystemTime::now(), sha256)
        .ok_or(ListFailure::Unproved)?;
    let request = HttpsRequest {
        owner: "Microsoft",
        host: address.host,
        target: &address.target,
        redirects: Redirects::Refuse,
    };
    let mut stream = HttpsStream::open(&request, stop, deadline)?;
    let http_status = stream.status();
    if HttpStatus::try_from(http_status) != Ok(HttpStatus::Success) {
        return Err(ListFailure::Refused { http_status });
    }
    let mut list = Vec::new();
    loop {
        match stream.read(deadline) {
            Ok(bytes) => list.extend_from_slice(bytes),
            Err(StreamEnd::Complete) => return Ok(list),
            Err(end) => return Err(end.into()),
        }
        if list.len() > LONGEST_LIST {
            return Err(ListFailure::TooLong);
        }
    }
}

fn sha256(text: &str) -> Option<[u8; 32]> {
    let mut hash = [0; 32];
    let text_size = u32::try_from(text.len()).ok()?;
    let hash_size = u32::try_from(hash.len()).ok()?;
    // SAFETY: the handle is one of Windows' own that are always open, a hash without a secret needs
    // none, and both buffers have the size that is given.
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            ptr::null(),
            0,
            text.as_ptr(),
            text_size,
            hash.as_mut_ptr(),
            hash_size,
        )
    };
    (status >= 0).then_some(hash)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The example of FIPS 180-2.
    #[test]
    fn windows_hashes_a_text() {
        let hash = sha256("abc").unwrap();
        assert_eq!(hash[..4], [0xBA, 0x78, 0x16, 0xBF]);
        assert_eq!(hash[28..], [0xF2, 0x00, 0x15, 0xAD]);
    }
}
