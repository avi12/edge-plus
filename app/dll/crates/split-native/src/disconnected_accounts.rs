//! The file that keeps which accounts are left alone (split-core's `disconnected_accounts`).

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use split_core::disconnected_accounts::{AccountUse, DISCONNECTED_FILE_NAME, DisconnectedAccounts};
use split_core::online_voices::Service;

use crate::voice_lists::save_whole;

/// Whether `folder` says that `service` may be asked with the user's sign-in.
pub(crate) fn use_kept_in(folder: &Path, service: Service) -> AccountUse {
    kept_in(folder).use_of(service)
}

/// Keeps in `folder` that `service` is `wanted`. Whether that is what the file says now.
pub(crate) fn keep_use_in(folder: &Path, service: Service, wanted: AccountUse) -> bool {
    let kept = kept_in(folder);
    if kept.use_of(service) == wanted {
        return true;
    }
    if folder.as_os_str().is_empty() {
        return false;
    }
    let Some(text) = kept.with(service, wanted).to_text() else {
        return false;
    };
    save_whole(&folder.join(DISCONNECTED_FILE_NAME), &text).is_ok()
}

fn kept_in(folder: &Path) -> DisconnectedAccounts {
    if folder.as_os_str().is_empty() {
        return DisconnectedAccounts::default();
    }
    match fs::read_to_string(folder.join(DISCONNECTED_FILE_NAME)) {
        Ok(text) => DisconnectedAccounts::from_text(&text),
        Err(failure) if failure.kind() == ErrorKind::NotFound => DisconnectedAccounts::default(),
        Err(_) => DisconnectedAccounts::every_account(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_stays_disconnected_until_it_is_connected_again() {
        let folder = std::env::temp_dir().join("edgeplus-disconnected-accounts");
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join(DISCONNECTED_FILE_NAME);
        let _absent = fs::remove_file(&file);
        let use_of = |service| use_kept_in(&folder, service);
        assert!(keep_use_in(&folder, Service::Claude, AccountUse::Connected));
        assert!(!file.exists(), "nothing changed, so nothing is written");
        assert!(keep_use_in(
            &folder,
            Service::Claude,
            AccountUse::Disconnected
        ));
        assert_eq!(use_of(Service::Claude), AccountUse::Disconnected);
        assert_eq!(use_of(Service::Chatgpt), AccountUse::Connected);
        fs::write(&file, "{ not json").unwrap();
        assert_eq!(use_of(Service::Chatgpt), AccountUse::Disconnected);
        assert!(keep_use_in(&folder, Service::Claude, AccountUse::Connected));
        assert_eq!(use_of(Service::Claude), AccountUse::Connected);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn without_a_folder_nobody_can_be_disconnected() {
        let nowhere = Path::new("");
        assert!(!keep_use_in(
            nowhere,
            Service::Claude,
            AccountUse::Disconnected
        ));
        assert_eq!(use_kept_in(nowhere, Service::Claude), AccountUse::Connected);
    }
}
