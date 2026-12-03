//! Each change is installed through Edge's own loader, persisted, and pushed to
//! the running Edge, so switching needs no restart.

use std::collections::HashSet;
use std::fs;
use std::thread;
use std::time::Duration;

use crate::dll::{dll_channel, dll_sync, dll_wear, theme_hold};
use crate::edge::edge_user_data;
use crate::platform::actions::action_error::{ActionError, ActionResult};
use crate::platform::actions::panel_log;
use crate::platform::settings::{self, ColorMode, Settings, ThemeEntry, ThemeSource, Theming};
use crate::themes::package::crx;
use crate::themes::sources::installed_themes::{self, InstalledTheme};
use crate::themes::sources::{external_extensions, store_package, store_url};
use crate::themes::theme_library::local_themes::{register_local, stored_crx};
use crate::ui::wording;

mod local_themes;

pub(crate) use crate::themes::theme_library::local_themes::{add_local, refresh_local};

/// Short, so the new theme is on screen for as short a time as can be: it is
/// put back the moment Edge reports wearing it.
/// How long a removal waits for Edge to move off the theme before uninstalling it.
const LEAVE_THEME_WAIT: Duration = Duration::from_secs(3);
const INSTALL_WATCH_INTERVAL: Duration = Duration::from_millis(25);
const RENAME_WATCH_POLLS: u32 = 60;
const RENAME_WATCH_INTERVAL: Duration = Duration::from_millis(500);

/// `assign_to` is the Windows mode the new theme is set for, when there is one; without one the theme
/// is installed and left off.
pub(crate) fn add_store(url: &str, assign_to: Option<ColorMode>) -> ActionResult<()> {
    let Some(parsed) = store_url::parse(url) else {
        return Err(ActionError::User(wording::NOT_A_STORE_LINK.to_owned()));
    };
    if let Some(reason) = store_package::refusal(&parsed.id, parsed.store) {
        return Err(ActionError::User(wording::store_theme_refused(&reason)));
    }
    hold_unless_used(&parsed.id, assign_to);
    // The link's slug may be cut short, so the name comes from the theme's own
    // manifest, read from its package in the store; the slug stands in when the
    // store cannot be reached, and the name is put right once Edge has it.
    let manifest_name = store_package::name(&parsed.id, parsed.store);
    let has_manifest_name = manifest_name.is_some();
    let name = manifest_name
        .or(parsed.name)
        .unwrap_or_else(|| parsed.id.clone());
    let id = parsed.id.clone();
    if !has_manifest_name {
        rename_when_installed(id.clone());
    }
    // Listed and assigned before Edge is asked to install it: Edge builds the
    // theme the moment it lands, and a theme already assigned to the mode is one
    // Edge+ applies itself, so Edge's "Installed theme ... Undo" bar stays away.
    change(|theming| {
        theming.add_or_replace(ThemeEntry {
            id: parsed.id,
            name,
            source: ThemeSource::Store,
            origin: url.trim().to_owned(),
        });
        if let Some(mode) = assign_to {
            theming.assign(mode, &id);
        }
    })?;
    external_extensions::install_store(&id, parsed.store)?;
    Ok(())
}

/// Edge turns on a theme it has just installed. A theme added without Shift is
/// to stay installed and off, so the DLL is told to keep it so, unless it is
/// one of the themes the panel already wears for a mode (installing it again is
/// an update, and must not take it off).
fn hold_unless_used(id: &str, assign_to: Option<ColorMode>) {
    let is_used_now = assign_to.is_some();
    if is_used_now {
        theme_hold::release(id);
    }
    let is_assigned = {
        let theming = Settings::load().theming;
        theming.light == id || theming.dark == id
    };
    let is_unused = !is_used_now && !is_assigned;
    if is_unused {
        theme_hold::hold(id);
    }
}

/// A store link names its theme by its slug, which the store may cut short;
/// once Edge has installed the theme, the name its own manifest gives replaces it.
fn rename_when_installed(id: String) {
    thread::spawn(move || {
        for _ in 0..RENAME_WATCH_POLLS {
            thread::sleep(RENAME_WATCH_INTERVAL);
            let Some(name) = installed_name(&id) else {
                continue;
            };
            let _ = change(|theming| {
                if let Some(theme) = theming.themes.iter_mut().find(|theme| theme.id == id) {
                    theme.name = name;
                }
            });
            return;
        }
    });
}

/// The name a theme's own manifest gives it.
fn manifest_name(crx_bytes: &[u8]) -> Option<String> {
    crx::zip(crx_bytes).ok().and_then(crx::read_zip_name)
}

/// A theme shows the name its manifest gives; the folder, file or link slug it
/// was added under is only the fallback, and themes added before that are
/// renamed here from their stored copy (local) or Edge's install (store).
pub(crate) fn sync_local_names() {
    let _gate = settings::gate();
    let mut settings = Settings::load();
    let mut is_changed = false;
    for theme in &mut settings.theming.themes {
        let found = match theme.source {
            ThemeSource::Local => fs::read(stored_crx(&theme.id))
                .ok()
                .and_then(|bytes| manifest_name(&bytes)),
            ThemeSource::Store => installed_name(&theme.id),
        };
        let Some(name) = found else {
            continue;
        };
        let is_renamed = theme.name != name;
        if is_renamed {
            theme.name = name;
            is_changed = true;
        }
    }
    if !is_changed {
        return;
    }

    if let Err(error) = settings.save() {
        panel_log::write_error("renaming the local themes from their manifests", &error);
    }
}

pub(crate) fn remove(id: &str) -> ActionResult<()> {
    let installed = installed_ids();
    change(|theming| theming.remove(id, |earlier| installed.contains(earlier)))?;
    uninstall_once_not_worn(id)
}

const DEFAULT_PROFILE: &str = "Default";

/// The theme Edge wears now, the panel's own included; empty for Edge's default
/// theme, None when unknown. The DLL's report while it is in Edge (exact at
/// once), else what Edge's Preferences say it will wear.
#[must_use]
pub(crate) fn worn_theme_id() -> Option<String> {
    let reported = dll_channel::is_loaded()
        .then(dll_wear::read)
        .flatten()
        .map(|wear| wear.theme_id);
    reported.or_else(|| {
        let preferences = edge_user_data::read_json(
            &edge_user_data::default_user_data()
                .join(DEFAULT_PROFILE)
                .join(edge_user_data::PREFERENCES_FILE),
        )?;
        Some(installed_themes::active_theme_id(Some(&preferences)).unwrap_or_default())
    })
}

pub(crate) fn reorder(ids: &[String]) -> ActionResult<()> {
    change(|theming| theming.reorder(ids))
}

pub(crate) fn assign(mode: ColorMode, id: &str) -> ActionResult<()> {
    change(|theming| theming.assign(mode, id))
}

/// A theme whose files are gone is taken off light and dark, so Edge goes back to its default theme.
pub(crate) fn unassign(id: &str) -> ActionResult<()> {
    let installed = installed_ids();
    change(|theming| theming.unassign(id, |earlier| installed.contains(earlier)))
}

/// Edge reads its external-extensions key when it starts, so a theme whose key
/// went missing (something cleaned it, or Edge uninstalled it) is written back
/// from the settings and the stored copy, ahead of the next Edge start.
pub(crate) fn register_all(theming: &Theming) {
    for theme in &theming.themes {
        let registered = match theme.source {
            ThemeSource::Store => register_store(theme),
            ThemeSource::Local => register_local(&theme.id),
        };
        if let Err(error) = registered {
            panel_log::write_error(&format!("registering the theme {}", theme.name), &error);
        }
    }
}

fn register_store(theme: &ThemeEntry) -> std::io::Result<()> {
    match store_url::parse(&theme.origin) {
        Some(parsed) => external_extensions::install_store(&parsed.id, parsed.store),
        None => Ok(()),
    }
}

/// The panel's own themes are installed in Edge too; each is listed once, so
/// only the ones the panel does not own are returned, in Edge's scan order.
#[must_use]
pub(crate) fn edge_themes_not_in(theming: &Theming) -> Vec<InstalledTheme> {
    installed_themes::scan(&edge_user_data::default_user_data())
        .into_iter()
        .filter(|theme| !theming.themes.iter().any(|own| own.id == theme.id))
        .collect()
}

/// Only a theme Edge installed from the external-extensions key can be
/// uninstalled from here; Edge's own settings are never edited.
pub(crate) fn remove_edge(id: &str) -> ActionResult<()> {
    if !external_extensions::is_registered(id) {
        return Err(ActionError::User(
            wording::EDGE_THEME_NOT_REMOVABLE.to_owned(),
        ));
    }
    let installed = installed_ids();
    change(|theming| theming.forget_edge_theme(id, |earlier| installed.contains(earlier)))?;
    uninstall_once_not_worn(id)
}

fn change(edit: impl FnOnce(&mut Theming)) -> ActionResult<()> {
    let _gate = settings::gate();
    let mut settings = Settings::load();
    edit(&mut settings.theming);
    settings.save()?;
    dll_sync::apply(&settings);
    Ok(())
}

/// Edge goes back to its default theme the moment the theme it wears is
/// uninstalled. The settings were changed first, so the DLL is already putting
/// the theme the slot goes back to on; the uninstall waits until Edge has left
/// the removed theme, so it is never worn for the instant between.
fn uninstall_once_not_worn(id: &str) -> ActionResult<()> {
    if dll_channel::is_loaded() {
        let polls = LEAVE_THEME_WAIT.as_millis() / INSTALL_WATCH_INTERVAL.as_millis();
        for _ in 0..polls {
            let is_not_worn = worn_theme_id().as_deref() != Some(id);
            if is_not_worn {
                break;
            }
            thread::sleep(INSTALL_WATCH_INTERVAL);
        }
    }
    external_extensions::uninstall(id)?;
    Ok(())
}

/// The ids of the themes Edge has installed now: what a slot can go back to.
fn installed_ids() -> HashSet<String> {
    installed_themes::scan(&edge_user_data::default_user_data())
        .into_iter()
        .map(|theme| theme.id)
        .collect()
}

/// A store link without a slug names nothing itself.
fn installed_name(id: &str) -> Option<String> {
    installed_themes::scan(&edge_user_data::default_user_data())
        .into_iter()
        .find(|theme| theme.id == id)
        .map(|theme| theme.name)
}
