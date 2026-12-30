//! An account as the voice box shows it, under the voices of its service.

use std::collections::BTreeMap;

use serde::Serialize;

use super::{AccountIdentity, ProfilePicture};
use crate::online_voices::Service;
use crate::voice_lists::ascii_json;

/// Who is signed in to a service, as far as that is known.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum ShownAccount {
    /// The service is being asked for the first time: a room is kept for the answer.
    Awaited,
    /// Somebody.
    Known(AccountRow),
}

/// The row of an account.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AccountRow {
    /// The address, or the name of an account that has none.
    name: String,
    /// What stands in the place of the picture until it is there.
    initials: String,
    /// The address of an image that has all of it.
    picture: Option<String>,
}

impl AccountRow {
    /// With `picture` when it is there.
    pub fn new(identity: &AccountIdentity, picture: Option<&ProfilePicture>) -> Self {
        let AccountIdentity { name, email, .. } = identity;
        let name = name.as_deref();
        let email = email.as_deref();
        Self {
            name: email.or(name).unwrap_or_default().to_owned(),
            initials: initials_of(name.or(email).unwrap_or_default()),
            picture: picture.map(|picture| picture.as_str().to_owned()),
        }
    }
}

/// Those of the first and the last word. An address is one word.
fn initials_of(name: &str) -> String {
    let mut words = name
        .split_whitespace()
        .filter_map(|word| word.chars().find(|letter| letter.is_alphanumeric()));
    let first = words.next();
    let last = words.next_back();
    let letters = first.into_iter().chain(last);
    letters.flat_map(char::to_uppercase).collect()
}

/// The accounts by the names of their services, as an object literal of a script in plain ASCII.
pub fn accounts_literal(accounts: impl IntoIterator<Item = (Service, ShownAccount)>) -> String {
    let by_name: BTreeMap<&str, ShownAccount> = accounts
        .into_iter()
        .map(|(service, account)| (service.name(), account))
        .collect();
    ascii_json(&by_name).unwrap_or_else(|| "{}".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_are_those_of_the_first_and_the_last_word() {
        for (name, initials) in [
            ("Ada King Lovelace", "AL"),
            ("ada", "A"),
            ("ada@example.com", "A"),
            ("(Ada) \u{5D0}\u{5D1}", "A\u{5D0}"),
            ("\u{DF}", "SS"),
            ("- !", ""),
            ("", ""),
        ] {
            assert_eq!(initials_of(name), initials, "{name:?}");
        }
    }

    #[test]
    fn the_accounts_are_told_by_the_names_of_their_services() {
        let identity = |name: Option<&str>, email: Option<&str>| {
            AccountIdentity::new(name.map(str::to_owned), email.map(str::to_owned), None).unwrap()
        };
        let known = |identity| ShownAccount::Known(AccountRow::new(&identity, None));
        assert_eq!(
            accounts_literal([
                (
                    Service::Chatgpt,
                    known(identity(Some("Ada Lovelace"), Some("ada@example.com")))
                ),
                (Service::Claude, known(identity(Some("\u{C9}va"), None))),
            ]),
            r#"{"Anthropic":{"name":"\u00c9va","initials":"\u00c9","picture":null},"OpenAI":{"name":"ada@example.com","initials":"AL","picture":null}}"#
        );
        let awaited = accounts_literal([(Service::Claude, ShownAccount::Awaited)]);
        assert_eq!(awaited, r#"{"Anthropic":null}"#);
        assert_eq!(accounts_literal([]), "{}");
    }
}
