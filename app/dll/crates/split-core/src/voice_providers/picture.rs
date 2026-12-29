//! A picture as the box draws it: a provider's logo, or the icon of a button.

use serde::Serialize;

/// A picture made of filled shapes.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Picture {
    /// What SVG's `viewBox` says: left, top, width and height.
    pub(super) view_box: &'static str,
    pub(super) shapes: &'static [Shape],
}

#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct Shape {
    /// A color as CSS writes it.
    fill: &'static str,
    /// SVG path data.
    path: &'static str,
}

pub(super) const fn shape(fill: &'static str, path: &'static str) -> Shape {
    Shape { fill, path }
}
