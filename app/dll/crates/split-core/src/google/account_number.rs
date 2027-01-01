//! Which of the Google accounts of a profile is meant. Google numbers those that are signed in, in the
//! order they came: a page is the first one's unless its path names another.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::service_network::site::{ProfileId, Site};

/// What stands before the number in a path.
const NUMBER_START: &str = "/u/";
/// Google lets ten sign in.
const MOST_NUMBER: u8 = 9;

/// The number of an account.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccountNumber(u8);

impl AccountNumber {
    /// The account whose page of Gemini `address` is. None for any other page.
    pub fn of_page(address: &str) -> Option<Self> {
        let path = address.strip_prefix(Site::Gemini.origin())?;
        if !path.starts_with('/') {
            return None;
        }
        let Some(rest) = path.strip_prefix(NUMBER_START) else {
            return Some(Self::default());
        };
        let number = rest.split(['/', '?', '#']).next()?.parse().ok()?;
        (number <= MOST_NUMBER).then_some(Self(number))
    }

    /// `path` of a site of Google's as it is for this account.
    pub(super) fn path(self, path: &str) -> String {
        if self == Self::default() {
            return path.to_owned();
        }
        let Self(number) = self;
        format!("{NUMBER_START}{number}{path}")
    }
}

/// The accounts that the user switched to, one for each profile.
#[derive(Debug, Default)]
pub(crate) struct AccountNumbers(Mutex<HashMap<ProfileId, AccountNumber>>);

impl AccountNumbers {
    pub(crate) fn of(&self, profile: ProfileId) -> AccountNumber {
        self.by_profile().get(&profile).copied().unwrap_or_default()
    }

    pub(crate) fn set(&self, profile: ProfileId, number: AccountNumber) {
        self.by_profile().insert(profile, number);
    }

    pub(crate) fn forget(&self, profile: ProfileId) {
        self.by_profile().remove(&profile);
    }

    pub(crate) fn forget_all(&self) {
        self.by_profile().clear();
    }

    fn by_profile(&self) -> MutexGuard<'_, HashMap<ProfileId, AccountNumber>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_names_its_account() {
        let of_page = |path: &str| {
            let number = AccountNumber::of_page(&format!("https://gemini.google.com{path}"));
            number.map(|number| number.path("/app"))
        };
        assert_eq!(of_page("/app").as_deref(), Some("/app"));
        assert_eq!(of_page("/u/0/app?hl=en").as_deref(), Some("/app"));
        assert_eq!(of_page("/u/2/app/1a2b").as_deref(), Some("/u/2/app"));
        assert_eq!(of_page("/u/1").as_deref(), Some("/u/1/app"));
        for path in ["", ".example/u/1/app", "/u/10/app", "/u/-1/app", "/u/"] {
            assert_eq!(of_page(path), None, "{path:?}");
        }
        let sign_in = Site::Gemini.sign_in_address();
        assert_eq!(AccountNumber::of_page(sign_in), None);
    }
}
