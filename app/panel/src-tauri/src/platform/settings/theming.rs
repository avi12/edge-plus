//! The theming choices: the themes listed, which one light and dark wear, and
//! what each wore before.

use serde::{Deserialize, Serialize};

use crate::platform::settings::null_as_default;
use crate::themes::theme_order;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ThemeSource {
    #[default]
    Store,
    Local,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub(crate) enum ColorMode {
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ThemeEntry {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub source: ThemeSource,
    /// The store URL or local path it was added from.
    #[serde(default)]
    pub origin: String,
}

/// An empty light / dark id means Edge's default theme.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Theming {
    #[serde(deserialize_with = "null_as_default")]
    pub themes: Vec<ThemeEntry>,
    #[serde(deserialize_with = "null_as_default")]
    pub light: String,
    #[serde(deserialize_with = "null_as_default")]
    pub dark: String,
    /// The ids of all themes, own and Edge's, in display order (see
    /// `theme_order::combined`); empty means the default order.
    #[serde(deserialize_with = "null_as_default")]
    pub order: Vec<String>,
    /// The themes each slot wore before its current one, the latest last: what
    /// a slot goes back to when its theme is removed. Edge's default theme is
    /// one of them, as an empty id.
    #[serde(deserialize_with = "null_as_default")]
    pub light_history: Vec<String>,
    #[serde(deserialize_with = "null_as_default")]
    pub dark_history: Vec<String>,
}

/// How many earlier themes a slot remembers.
const HISTORY_LIMIT: usize = 8;

impl Theming {
    /// The slot of `mode` wears `id`, and the one it wore before is remembered.
    pub(crate) fn assign(&mut self, mode: ColorMode, id: &str) {
        let previous = self.slot(mode).to_owned();
        let is_change = previous != id;
        let history = self.history_mut(mode);
        history.retain(|earlier| earlier != id);
        if is_change {
            history.retain(|earlier| earlier != &previous);
            history.push(previous);
            let excess = history.len().saturating_sub(HISTORY_LIMIT);
            history.drain(..excess);
        }
        id.clone_into(self.slot_mut(mode));
    }

    fn slot_mut(&mut self, mode: ColorMode) -> &mut String {
        match mode {
            ColorMode::Light => &mut self.light,
            ColorMode::Dark => &mut self.dark,
        }
    }

    fn history_mut(&mut self, mode: ColorMode) -> &mut Vec<String> {
        match mode {
            ColorMode::Light => &mut self.light_history,
            ColorMode::Dark => &mut self.dark_history,
        }
    }

    /// The theme id the slot of `mode` wears; empty is Edge's default theme.
    #[must_use]
    pub(crate) fn slot(&self, mode: ColorMode) -> &str {
        match mode {
            ColorMode::Light => &self.light,
            ColorMode::Dark => &self.dark,
        }
    }

    /// The slot goes back to Edge's default theme; every theme stays listed.
    pub(crate) fn clear_slot(&mut self, mode: ColorMode) {
        self.assign(mode, "");
    }

    pub(crate) fn add_or_replace(&mut self, entry: ThemeEntry) {
        match self.themes.iter_mut().find(|theme| theme.id == entry.id) {
            Some(existing) => *existing = entry,
            None => self.themes.push(entry),
        }
    }

    /// `entry` takes the place of the theme `old_id`: its position, its slots,
    /// its order and its history carry over, so a theme that moved folders is
    /// the same theme to the panel.
    pub(crate) fn relink(&mut self, old_id: &str, entry: ThemeEntry) {
        let new_id = entry.id.clone();
        let rename = |id: &mut String| {
            let is_replaced = id == old_id;
            if is_replaced {
                id.clone_from(&new_id);
            }
        };
        self.themes.retain(|theme| theme.id != new_id);
        match self.themes.iter_mut().find(|theme| theme.id == old_id) {
            Some(existing) => *existing = entry,
            None => self.themes.push(entry),
        }
        rename(&mut self.light);
        rename(&mut self.dark);
        self.order.iter_mut().for_each(rename);
        self.light_history.iter_mut().for_each(rename);
        self.dark_history.iter_mut().for_each(rename);
    }

    pub(crate) fn reorder(&mut self, ids: &[String]) {
        self.themes = theme_order::ordered(&self.themes, ids);
        self.order = ids.to_vec();
    }

    /// Whether the light or the dark slot wears the theme.
    pub(crate) fn is_assigned(&self, id: &str) -> bool {
        self.light == id || self.dark == id
    }

    /// A slot that wore the theme goes back to the theme it wore before, when
    /// that is still `is_available`, and else to Edge's default theme. The
    /// theme, and any earlier one no longer available, is forgotten from
    /// every slot's history.
    pub(crate) fn unassign(&mut self, id: &str, is_available: impl Fn(&str) -> bool) {
        for mode in [ColorMode::Light, ColorMode::Dark] {
            let history = self.history_mut(mode);
            history
                .retain(|earlier| earlier != id && (earlier.is_empty() || is_available(earlier)));
            let previous = history.last().cloned();
            let is_other_theme = self.slot(mode) != id;
            if is_other_theme {
                continue;
            }
            let back_to = previous.unwrap_or_default();
            self.history_mut(mode).retain(|earlier| earlier != &back_to);
            back_to.clone_into(self.slot_mut(mode));
        }
    }

    /// A theme only Edge knows is gone: its slots and its place in the order.
    pub(crate) fn forget_edge_theme(&mut self, id: &str, is_available: impl Fn(&str) -> bool) {
        self.unassign(id, is_available);
        self.order.retain(|ordered| ordered != id);
    }

    pub(crate) fn remove(&mut self, id: &str, is_available: impl Fn(&str) -> bool) {
        self.themes.retain(|theme| theme.id != id);
        self.forget_edge_theme(id, is_available);
    }
}
