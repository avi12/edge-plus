//! The answer to a request.

use serde::de::DeserializeOwned;

use super::patience::Patience;
use super::{Exchange, NetworkEvent};
use crate::service_network::failure::ServiceFailure;
use crate::service_network::secrets::SecretBytes;

/// What a site says of its answer, in the numbers of HTTP.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HttpStatus(i32);

impl HttpStatus {
    pub(crate) const UNAUTHORIZED: Self = Self(401);
    pub(crate) const FORBIDDEN: Self = Self(403);
    pub(crate) const TOO_MANY_REQUESTS: Self = Self(429);

    fn is_success(self) -> bool {
        (200..300).contains(&self.0)
    }
}

/// The header of an answer that is a check whether this is a person.
const CHALLENGE_HEADER: &str = "cf-mitigated";

/// The status and the headers of an answer.
pub struct ResponseHead {
    status: HttpStatus,
    /// `name: value` lines.
    headers: String,
}

impl ResponseHead {
    /// `headers` are `name: value` lines.
    pub const fn new(status: i32, headers: String) -> Self {
        Self {
            status: HttpStatus(status),
            headers,
        }
    }

    /// The first header of that name, in whichever letters.
    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        self.headers.lines().find_map(|line| {
            let (found, value) = line.split_once(':')?;
            found.eq_ignore_ascii_case(name).then(|| value.trim())
        })
    }

    pub(super) const fn byte_count(&self) -> usize {
        self.headers.len()
    }

    /// Whether the site gave what it was asked for.
    pub(crate) fn is_success(&self) -> bool {
        self.status.is_success()
    }

    /// `failure_of` tells what a status means that is no success.
    ///
    /// # Errors
    /// When the site didn't give what it was asked for.
    pub(crate) fn check(
        &self,
        failure_of: impl FnOnce(HttpStatus) -> ServiceFailure,
    ) -> Result<(), ServiceFailure> {
        if self.header(CHALLENGE_HEADER).is_some() {
            return Err(ServiceFailure::Challenged);
        }
        if self.is_success() {
            return Ok(());
        }
        Err(failure_of(self.status))
    }
}

/// A request that was sent and is not answered yet.
pub(crate) struct Load(Exchange);

impl Load {
    pub(crate) const fn new(exchange: Exchange) -> Self {
        Self(exchange)
    }

    /// Blocks until the answer begins.
    ///
    /// # Errors
    /// When it doesn't. After [`Stopped`](ServiceFailure::Stopped) and
    /// [`Silent`](ServiceFailure::Silent) it still may.
    pub(crate) fn wait_for_head(
        &mut self,
        patience: &Patience<'_>,
    ) -> Result<ResponseHead, ServiceFailure> {
        match self.0.next(patience)? {
            NetworkEvent::Head(head) => Ok(head),
            _ => Err(ServiceFailure::Unreadable),
        }
    }

    /// Blocks until the answer begins.
    ///
    /// # Errors
    /// When it doesn't.
    pub(crate) fn answered(mut self, patience: &Patience<'_>) -> Result<Response, ServiceFailure> {
        let head = self.wait_for_head(patience)?;
        Ok(Response {
            head,
            exchange: self.0,
        })
    }
}

/// An answer that began. Its body is still arriving.
pub(crate) struct Response {
    pub(crate) head: ResponseHead,
    exchange: Exchange,
}

impl Response {
    /// Blocks until more of the body is there. None at its end.
    ///
    /// # Errors
    /// When it breaks off.
    pub(crate) fn next_piece(
        &mut self,
        patience: &Patience<'_>,
    ) -> Result<Option<SecretBytes>, ServiceFailure> {
        match self.exchange.next(patience)? {
            NetworkEvent::Body(piece) => Ok(Some(piece)),
            NetworkEvent::Ended => Ok(None),
            _ => Err(ServiceFailure::Unreadable),
        }
    }

    /// Blocks until all of the body is there.
    ///
    /// # Errors
    /// When it breaks off.
    pub(crate) fn whole(mut self, patience: &Patience<'_>) -> Result<SecretBytes, ServiceFailure> {
        let mut pieces = Vec::new();
        while let Some(piece) = self.next_piece(patience)? {
            pieces.push(piece);
        }
        Ok(SecretBytes::joined(&pieces))
    }

    /// Blocks until all of the body is there, and keeps of it what an `Answer` has.
    ///
    /// # Errors
    /// When it breaks off or is something else.
    pub(crate) fn json<Answer: DeserializeOwned>(
        self,
        patience: &Patience<'_>,
    ) -> Result<Answer, ServiceFailure> {
        let body = self.whole(patience)?;
        serde_json::from_slice(body.as_slice()).map_err(|_unreadable| ServiceFailure::Unreadable)
    }
}
