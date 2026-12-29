//! The buttons under a provider's voices for the account they speak through.

use serde::Serialize;

use super::picture::{Picture, Shape, shape};

/// What a press asks for. The picker's script knows it by its name, and tells the DLL with the note
/// of that name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum AccountAction {
    /// The service's sign-in page, in a tab.
    SignIn,
    /// Its voices again, with the sign-in that Edge has.
    Connect,
    /// The service's own page, in a tab: only there the user can become somebody else.
    SwitchAccount,
    /// Nothing more is asked of the service. The user stays signed in to its site.
    Disconnect,
}

/// One of them, as the box shows it.
#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct AccountButton {
    pub(super) action: AccountAction,
    label: &'static str,
    icon: Picture,
}

/// Each of them, in the order they stand in.
pub(super) const ACCOUNT_BUTTONS: [AccountButton; 4] = [
    AccountButton {
        action: AccountAction::SignIn,
        label: "Sign in",
        icon: ARROW_INTO_A_DOOR,
    },
    AccountButton {
        action: AccountAction::Connect,
        label: "Connect",
        icon: ARROW_INTO_A_DOOR,
    },
    AccountButton {
        action: AccountAction::SwitchAccount,
        label: "Switch account",
        icon: TWO_ARROWS,
    },
    AccountButton {
        action: AccountAction::Disconnect,
        label: "Disconnect",
        icon: CROSS,
    },
];

const ARROW_INTO_A_DOOR: Picture = icon(&[
    of_the_text("M8.5 1.5H14v13H8.5V13h4V3h-4z"),
    of_the_text("M1.5 7.25h5.2L4.6 5.1l1.05-1.05L9.6 8l-3.95 3.95L4.6 10.9l2.1-2.15H1.5z"),
]);

const TWO_ARROWS: Picture = icon(&[
    of_the_text("M1.5 4.25h9.7L9.1 2.1l1.05-1.05L14.1 5l-3.95 3.95L9.1 7.9l2.1-2.15H1.5z"),
    of_the_text("M14.5 10.25H4.8L6.9 8.1 5.85 7.05 1.9 11l3.95 3.95L6.9 13.9l-2.1-2.15h9.7z"),
]);

const CROSS: Picture = icon(&[of_the_text(
    "M3.55 2.5 8 6.95l4.45-4.45 1.05 1.05L9.05 8l4.45 4.45-1.05 1.05L8 9.05 3.55 13.5 2.5 12.45 \
     6.95 8 2.5 3.55z",
)]);

const fn icon(shapes: &'static [Shape]) -> Picture {
    Picture {
        view_box: "0 0 16 16",
        shapes,
    }
}

/// Drawn in the color of the button's text.
const fn of_the_text(path: &'static str) -> Shape {
    shape("currentColor", path)
}
