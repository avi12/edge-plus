//! The services whose voices speak through the user's sign-in, and which of them the user has told
//! to leave it alone. The sign-in itself is Edge's: nothing of it is kept or ended here.

use serde::{Deserialize, Serialize};

use crate::online_voices::Service;

/// The file of Edge+'s data folder that keeps them.
pub const DISCONNECTED_FILE_NAME: &str = "disconnected-accounts.json";

/// Whether a service may be asked with the user's sign-in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountUse {
    /// It may.
    Connected,
    /// Nothing is asked of it, and none of its voices are listed.
    Disconnected,
}

/// As the file keeps them. Every other service is connected.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisconnectedAccounts {
    services: Vec<Service>,
}

impl DisconnectedAccounts {
    /// What stands in for a file that can't be read: a service the user took the sign-in away from
    /// must not get it back by that.
    pub fn every_account() -> Self {
        let mut services = Service::ALL.to_vec();
        services.retain(|service| service.uses_account());
        Self { services }
    }

    /// Of a text that is no list, [`every_account`](Self::every_account).
    pub fn from_text(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_else(|_| Self::every_account())
    }

    /// The list as the file keeps it.
    pub fn to_text(&self) -> Option<String> {
        serde_json::to_string(self).ok()
    }

    /// Whether `service` may be asked.
    pub fn use_of(&self, service: Service) -> AccountUse {
        if self.services.contains(&service) {
            AccountUse::Disconnected
        } else {
            AccountUse::Connected
        }
    }

    /// The list once `service` is `wanted`.
    #[must_use]
    pub fn with(mut self, service: Service, wanted: AccountUse) -> Self {
        self.services.retain(|listed| *listed != service);
        if wanted == AccountUse::Disconnected {
            self.services.push(service);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_is_connected_until_it_is_told_otherwise() {
        let none = DisconnectedAccounts::default();
        assert_eq!(none.use_of(Service::Claude), AccountUse::Connected);
        let one = none
            .clone()
            .with(Service::Claude, AccountUse::Disconnected)
            .with(Service::Claude, AccountUse::Disconnected);
        assert_eq!(one.to_text().unwrap(), r#"{"services":["claude"]}"#);
        assert_eq!(one.use_of(Service::Claude), AccountUse::Disconnected);
        assert_eq!(one.use_of(Service::Chatgpt), AccountUse::Connected);
        assert_eq!(one.with(Service::Claude, AccountUse::Connected), none);
    }

    #[test]
    fn a_kept_list_is_read_again_and_a_broken_one_connects_nobody() {
        let kept = r#"{"services":["chatgpt"]}"#;
        assert_eq!(
            DisconnectedAccounts::from_text(kept).to_text().unwrap(),
            kept
        );
        for broken in ["", "{ not json", r#"{"services":["nobody"]}"#] {
            let read = DisconnectedAccounts::from_text(broken);
            for service in Service::ALL {
                let is_connected = read.use_of(service) == AccountUse::Connected;
                assert_eq!(is_connected, !service.uses_account(), "{broken}");
            }
        }
    }
}
