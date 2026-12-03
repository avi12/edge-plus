//! The user's own themes, from a folder, .zip or .crx: packed and checked,
//! stored under the data folder, listed, refreshed and registered with Edge.

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use crate::dll::{dll_channel, dll_sync};
use crate::platform::actions::action_error::{ActionError, ActionResult};
use crate::platform::actions::panel_log;
use crate::platform::paths;
use crate::platform::settings::{self, ColorMode, Settings, ThemeEntry, ThemeSource, Theming};
use crate::themes::package::theme_manifest::ThemeFileError;
use crate::themes::package::{crx, edge_loader, theme_packer};
use crate::themes::sources::external_extensions;
use crate::themes::theme_library::{
    change, hold_unless_used, manifest_name, uninstall_once_not_worn,
};
use crate::ui::wording;

const CRX_EXTENSION: &str = "crx";
/// Edge installs a re-installed local theme a moment later; the DLL is asked to
/// re-apply the active theme once that has landed.
const REAPPLY_DELAYS: [Duration; 3] = [
    Duration::from_millis(1500),
    Duration::from_millis(2500),
    Duration::from_millis(5000),
];
/// A local theme as Edge's loader takes it.
struct LocalCrx {
    id: String,
    version: String,
    crx: Vec<u8>,
}

/// A folder, .zip or .crx; `assign_to` as for `add_store`.
pub(crate) fn add_local(path: &Path, assign_to: Option<ColorMode>) -> ActionResult<()> {
    let local = local_theme_crx(path)?;
    let stored = stored_crx(&local.id);
    fs::create_dir_all(paths::themes_root())?;
    fs::write(&stored, &local.crx)?;
    hold_unless_used(&local.id, assign_to);
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .filter(|stem| !stem.is_empty());
    let name = manifest_name(&local.crx)
        .or(stem)
        .unwrap_or_else(|| local.id.clone());
    let id = local.id.clone();
    let origin = path.to_string_lossy().into_owned();
    let mut moved_from = None;
    change(|theming| {
        // Looked up under the settings gate, so it is the entry that is replaced.
        moved_from = same_theme_under_another_id(theming, &id, &name, &origin);
        let entry = ThemeEntry {
            id: id.clone(),
            name,
            source: ThemeSource::Local,
            origin,
        };
        match &moved_from {
            Some(old_id) => theming.relink(old_id, entry),
            None => theming.add_or_replace(entry),
        }
        // Assigned before Edge is asked to install it, so Edge's "Installed
        // theme ... Undo" bar stays away (see `add_store`).
        if let Some(mode) = assign_to {
            theming.assign(mode, &id);
        }
    })?;
    external_extensions::install_local(&id, &stored, &local.version)?;
    if let Some(old_id) = moved_from {
        // The theme is already in place under its new id; a failed clean-up of
        // the old copy must not fail the add.
        if let Err(error) = uninstall_once_not_worn(&old_id) {
            panel_log::write_error("removing the theme's old copy", &error);
        }
    }
    Ok(())
}
/// A local theme already listed that is this one: from the same folder, or
/// (the folder moved, which gives it a new id) the same name whose old folder
/// is gone. It is kept installed and reloaded under the new id, not listed
/// twice.
fn same_theme_under_another_id(
    theming: &Theming,
    id: &str,
    name: &str,
    origin: &str,
) -> Option<String> {
    theming
        .themes
        .iter()
        .filter(|theme| theme.source == ThemeSource::Local && theme.id != id)
        .find(|theme| {
            let is_same_folder = paths::fold_case(&theme.origin) == paths::fold_case(origin);
            let is_same_name_from_gone_folder =
                theme.name == name && !Path::new(&theme.origin).exists();
            is_same_folder || is_same_name_from_gone_folder
        })
        .map(|theme| theme.id.clone())
}

/// A theme that fails its checks is refused before anything is installed, so
/// what Edge has is left as it was.
pub(crate) fn refresh_local(id: &str, origin: &str) -> ActionResult<()> {
    let local = local_theme_crx(Path::new(origin))?;
    let is_other_id = local.id != id;
    if is_other_id {
        return Err(ActionError::User(wording::IDENTITY_CHANGED.to_owned()));
    }
    let stored = stored_crx(id);
    fs::write(&stored, &local.crx)?;
    external_extensions::install_local(id, &stored, &local.version)?;
    {
        let _gate = settings::gate();
        dll_sync::apply(&Settings::load());
    }
    for delay in REAPPLY_DELAYS {
        thread::sleep(delay);
        dll_channel::signal_config_changed();
    }
    Ok(())
}

/// From the copy stored when it was added or last refreshed, so a theme whose
/// source folder has moved is still registered.
pub(crate) fn register_local(id: &str) -> std::io::Result<()> {
    let stored = stored_crx(id);
    let bytes = fs::read(&stored)?;
    let Ok(info) = crx::read(&bytes) else {
        return Ok(());
    };
    external_extensions::install_local(id, &stored, &info.version)
}

pub(crate) fn stored_crx(id: &str) -> PathBuf {
    paths::themes_root().join(format!("{id}.{CRX_EXTENSION}"))
}

/// What is wrong with the theme is worded for the user; an I/O failure is
/// logged and said plainly.
fn local_theme_crx(source: &Path) -> ActionResult<LocalCrx> {
    let is_crx = source
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(CRX_EXTENSION));
    let packed = if is_crx {
        fs::read(source)
            .map_err(ThemeFileError::Unreadable)
            .and_then(|bytes| {
                let info = crx::read(&bytes)?;
                Ok(LocalCrx {
                    id: info.id,
                    version: info.version,
                    crx: bytes,
                })
            })
    } else {
        theme_packer::pack(source, &paths::theme_keys()).map(|packed| LocalCrx {
            id: packed.id,
            version: packed.version,
            crx: packed.crx,
        })
    };
    let checked = packed.and_then(|local| {
        edge_loader::check(crx::zip(&local.crx)?)?;
        Ok(local)
    });
    checked.map_err(|error| match error {
        ThemeFileError::Invalid(message) => ActionError::User(message),
        ThemeFileError::Unreadable(error) => {
            panel_log::write_error(
                &format!("reading the theme at {}", source.display()),
                &error,
            );
            ActionError::User(wording::THEME_FILES_UNREADABLE.to_owned())
        }
    })
}
