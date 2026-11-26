//! Everything the window can ask for; the window never touches settings, Edge
//! or the DLL itself. Each can block (an injection waits for Edge), so the core
//! runs them off its message thread.

use std::path::Path;

use crate::dll::{dll_channel, dll_sync};
use crate::edge::version::{edge_build, edge_support};
use crate::edge::{dev_mode_prompt, edge_watch};
use crate::platform::actions::action_error::{ActionError, ActionResult};
use crate::platform::service::background_service;
use crate::platform::settings::{self, ColorMode, Feature, Settings};
use crate::setup::{start_with_windows, update_watch};
use crate::themes::{edge_theme_watch, theme_library, theme_order};
use crate::ui::panel_state::PanelState;

#[must_use]
pub(crate) fn load() -> PanelState {
    read(&Settings::load())
}

pub(crate) fn set_feature(feature: Feature, is_on: bool) -> ActionResult<PanelState> {
    let _gate = settings::gate();
    let mut settings = Settings::load();
    settings.features.set(feature, is_on);
    settings.save()?;
    let is_dll_feature = feature != Feature::QuietDevMode;
    if is_dll_feature {
        dll_sync::apply(&settings);
    } else if is_on {
        arm_dev_mode_waiter();
    }
    Ok(read(&settings))
}

pub(crate) fn set_start_with_windows(is_on: bool) -> ActionResult<PanelState> {
    start_with_windows::set(is_on)?;
    Ok(load())
}

/// Turning it on also injects into an Edge that is open without the DLL. Like
/// inject, it returns once the DLL is live, so the state shows the outcome.
pub(crate) fn set_auto_inject(is_on: bool) -> ActionResult<PanelState> {
    let _gate = settings::gate();
    let mut settings = Settings::load();
    settings.is_auto_inject_enabled = is_on;
    settings.save()?;
    if is_on {
        dll_sync::apply_and_wait_for_load(&settings);
    }
    Ok(read(&settings))
}

/// Turning it on looks for a newer release at once, so the card can appear
/// without waiting for the next scheduled check.
pub(crate) fn set_auto_update(is_on: bool) -> ActionResult<PanelState> {
    let _gate = settings::gate();
    let mut settings = Settings::load();
    settings.is_auto_update_enabled = is_on;
    settings.save()?;
    if is_on {
        background_service::check_for_update_soon();
    }
    Ok(read(&settings))
}

/// The Inject button: the DLL into every Edge browser process missing it. The
/// returned state's `is_split_loaded` is the outcome the button shows.
pub(crate) fn inject() -> PanelState {
    let _gate = settings::gate();
    let settings = Settings::load();
    dll_sync::apply_and_wait_for_load(&settings);
    read(&settings)
}

/// A new theme added with Shift held is set for the Windows mode that is on now.
fn mode_to_use_now(should_use_now: bool) -> Option<ColorMode> {
    should_use_now.then(edge_theme_watch::current_mode)
}

pub(crate) fn add_store_theme(url: &str, should_use_now: bool) -> ActionResult<PanelState> {
    theme_library::add_store(url, mode_to_use_now(should_use_now))?;
    Ok(load())
}

pub(crate) fn add_local_theme(path: &Path, should_use_now: bool) -> ActionResult<PanelState> {
    theme_library::add_local(path, mode_to_use_now(should_use_now))?;
    Ok(load())
}

pub(crate) fn remove_theme(id: &str) -> ActionResult<PanelState> {
    theme_library::remove(id)?;
    Ok(load())
}

pub(crate) fn remove_edge_theme(id: &str) -> ActionResult<PanelState> {
    theme_library::remove_edge(id)?;
    Ok(load())
}

pub(crate) fn reorder_themes(ids: &[String]) -> ActionResult<PanelState> {
    theme_library::reorder(ids)?;
    Ok(load())
}

/// Moves a theme up (negative) or down the combined list, stopping at either end.
pub(crate) fn move_theme(id: &str, offset: i32) -> ActionResult<PanelState> {
    let theming = Settings::load().theming;
    let edge = theme_library::edge_themes_not_in(&theming);
    let ids: Vec<String> = theme_order::combined(&theming.themes, &edge, &theming.order)
        .iter()
        .map(|theme| theme.id().to_owned())
        .collect();
    theme_library::reorder(&theme_order::moved(&ids, id, offset))?;
    Ok(load())
}

pub(crate) fn assign_theme(mode: ColorMode, id: &str) -> ActionResult<PanelState> {
    theme_library::assign(mode, id)?;
    Ok(load())
}

/// Puts the downloaded release in place and starts it; the caller then ends
/// this process. The new exe swaps its own DLL into Edge, so no Edge restart.
pub(crate) fn restart_to_update() -> ActionResult<()> {
    let update = background_service::pending_update()
        .ok_or_else(|| ActionError::Internal("no update is ready to install".to_owned()))?;
    update_watch::restart_into(&update)?;
    Ok(())
}

fn arm_dev_mode_waiter() {
    if let Ok(executable) = std::env::current_exe() {
        let _ = edge_native::start_detached(&dev_mode_prompt::waiter_command_line(&executable));
    }
}

fn read(settings: &Settings) -> PanelState {
    let edge_build = edge_watch::current_build();
    PanelState {
        features: settings.features,
        theming: settings.theming.clone(),
        edge_themes: theme_library::edge_themes_not_in(&settings.theming),
        worn_theme: theme_library::worn_theme_id(),
        is_edge_running: !edge_native::browser_pids().is_empty(),
        is_start_with_windows: start_with_windows::is_enabled(),
        is_split_loaded: dll_channel::is_loaded(),
        is_split_wanted: dll_sync::is_wanted(settings),
        is_auto_inject: settings.is_auto_inject_enabled,
        is_auto_update: settings.is_auto_update_enabled,
        edge_build,
        supported_edge_build: edge_build::pinned(),
        support: edge_support::support_now(edge_build),
    }
}
