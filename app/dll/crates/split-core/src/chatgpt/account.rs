//! What is known of one profile's account at chatgpt.com, kept from one request to the next so that
//! the sign-in is looked up once a minute.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::Deserialize;

use super::voice_change::VoiceChange;
use super::voices::ChatgptVoiceId;
use crate::service_network::boundary::HttpMethod;
use crate::service_network::edge_network::ProfileNetwork;
use crate::service_network::exchange::patience::Patience;
use crate::service_network::exchange::request::HttpRequest;
use crate::service_network::exchange::response::{HttpStatus, Response};
use crate::service_network::failure::ServiceFailure;
use crate::service_network::lenient::known_or_none;
use crate::service_network::secrets::AccessToken;
use crate::service_network::site::Site;

/// The user may sign in as somebody else meanwhile, and a text must not go out under the old account.
pub(super) const LONGEST_TOKEN_USE: Duration = Duration::from_mins(1);

const SESSION_PATH: &str = "/api/auth/session";
/// The token is a few kilobytes of it.
const MOST_SESSION_BYTES: usize = 1024 * 1024;

/// Which of its models reads, as the first answer says and the later requests ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReadAloudModel {
    Legacy,
    Latest,
}

impl ReadAloudModel {
    const ALL: [Self; 2] = [Self::Legacy, Self::Latest];

    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Legacy => "legacy",
            Self::Latest => "latest",
        }
    }

    pub(super) fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|model| model.name() == name)
    }
}

/// What the site says of the sign-in. The rest of it is passed over, and all of it is wiped once this
/// was read.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReturnedSession {
    access_token: Option<AccessToken>,
    #[serde(default, deserialize_with = "known_or_none")]
    account: Option<ReturnedAccount>,
}

#[derive(Deserialize)]
struct ReturnedAccount {
    #[serde(default, deserialize_with = "known_or_none")]
    id: Option<String>,
}

struct SignIn {
    token: AccessToken,
    account_id: Option<String>,
    read_at: Instant,
}

impl SignIn {
    /// Blocks until it is known who is signed in.
    ///
    /// # Errors
    /// When nobody is, or the site doesn't say.
    fn look_up(network: &ProfileNetwork, patience: &Patience<'_>) -> Result<Self, ServiceFailure> {
        let request = HttpRequest::new(
            Site::Chatgpt,
            HttpMethod::Get,
            SESSION_PATH,
            &[],
            MOST_SESSION_BYTES,
        );
        let response = network.fetch(&request, patience)?;
        response.head.check(failure_of)?;
        let session: Option<ReturnedSession> = response.json(patience)?;
        let session = session.ok_or(ServiceFailure::NotSignedIn)?;
        let token = session.access_token.filter(AccessToken::is_usable);
        Ok(Self {
            token: token.ok_or(ServiceFailure::NotSignedIn)?,
            account_id: session.account.and_then(|account| account.id),
            read_at: Instant::now(),
        })
    }
}

/// What is known, between two requests.
#[derive(Default)]
pub(super) struct AccountState {
    sign_in: Option<SignIn>,
    /// The voice that was set in the account since the sign-in was looked up: meanwhile the user may
    /// have picked another one in `ChatGPT`.
    pub(super) voice: Option<ChatgptVoiceId>,
    /// The change of it that was sent last, until it is known what became of it.
    pub(super) change: Option<VoiceChange>,
    pub(super) model: Option<ReadAloudModel>,
}

impl AccountState {
    fn is_signed_in(&self) -> bool {
        let sign_in = self.sign_in.as_ref();
        sign_in.is_some_and(|sign_in| sign_in.read_at.elapsed() < LONGEST_TOKEN_USE)
    }

    /// When the sign-in was looked up that is in use.
    pub(super) fn signed_in_since(&self) -> Option<Instant> {
        Some(self.sign_in.as_ref()?.read_at)
    }

    /// The account's own id, which a change of its settings names.
    pub(super) fn id(&self) -> Option<&str> {
        self.sign_in.as_ref()?.account_id.as_deref()
    }

    fn forget_sign_in(&mut self) {
        self.sign_in = None;
        self.voice = None;
    }
}

/// One profile's account.
#[derive(Default)]
pub(crate) struct ChatgptAccount(Mutex<AccountState>);

impl ChatgptAccount {
    pub(super) fn state(&self) -> MutexGuard<'_, AccountState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The token is wiped with it.
    pub(super) fn forget_sign_in(&self) {
        self.state().forget_sign_in();
    }

    /// The same, but only for one that has served its time.
    pub(super) fn forget_old_sign_in(&self) {
        let mut state = self.state();
        if !state.is_signed_in() {
            state.forget_sign_in();
        }
    }

    pub(super) fn is_signed_in(&self) -> bool {
        self.state().is_signed_in()
    }

    /// Blocks until it is known who is signed in.
    ///
    /// # Errors
    /// When nobody is, or the site doesn't say.
    pub(super) fn sign_in(
        &self,
        network: &ProfileNetwork,
        patience: &Patience<'_>,
    ) -> Result<(), ServiceFailure> {
        self.forget_sign_in();
        let sign_in = SignIn::look_up(network, patience)?;
        self.state().sign_in = Some(sign_in);
        Ok(())
    }

    /// `request` in the name of whoever is signed in now, which is looked up. A text may go out
    /// meanwhile: until the answer is there, it does under the sign-in that was known.
    ///
    /// # Errors
    /// As for [`sign_in`](Self::sign_in).
    pub(super) fn authorize_anew(
        &self,
        request: HttpRequest,
        network: &ProfileNetwork,
        patience: &Patience<'_>,
    ) -> Result<HttpRequest, ServiceFailure> {
        let sign_in = SignIn::look_up(network, patience);
        let mut state = self.state();
        let is_answered = matches!(sign_in, Ok(_) | Err(ServiceFailure::NotSignedIn));
        if is_answered {
            state.forget_sign_in();
        }
        let sign_in = sign_in?;
        let request = request.authorized(&sign_in.token);
        state.sign_in = Some(sign_in);
        Ok(request)
    }

    /// `request` in the name of the account.
    ///
    /// # Errors
    /// When the sign-in was forgotten meanwhile.
    pub(super) fn authorize(&self, request: HttpRequest) -> Result<HttpRequest, ServiceFailure> {
        let state = self.state();
        let sign_in = state.sign_in.as_ref();
        let sign_in = sign_in.ok_or(ServiceFailure::NotSignedIn)?;
        Ok(request.authorized(&sign_in.token))
    }

    /// Blocks until the site begins to answer `request`, which is sent in the name of the account.
    ///
    /// # Errors
    /// When it doesn't give what it was asked for.
    pub(super) fn fetch(
        &self,
        request: HttpRequest,
        network: &ProfileNetwork,
        patience: &Patience<'_>,
    ) -> Result<Response, ServiceFailure> {
        let response = network.fetch(&self.authorize(request)?, patience)?;
        response.head.check(failure_of)?;
        Ok(response)
    }

    /// As if the sign-in had been looked up `earlier` than it was.
    #[cfg(test)]
    pub(super) fn age(&self, earlier: Duration) {
        let mut state = self.state();
        let sign_in = state.sign_in.as_mut().unwrap();
        sign_in.read_at = sign_in.read_at.checked_sub(earlier).unwrap();
    }
}

/// What a status of chatgpt.com means that is no success.
pub(super) fn failure_of(status: HttpStatus) -> ServiceFailure {
    match status {
        HttpStatus::UNAUTHORIZED => ServiceFailure::NotSignedIn,
        HttpStatus::TOO_MANY_REQUESTS => ServiceFailure::LimitReached,
        _ => ServiceFailure::Refused,
    }
}
