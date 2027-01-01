//! Who is signed in to a service, for the user's own eyes: the voice box shows it. It is kept in memory
//! alone, and is never logged or written down.

mod profile_picture;
mod shown_account;
#[cfg(test)]
mod tests;

use std::fmt;
use std::time::Duration;

use crate::online_voices::Service;
use crate::service_network::edge_network::ProfileNetwork;
use crate::service_network::exchange::patience::Patience;
use crate::service_network::failure::ServiceFailure;
use crate::service_network::public_address::PublicAddress;
use crate::stop::StopToken;
use crate::voice_lists::kept_words;
use crate::{chatgpt, claude, google};

pub use profile_picture::{ProfilePicture, fetch_picture};
pub use shown_account::{AccountRow, ShownAccount, accounts_literal};

/// How long a service has to say who is signed in.
const PATIENCE: Duration = Duration::from_secs(10);

/// What a service says of the account that is signed in.
#[derive(Clone, PartialEq, Eq)]
pub struct AccountIdentity {
    name: Option<String>,
    /// It is not shown: it tells two accounts of one name apart.
    email: Option<String>,
    picture: Option<PublicAddress>,
}

impl AccountIdentity {
    /// None when that names nobody.
    pub(crate) fn new(
        name: Option<String>,
        email: Option<String>,
        picture: Option<String>,
    ) -> Option<Self> {
        let identity = Self {
            name: kept_words(name),
            email: kept_words(email),
            picture: picture.and_then(PublicAddress::new),
        };
        let is_somebody = identity.name.is_some() || identity.email.is_some();
        is_somebody.then_some(identity)
    }

    /// Whether the service says the name.
    pub const fn is_named(&self) -> bool {
        self.name.is_some()
    }

    /// Of an account that is signed in, of which nothing else is known.
    pub(crate) const fn unnamed() -> Self {
        Self {
            name: None,
            email: None,
            picture: None,
        }
    }
}

/// Tells nothing of the user.
impl fmt::Debug for AccountIdentity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AccountIdentity")
            .finish_non_exhaustive()
    }
}

/// Blocks until `service` said who is signed in to it. None when it doesn't name anybody.
///
/// # Errors
/// When nobody is signed in, or it can't be had.
pub fn fetch_identity(
    service: Service,
    network: &ProfileNetwork,
    stop: &StopToken,
) -> Result<Option<AccountIdentity>, ServiceFailure> {
    let patience = Patience::new(PATIENCE, stop);
    match service {
        Service::Google => google::identity::fetch(network, &patience).map(Some),
        Service::Claude => claude::identity::fetch(network, &patience),
        Service::Chatgpt => chatgpt::identity::fetch(network, &patience),
    }
}
