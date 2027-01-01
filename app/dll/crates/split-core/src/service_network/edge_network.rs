//! Edge's network code, with the sign-in of a profile.

use std::fmt;
use std::sync::Arc;

use super::boundary::ExchangeId;
use super::exchange::patience::Patience;
use super::exchange::request::{HttpRequest, SocketAddress};
use super::exchange::response::{Load, Response};
use super::exchange::socket::Socket;
use super::exchange::{Arrivals, Exchange, NetworkEvent};
use super::failure::ServiceFailure;
use super::secrets::SecretBytes;
use super::site::ProfileId;
use crate::chatgpt::accounts::ChatgptAccounts;
use crate::google::account_number::{AccountNumber, AccountNumbers};
use crate::online_voices::Service;

/// The most that the name of an organization has.
const MOST_ORGANIZATION_BYTES: usize = 4 * 1024;

/// What Edge does for us. Each returns at once; false means that nothing will come. What happens to an
/// exchange goes to the [`Arrivals`] the network was made with, by its id.
pub trait EdgeNetwork: Send + Sync + 'static {
    /// Sends `request`, with the cookies of `profile` if it is to have any. No redirect is followed and nothing is taken
    /// from a cache.
    fn load(&self, profile: ProfileId, id: ExchangeId, request: &HttpRequest) -> bool;

    /// Opens a connection that stays, with the cookies of `profile`.
    fn connect(&self, profile: ProfileId, id: ExchangeId, address: &SocketAddress) -> bool;

    /// Sends `text` as one message.
    fn send_text(&self, socket: ExchangeId, text: &str) -> bool;

    /// Asks which organization `profile` used last at claude.ai: the one cookie that is ever read.
    fn ask_last_organization(&self, profile: ProfileId, id: ExchangeId) -> bool;

    /// Ends an exchange. What had not left yet never does. The one who asks may be the one Edge's own
    /// thread is waiting for, so it never waits.
    fn cancel(&self, id: ExchangeId);
}

/// Asks the services, and remembers of an account what spares the next request a step. Its clones are
/// the same one.
#[derive(Clone)]
pub struct ServiceNetwork {
    edge: Arc<dyn EdgeNetwork>,
    arrivals: Arrivals,
    chatgpt_accounts: Arc<ChatgptAccounts>,
    google_accounts: Arc<AccountNumbers>,
}

impl ServiceNetwork {
    /// What `edge` is asked for comes to `arrivals`.
    pub fn new(edge: impl EdgeNetwork, arrivals: Arrivals) -> Self {
        Self {
            edge: Arc::new(edge),
            arrivals,
            chatgpt_accounts: Arc::default(),
            google_accounts: Arc::default(),
        }
    }

    /// The same with the sign-in of `profile`.
    pub fn of_profile(&self, profile: ProfileId) -> ProfileNetwork {
        ProfileNetwork {
            network: self.clone(),
            profile,
        }
    }

    /// Forgets what is remembered of the accounts of `profile`, which is going away: another may get
    /// its id.
    pub fn forget(&self, profile: ProfileId) {
        self.chatgpt_accounts.forget(profile);
        self.google_accounts.forget(profile);
    }

    /// Forgets every account at `service`, which is switched off.
    pub fn forget_all(&self, service: Service) {
        match service {
            Service::Google => self.google_accounts.forget_all(),
            Service::Chatgpt => self.chatgpt_accounts.forget_all(),
            Service::Claude => {}
        }
    }
}

impl fmt::Debug for ServiceNetwork {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ServiceNetwork")
            .finish_non_exhaustive()
    }
}

/// Edge's network code with the sign-in of one profile.
#[derive(Clone, Debug)]
pub struct ProfileNetwork {
    network: ServiceNetwork,
    profile: ProfileId,
}

impl ProfileNetwork {
    /// As which of Google's accounts that are signed in it is asked.
    pub(crate) fn google_account(&self) -> AccountNumber {
        self.network.google_accounts.of(self.profile)
    }

    /// Google is asked as the account `number` from now on.
    pub fn use_google_account(&self, number: AccountNumber) {
        self.network.google_accounts.set(self.profile, number);
    }

    /// Nobody is signed in any more as the one it was.
    pub(crate) fn forget_google_account(&self) {
        self.network.google_accounts.forget(self.profile);
    }

    /// Sends `request` and doesn't wait for its answer.
    ///
    /// # Errors
    /// When nobody waits for it any more, or it can't be sent.
    pub(crate) fn send(
        &self,
        request: &HttpRequest,
        patience: &Patience<'_>,
    ) -> Result<Load, ServiceFailure> {
        let load = |id| self.network.edge.load(self.profile, id, request);
        let exchange = self.begin(request.most_bytes(), patience, load)?;
        Ok(Load::new(exchange))
    }

    /// Sends `request` and blocks until its answer begins.
    ///
    /// # Errors
    /// When it can't be sent, or no answer comes.
    pub(crate) fn fetch(
        &self,
        request: &HttpRequest,
        patience: &Patience<'_>,
    ) -> Result<Response, ServiceFailure> {
        self.send(request, patience)?.answered(patience)
    }

    /// Begins to open a connection to `address`.
    ///
    /// # Errors
    /// When nobody waits for it any more, or it can't be tried.
    pub(crate) fn connect(
        &self,
        address: &SocketAddress,
        patience: &Patience<'_>,
    ) -> Result<Socket, ServiceFailure> {
        let connect = |id| self.network.edge.connect(self.profile, id, address);
        let exchange = self.begin(address.most_bytes(), patience, connect)?;
        Ok(Socket::new(exchange))
    }

    /// Blocks until it is known which organization was used last at claude.ai. Empty when none is.
    ///
    /// # Errors
    /// When that isn't to be had.
    pub(crate) fn last_organization(
        &self,
        patience: &Patience<'_>,
    ) -> Result<SecretBytes, ServiceFailure> {
        let ask = |id| self.network.edge.ask_last_organization(self.profile, id);
        let mut exchange = self.begin(MOST_ORGANIZATION_BYTES, patience, ask)?;
        match exchange.next(patience)? {
            NetworkEvent::LastOrganization(name) => Ok(name),
            _ => Err(ServiceFailure::Unreadable),
        }
    }

    /// What is remembered of the accounts of `ChatGPT`, and whose this one is.
    pub(crate) fn chatgpt_accounts(&self) -> (&ChatgptAccounts, ProfileId) {
        (&self.network.chatgpt_accounts, self.profile)
    }

    fn begin(
        &self,
        most_bytes: usize,
        patience: &Patience<'_>,
        ask: impl FnOnce(ExchangeId) -> bool,
    ) -> Result<Exchange, ServiceFailure> {
        let ServiceNetwork { edge, arrivals, .. } = &self.network;
        Exchange::begin(edge, arrivals, most_bytes, patience, ask)
    }
}
