//! The words of the row that tells who is signed in to a provider, under its voices.

use serde::Serialize;

/// The row, as the box shows it. A press of its button opens a page of the service in a tab, where the
/// user signs in as somebody else.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct AccountRowWords {
    /// Before the name.
    signed_in_as: &'static str,
    /// Of an account without a name.
    signed_in: &'static str,
    switch_account: &'static str,
}

pub(super) const ACCOUNT_ROW_WORDS: AccountRowWords = AccountRowWords {
    signed_in_as: "Signed in as",
    signed_in: "Signed in",
    switch_account: "Switch account",
};
