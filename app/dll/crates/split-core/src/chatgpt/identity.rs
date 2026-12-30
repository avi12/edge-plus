//! Who is signed in to chatgpt.com.

use serde::Deserialize;

use crate::account_identity::AccountIdentity;
use crate::service_network::boundary::HttpMethod;
use crate::service_network::edge_network::ProfileNetwork;
use crate::service_network::exchange::patience::Patience;
use crate::service_network::exchange::request::HttpRequest;
use crate::service_network::failure::ServiceFailure;
use crate::service_network::lenient::known_or_none;
use crate::service_network::site::Site;

const USER_PATH: &str = "/backend-api/me";
const MOST_BYTES: usize = 1024 * 1024;

#[derive(Deserialize)]
struct ReturnedUser {
    #[serde(default, deserialize_with = "known_or_none")]
    email: Option<String>,
    #[serde(default, deserialize_with = "known_or_none")]
    name: Option<String>,
    #[serde(default, deserialize_with = "known_or_none")]
    picture: Option<String>,
}

/// Blocks until it is known. None when the site names nobody. The sign-in is looked up for it, also
/// when one is known: the texts then go out under the account that is shown.
///
/// # Errors
/// When nobody is signed in, or the site doesn't say.
pub(crate) fn fetch(
    network: &ProfileNetwork,
    patience: &Patience<'_>,
) -> Result<Option<AccountIdentity>, ServiceFailure> {
    let (accounts, profile) = network.chatgpt_accounts();
    let account = accounts.of(profile);
    let request = HttpRequest::new(Site::Chatgpt, HttpMethod::Get, USER_PATH, &[], MOST_BYTES);
    let request = account.authorize_anew(request, network, patience)?;
    accounts.forget_in_time(&account);
    let response = network.fetch(&request, patience)?;
    response.head.check(super::account::failure_of)?;
    let user: ReturnedUser = response.json(patience)?;
    Ok(AccountIdentity::new(user.name, user.email, user.picture))
}
