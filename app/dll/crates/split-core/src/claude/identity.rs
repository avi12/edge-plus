//! Who is signed in to claude.ai. It has no pictures of its users.

use serde::Deserialize;

use super::organization::fetch_from_site;
use crate::account_identity::AccountIdentity;
use crate::service_network::boundary::HttpMethod;
use crate::service_network::edge_network::ProfileNetwork;
use crate::service_network::exchange::patience::Patience;
use crate::service_network::exchange::request::HttpRequest;
use crate::service_network::failure::ServiceFailure;
use crate::service_network::lenient::known_or_none;
use crate::service_network::site::Site;

const ACCOUNT_PATH: &str = "/api/account";
/// The account's organizations and settings are in it too.
const MOST_BYTES: usize = 4 * 1024 * 1024;

#[derive(Deserialize)]
struct ReturnedAccount {
    #[serde(default, deserialize_with = "known_or_none")]
    email_address: Option<String>,
    #[serde(default, deserialize_with = "known_or_none")]
    full_name: Option<String>,
    #[serde(default, deserialize_with = "known_or_none")]
    display_name: Option<String>,
}

/// Blocks until it is known. None when the site names nobody.
///
/// # Errors
/// When nobody is signed in, or the site doesn't say.
pub(crate) fn fetch(
    network: &ProfileNetwork,
    patience: &Patience<'_>,
) -> Result<Option<AccountIdentity>, ServiceFailure> {
    let request = HttpRequest::new(Site::Claude, HttpMethod::Get, ACCOUNT_PATH, &[], MOST_BYTES);
    let account: ReturnedAccount = fetch_from_site(network, &request, patience)?.json(patience)?;
    let name = account.full_name.or(account.display_name);
    Ok(AccountIdentity::new(name, account.email_address, None))
}
