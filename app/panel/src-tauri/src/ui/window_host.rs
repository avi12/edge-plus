//! The window's process: Node running ui/main.ts, which draws the `WinUI` window.
//! The core starts it on demand and talks to it over its stdin and stdout, one
//! JSON message per line (protocol.rs). The window renders the View it is sent
//! and asks for Actions; it never touches settings, Edge or the DLL.
//!
//! In a dev run the window's modules hot reload inside the one window process
//! (ui/main.ts serves them through a Vite dev server), so the core never
//! restarts the window for a source edit. Under `bun run dev:real` the "window"
//! this starts is a relay (`window_kit`'s `EDGEPLUS_WINDOW_COMMAND`) to a window
//! the dev server keeps up, so a rebuilt core finds the window still open.

use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;
use std::time::SystemTime;

use crate::platform::actions::action_error::{ActionError, ActionResult};
use crate::platform::actions::panel_actions;
use crate::platform::actions::panel_log;
use crate::platform::service::background_service::{self, ServiceEvent};
use crate::ui::inject_offer::{self, InjectOffer};
use crate::ui::panel_layout::{CardSlot, OwnCard};
use crate::ui::panel_state::PanelState;
use crate::ui::protocol::{
    Action, Bounds, CoreMessage, Incoming, RequestFrame, ResponseFrame, UiMessage, parse_incoming,
};
use crate::ui::{view, window_kit, wording};

/// Keeps Node's console from flashing up.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Ids of the core's requests to the window, increasing from 1.
static NEXT_REQUEST_ID: AtomicU32 = AtomicU32::new(1);

/// How the core decides what to do once the last window closes.
pub(crate) type OnLastClose = fn();

struct Session {
    id: u64,
    stdin: ChildStdin,
    /// What the window showed last; the Inject card's next state depends on it.
    offer: InjectOffer,
    bounds: Option<Bounds>,
    /// The kit's folder, which carries the runtime; None in a dev run.
    kit: Option<PathBuf>,
    /// The window found no Windows App runtime and is ending.
    is_runtime_missing: bool,
}

struct Host {
    session: Mutex<Option<Session>>,
    next_id: Mutex<u64>,
    on_last_close: OnLastClose,
    /// The runtime is installed once per process at most, so a broken install
    /// cannot loop.
    has_installed_runtime: AtomicBool,
}

static HOST: OnceLock<Host> = OnceLock::new();

fn host() -> Option<&'static Host> {
    HOST.get()
}

fn session() -> Option<MutexGuard<'static, Option<Session>>> {
    host().map(|host| lock(&host.session))
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Once, at start.
pub(crate) fn init(on_last_close: OnLastClose) {
    let _ = HOST.set(Host {
        session: Mutex::new(None),
        next_id: Mutex::new(0),
        on_last_close,
        has_installed_runtime: AtomicBool::new(false),
    });
}

#[must_use]
pub(crate) fn is_open() -> bool {
    session().is_some_and(|open| open.is_some())
}

/// Opens the window, or brings back the one already open.
pub(crate) fn show() {
    if is_open() {
        send(&CoreMessage::BringBack);
        return;
    }
    open(None, None);
}

/// The watchers' news, for the window while one is open.
pub(crate) fn on_service_event(event: &ServiceEvent) {
    match event {
        ServiceEvent::ToastClicked => show(),
        ServiceEvent::ThemeRefreshed(theme) => {
            send(&CoreMessage::Notice(
                theme.error.clone().unwrap_or_default(),
            ));
            if theme.is_gone {
                refresh();
            }
        }
        ServiceEvent::EdgeWentDefault(mode) => {
            send(&CoreMessage::Notice(wording::edge_went_default(*mode)));
            refresh();
        }
        ServiceEvent::BuildChanged
        | ServiceEvent::BrowsersChanged
        | ServiceEvent::EdgeThemeChanged
        | ServiceEvent::UpdateReady => {
            refresh();
        }
    }
}

fn open(placement: Option<Bounds>, status: Option<String>) {
    let Some(command) = window_kit::locate(window_kit::Entry::Window) else {
        panel_log::write("the window's scripts are missing; no window opened");
        return;
    };
    let spawned = Command::new(&command.program)
        .args(&command.arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
    let mut child = match spawned {
        Ok(child) => child,
        Err(error) => {
            panel_log::write_error("starting the window failed", &error);
            return;
        }
    };
    let (Some(stdin), Some(stdout), Some(stderr)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        return;
    };
    let Some(host) = host() else {
        return;
    };
    let id = {
        let mut next_id = lock(&host.next_id);
        *next_id += 1;
        *next_id
    };
    let replaced = lock(&host.session).replace(Session {
        id,
        stdin,
        offer: InjectOffer::Hidden,
        bounds: placement,
        kit: command.kit,
        is_runtime_missing: false,
    });
    background_service::set_window_open(true);
    if let Some(bounds) = placement {
        send(&CoreMessage::Place(bounds));
    }
    send_view(&panel_actions::load());
    if let Some(line) = status {
        send(&CoreMessage::Status(line));
    }
    if let Some(mut old) = replaced {
        write_line(&mut old.stdin, &request_frame(CoreMessage::Close));
    }
    thread::Builder::new()
        .name("window stderr".to_owned())
        .spawn(move || log_stderr(stderr))
        .ok();
    thread::Builder::new()
        .name("window link".to_owned())
        .spawn(move || listen(id, stdout, child))
        .ok();
}

fn log_stderr(stderr: impl std::io::Read) {
    for line in BufReader::new(stderr).lines().map_while(Result::ok) {
        panel_log::write(&format!("window: {line}"));
    }
}

/// Until the window's process ends; then, if it was still the window shown,
/// the core decides whether to keep running.
fn listen(id: u64, stdout: impl std::io::Read, mut child: Child) {
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        match parse_incoming(&line) {
            Ok(Incoming::Request(frame)) => handle(id, frame),
            Ok(Incoming::Response) => {}
            Err(error) => panel_log::write_error("the window sent an unreadable message", &error),
        }
    }
    let _ = child.wait();
    let Some(host) = host() else {
        return;
    };
    let ended = {
        let mut session = lock(&host.session);
        let is_current = session.as_ref().is_some_and(|open| open.id == id);
        if is_current { session.take() } else { None }
    };
    let Some(ended) = ended else {
        return;
    };
    background_service::set_window_open(false);
    let should_install_runtime =
        ended.is_runtime_missing && !host.has_installed_runtime.swap(true, Ordering::SeqCst);
    if let Some(kit) = ended.kit.filter(|_| should_install_runtime) {
        match window_kit::install_runtime(&kit) {
            Ok(()) => return open(ended.bounds, None),
            Err(error) => {
                panel_log::write_error("installing the Windows App runtime failed", &error);
            }
        }
    }
    (host.on_last_close)();
}

fn handle(id: u64, frame: RequestFrame<UiMessage>) {
    let request = frame.id;
    match frame.message {
        UiMessage::RuntimeMissing => {
            if let Some(mut guard) = session()
                && let Some(open) = guard.as_mut().filter(|open| open.id == id)
            {
                open.is_runtime_missing = true;
            }
        }
        UiMessage::Refresh => refresh(),
        UiMessage::Bounds(bounds) => {
            if let Some(mut guard) = session()
                && let Some(open) = guard.as_mut().filter(|open| open.id == id)
            {
                open.bounds = Some(bounds);
            }
        }
        UiMessage::Action(action) => {
            thread::Builder::new()
                .name("window action".to_owned())
                .spawn(move || run(request, action))
                .ok();
        }
    }
}

/// Off the link's thread: an injection can wait on Edge.
fn run(request: u32, action: Action) {
    let is_restart_to_update = action == Action::RestartToUpdate;
    if is_restart_to_update {
        restart_to_update(request);
        return;
    }
    let error = match perform(action) {
        Ok(state) => {
            send_view(&state);
            None
        }
        Err(error) => Some(shown(&error)),
    };
    send_line(&ResponseFrame::of(request, error));
}

/// Only a User error carries a sentence for the window; anything else is
/// logged and said plainly.
fn shown(error: &ActionError) -> String {
    match error {
        ActionError::User(message) => message.clone(),
        ActionError::Internal(message) => {
            panel_log::write(&format!("panel action failed: {message}"));
            wording::ACTION_FAILED.to_owned()
        }
    }
}

fn perform(action: Action) -> ActionResult<PanelState> {
    match action {
        Action::SetSwitch { key, is_on } => match view::slot_of(key) {
            Some(CardSlot::Feature { feature, .. }) => panel_actions::set_feature(feature, is_on),
            Some(CardSlot::Own(own)) => set_own(own, is_on),
            None => Err(ActionError::Internal(format!("no card for {key:?}"))),
        },
        Action::Inject => Ok(panel_actions::inject()),
        Action::AddStoreTheme {
            url,
            should_use_now,
        } => panel_actions::add_store_theme(&url, should_use_now),
        Action::AddLocalTheme {
            path,
            should_use_now,
        } => panel_actions::add_local_theme(Path::new(&path), should_use_now),
        Action::RemoveTheme { id } => panel_actions::remove_theme(&id),
        Action::RemoveEdgeTheme { id } => panel_actions::remove_edge_theme(&id),
        Action::ReorderThemes { ids } => panel_actions::reorder_themes(&ids),
        Action::MoveTheme { id, offset } => panel_actions::move_theme(&id, offset),
        Action::AssignTheme { mode, id } => panel_actions::assign_theme(mode, &id),
        Action::RestartToUpdate => Err(ActionError::Internal(
            "restart to update is not a state change".to_owned(),
        )),
    }
}

fn set_own(own: OwnCard, is_on: bool) -> ActionResult<PanelState> {
    match own {
        OwnCard::StartWithWindows => panel_actions::set_start_with_windows(is_on),
        OwnCard::AutoInject => panel_actions::set_auto_inject(is_on),
        OwnCard::AutoUpdate => panel_actions::set_auto_update(is_on),
    }
}

/// The new exe waits for this process to end, which is done here once the
/// swap succeeded.
fn restart_to_update(request: u32) {
    match panel_actions::restart_to_update() {
        Ok(()) => {
            background_service::stop();
            std::process::exit(0);
        }
        Err(error) => {
            panel_log::write(&format!("restarting into the update failed: {error}"));
            send_line(&ResponseFrame::of(
                request,
                Some(wording::UPDATE_FAILED.to_owned()),
            ));
        }
    }
}

fn refresh() {
    if is_open() {
        send_view(&panel_actions::load());
    }
}

fn send_view(state: &PanelState) {
    let message = {
        let Some(mut guard) = session() else {
            return;
        };
        let Some(open) = guard.as_mut() else {
            return;
        };
        open.offer = inject_offer::next(open.offer, state);
        CoreMessage::View(Box::new(view::build(
            state,
            open.offer,
            background_service::pending_update().as_ref(),
        )))
    };
    send(&message);
}

/// Sent as a request with a fresh id; the window's answers are not tracked.
fn send(message: &CoreMessage) {
    send_line(&request_frame(message.clone()));
}

fn request_frame(message: CoreMessage) -> RequestFrame<CoreMessage> {
    let timestamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |elapsed| u64::try_from(elapsed.as_millis()).unwrap_or(0));
    RequestFrame {
        id: NEXT_REQUEST_ID.fetch_add(1, Ordering::Relaxed),
        message,
        timestamp,
    }
}

fn send_line(frame: &impl serde::Serialize) {
    if let Some(mut guard) = session()
        && let Some(open) = guard.as_mut()
    {
        write_line(&mut open.stdin, frame);
    }
}

fn write_line(stdin: &mut ChildStdin, frame: &impl serde::Serialize) {
    let Ok(mut line) = serde_json::to_string(frame) else {
        return;
    };
    line.push('\n');
    let _ = stdin
        .write_all(line.as_bytes())
        .and_then(|()| stdin.flush());
}
