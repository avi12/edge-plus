//! The key our requests carry: the one the build read from Gemini's page
//! (`tools/Export-GoogleKey.ps1`), until the service stops taking it and the page is read again
//! here. The key is never logged.

use crate::https::{HttpStatus, HttpsRequest, HttpsStream, Redirects, StreamEnd};
use crate::log;
use split_core::google::api_key_page::{
    API_KEY_PAGE_HOST, API_KEY_PAGE_PATH, API_KEY_SPAN, find_api_key,
};
use split_core::online_voices::Service;
use split_core::stop::StopToken;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

/// Empty when the build could not read one.
const BUILT_IN_KEY: &str = include_str!(concat!(env!("OUT_DIR"), "/api_key.txt"));

/// The key this process read from the page itself; empty until it has to.
static PAGE_KEY: Mutex<String> = Mutex::new(String::new());

/// Whether the service took no notice of the last request with our key. That is how it turns down a
/// key, but a dead connection looks the same.
static IS_KEY_IN_DOUBT: AtomicBool = AtomicBool::new(false);

/// What a request told about the key it carried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum KeyTrust {
    /// The service took it.
    Good,
    /// It may not have.
    InDoubt,
}

pub(super) fn set_key_trust(trust: KeyTrust) {
    IS_KEY_IN_DOUBT.store(trust == KeyTrust::InDoubt, Ordering::Relaxed);
}

pub(super) fn key_trust() -> KeyTrust {
    if IS_KEY_IN_DOUBT.load(Ordering::Relaxed) {
        return KeyTrust::InDoubt;
    }
    KeyTrust::Good
}

/// None when the build could not read one and this process has not yet.
pub(super) fn current_key() -> Option<String> {
    let page_key = PAGE_KEY.lock().unwrap_or_else(PoisonError::into_inner);
    let key = if page_key.is_empty() {
        BUILT_IN_KEY
    } else {
        page_key.as_str()
    };
    (!key.is_empty()).then(|| key.to_owned())
}

/// Reads the key from the page and keeps it for the requests to come. None when the page does not
/// come in time, no longer holds it, or a stop is asked for.
pub(super) fn read_key_from_page(stop: &StopToken, deadline: Instant) -> Option<String> {
    // The page is under a megabyte, with the key in its first part.
    const MAX_PAGE_SIZE: usize = 4 * 1024 * 1024;

    let request = HttpsRequest {
        owner: Service::Google.name(),
        host: API_KEY_PAGE_HOST,
        target: API_KEY_PAGE_PATH,
        redirects: Redirects::Follow,
    };
    let mut stream = HttpsStream::open(&request, stop, deadline).ok()?;
    if HttpStatus::try_from(stream.status()) != Ok(HttpStatus::Success) {
        return None;
    }

    let mut page = Vec::new();
    let mut read_size = 0;
    while read_size < MAX_PAGE_SIZE {
        let bytes = match stream.read(deadline) {
            Ok(bytes) => bytes,
            Err(StreamEnd::Complete) => break,
            Err(StreamEnd::Stopped | StreamEnd::TimedOut | StreamEnd::Failed) => return None,
        };
        read_size += bytes.len();
        page.extend_from_slice(bytes);
        if let Some(key) = find_api_key(&page) {
            key.clone_into(&mut PAGE_KEY.lock().unwrap_or_else(PoisonError::into_inner));
            return Some(key.to_owned());
        }
        // Only a key cut off at the end is worth another look.
        page.drain(..page.len().saturating_sub(API_KEY_SPAN));
    }
    log::write(format_args!(
        "[voices] Gemini's page holds no key for the speech service"
    ));
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use split_core::stop::StopSource;
    use std::time::Duration;

    #[test]
    #[ignore = "asks Google"]
    fn the_page_holds_a_key() {
        let deadline = Instant::now() + Duration::from_secs(10);
        let key = read_key_from_page(&StopSource::new().token(), deadline);
        // No assert_eq: a failure would print the key.
        let is_kept = key.is_some() && current_key() == key;
        assert!(is_kept);
    }
}
