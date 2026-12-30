//! Whose text it is: an account can hold an organization for the API beside the one that chats, and
//! several that chat, one's own and an employer's. A private page must not go out under the
//! employer's by a guess.

use serde::Deserialize;

use crate::service_network::boundary::HttpMethod;
use crate::service_network::edge_network::ProfileNetwork;
use crate::service_network::exchange::patience::Patience;
use crate::service_network::exchange::request::HttpRequest;
use crate::service_network::exchange::response::{HttpStatus, Response};
use crate::service_network::failure::ServiceFailure;
use crate::service_network::lenient::{known_entries, known_or_none};
use crate::service_network::site::Site;

const ORGANIZATIONS_PATH: &str = "/api/organizations";
/// Each has a few kilobytes of settings.
const MOST_BYTES: usize = 4 * 1024 * 1024;
/// What an organization can do that has Claude's apps.
const CHAT: &str = "chat";
/// More than a UUID has.
const LONGEST_ID: usize = 64;

/// The id of an organization, good inside a path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct OrganizationId(String);

impl OrganizationId {
    /// None for what can't be one.
    fn new(id: &str) -> Option<Self> {
        let is_id = !id.is_empty()
            && id.len() <= LONGEST_ID
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
        is_id.then(|| Self(id.to_owned()))
    }

    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Deserialize)]
struct Organization {
    #[serde(default, deserialize_with = "known_or_none")]
    uuid: Option<String>,
    #[serde(default, deserialize_with = "known_entries")]
    capabilities: Vec<String>,
}

impl Organization {
    fn has_chat(&self) -> bool {
        self.capabilities.iter().any(|name| name == CHAT)
    }

    fn id(&self) -> Option<OrganizationId> {
        OrganizationId::new(self.uuid.as_deref()?)
    }
}

/// Asks claude.ai at `path`, and blocks until it gives an answer.
///
/// # Errors
/// When it doesn't.
pub(super) fn fetch_from_site(
    network: &ProfileNetwork,
    request: &HttpRequest,
    patience: &Patience<'_>,
) -> Result<Response, ServiceFailure> {
    let response = network.fetch(request, patience)?;
    response.head.check(|status| match status {
        HttpStatus::UNAUTHORIZED | HttpStatus::FORBIDDEN => ServiceFailure::NotSignedIn,
        _ => ServiceFailure::Refused,
    })?;
    Ok(response)
}

/// Blocks until it is known which organization of the account to ask under: the only one that chats,
/// or of several the one that was used last.
///
/// # Errors
/// When nobody is signed in, none chats, or nothing says which of several is meant.
pub(super) fn find_organization(
    network: &ProfileNetwork,
    patience: &Patience<'_>,
) -> Result<OrganizationId, ServiceFailure> {
    let request = HttpRequest::new(
        Site::Claude,
        HttpMethod::Get,
        ORGANIZATIONS_PATH,
        &[],
        MOST_BYTES,
    );
    let organizations: Vec<Organization> =
        fetch_from_site(network, &request, patience)?.json(patience)?;
    // One without a readable id counts too, or the other of two would seem to be the only one.
    let chatting: Vec<Option<OrganizationId>> = organizations
        .iter()
        .filter(|organization| organization.has_chat())
        .map(Organization::id)
        .collect();
    match chatting.as_slice() {
        [] => Err(ServiceFailure::Refused),
        [only] => only.clone().ok_or(ServiceFailure::Unreadable),
        several => {
            let used_last = last_organization(network, patience)?;
            let is_one_of_them = used_last.is_some() && several.contains(&used_last);
            used_last
                .filter(|_| is_one_of_them)
                .ok_or(ServiceFailure::SeveralOrganizations)
        }
    }
}

/// None when it isn't known.
fn last_organization(
    network: &ProfileNetwork,
    patience: &Patience<'_>,
) -> Result<Option<OrganizationId>, ServiceFailure> {
    match network.last_organization(patience) {
        Ok(name) => Ok(OrganizationId::new(name.as_text())),
        Err(ServiceFailure::Stopped) => Err(ServiceFailure::Stopped),
        Err(_) => Ok(None),
    }
}
