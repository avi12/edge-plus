//! Runs whether or not the window is open. The window listens to it rather than
//! running watchers of its own, so there is one watcher of each and a boot
//! launch with no window is still the listener.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use crate::edge::edge_watch;
use crate::edge::version::edge_build::BuildChange;
use crate::platform::service::paused_toast;
use crate::platform::service::poll_thread::PollThread;
use crate::platform::settings::{ColorMode, Settings};
use crate::setup::update_watch::{ReadyUpdate, UpdateWatch};
use crate::themes::edge_theme_watch::{self, WearChange};
use crate::themes::theme_library;
use crate::themes::theme_watch::{self, ThemeRefresh};

/// What the watchers saw, raised on a watcher's thread.
#[derive(Clone, Debug)]
pub(crate) enum ServiceEvent {
    BuildChanged,
    /// An Edge browser process started (once it got the DLL, with auto-inject
    /// on) or closed: the window re-reads its state.
    BrowsersChanged,
    ThemeRefreshed(ThemeRefresh),
    /// The user chose Edge's default theme inside Edge: the slot of the current
    /// Windows mode now says so.
    EdgeWentDefault(ColorMode),
    /// Edge wears another theme: "In use" moves.
    EdgeThemeChanged,
    /// A newer release is downloaded and checked.
    UpdateReady,
    /// The paused-features toast was clicked: open the window.
    ToastClicked,
}

type Listener = Arc<dyn Fn(ServiceEvent) + Send + Sync>;

struct Service {
    edge: PollThread,
    themes: PollThread,
    edge_theme: PollThread,
    updates: UpdateWatch,
}

static SERVICE: OnceLock<Service> = OnceLock::new();
static LISTENER: OnceLock<Listener> = OnceLock::new();
/// A toast is only for when no window is open.
static IS_WINDOW_OPEN: AtomicBool = AtomicBool::new(false);

fn raise(event: ServiceEvent) {
    if let Some(listener) = LISTENER.get() {
        listener(event);
    }
}

/// Once per process; `listener` hears every event.
pub(crate) fn start(listener: impl Fn(ServiceEvent) + Send + Sync + 'static) {
    let _ = LISTENER.set(Arc::new(listener));
    theme_library::sync_local_names();
    theme_library::register_all(&Settings::load().theming);
    SERVICE.get_or_init(|| Service {
        edge: edge_watch::start(
            |change| on_build_changed(&change),
            || raise(ServiceEvent::BrowsersChanged),
        ),
        themes: theme_watch::start(|refresh| raise(ServiceEvent::ThemeRefreshed(refresh))),
        edge_theme: edge_theme_watch::start(|change| {
            raise(match change {
                WearChange::WentDefault(mode) => ServiceEvent::EdgeWentDefault(mode),
                WearChange::Other => ServiceEvent::EdgeThemeChanged,
            });
        }),
        updates: UpdateWatch::start(|_ready| raise(ServiceEvent::UpdateReady)),
    });
}

fn on_build_changed(change: &BuildChange) {
    if !IS_WINDOW_OPEN.load(Ordering::SeqCst) {
        paused_toast::show_once_per_build(change, || raise(ServiceEvent::ToastClicked));
    }
    raise(ServiceEvent::BuildChanged);
}

pub(crate) fn set_window_open(is_open: bool) {
    IS_WINDOW_OPEN.store(is_open, Ordering::SeqCst);
}

/// The switch was turned on: look now rather than at the next scheduled check.
pub(crate) fn check_for_update_soon() {
    if let Some(service) = SERVICE.get() {
        service.updates.check_soon();
    }
}

/// The downloaded release waiting for a restart, if any.
#[must_use]
pub(crate) fn pending_update() -> Option<ReadyUpdate> {
    SERVICE.get().and_then(|service| service.updates.pending())
}

/// Stops every watcher before the process ends, so none is cut off mid-write.
pub(crate) fn stop() {
    if let Some(service) = SERVICE.get() {
        service.edge.stop();
        service.themes.stop();
        service.edge_theme.stop();
        service.updates.stop();
    }
}
