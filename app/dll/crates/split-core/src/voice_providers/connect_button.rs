//! The button under a provider's voices while nobody is signed in to it.

use serde::Serialize;

use super::picture::{Picture, shape};

/// The button, as the box shows it. A press opens the service's sign-in page in a tab; Edge keeps the
/// sign-in, and the voices come by themselves.
#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct ConnectButton {
    label: &'static str,
    icon: Picture,
}

pub(super) const CONNECT_BUTTON: ConnectButton = ConnectButton {
    label: "Connect",
    icon: ARROW_INTO_A_DOOR,
};

/// Drawn in the color of the button's text.
const ARROW_INTO_A_DOOR: Picture = Picture {
    view_box: "0 0 16 16",
    shapes: &[
        shape("currentColor", "M8.5 1.5H14v13H8.5V13h4V3h-4z"),
        shape(
            "currentColor",
            "M1.5 7.25h5.2L4.6 5.1l1.05-1.05L9.6 8l-3.95 3.95L4.6 10.9l2.1-2.15H1.5z",
        ),
    ],
};
