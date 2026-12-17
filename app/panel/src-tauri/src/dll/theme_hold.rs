//! The theme Edge+ is installing without being asked to wear it. Edge makes a
//! theme it has just installed the active one; the DLL is told which one to
//! keep installed and off (config wire, `hold_id`), until the install has
//! landed. In memory only: after a restart nothing is being installed.

use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use crate::dll::dll_sync;
use crate::platform::locking::lock;
use crate::platform::settings;

/// Long enough for Edge to download, install and build the theme.
const HOLD_DURATION: Duration = Duration::from_secs(30);

static HELD: Mutex<String> = Mutex::new(String::new());

fn guard() -> std::sync::MutexGuard<'static, String> {
    lock(&HELD)
}

/// The id held now, empty for none.
#[must_use]
pub(crate) fn held() -> String {
    guard().clone()
}

/// Holds `id` and tells the running Edge, before the install that would make
/// it active starts; lets go again after `HOLD_DURATION`.
pub(crate) fn hold(id: &str) {
    id.clone_into(&mut guard());
    push();
    let id = id.to_owned();
    thread::spawn(move || {
        thread::sleep(HOLD_DURATION);
        let is_still_held = *guard() == id;
        if is_still_held {
            guard().clear();
            push();
        }
    });
}

/// Lets go of `id` at once, when a theme added without Shift is added again
/// with it.
pub(crate) fn release(id: &str) {
    let is_held = *guard() == id;
    if is_held {
        guard().clear();
        push();
    }
}

fn push() {
    dll_sync::apply(&settings::locked());
}
