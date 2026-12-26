//! Following the windows the taskbar would show, as they open, close,
//! change title, minimize, flash or come to the front.
//!
//! A hidden window on a worker thread registers for the shell's taskbar
//! notifications with `RegisterShellHookWindow`, and the thread subscribes
//! to foreground, minimize and cloak events with `SetWinEventHook` in
//! out-of-context mode. Both only post messages to Islet's own thread and
//! load nothing into other processes. Every event just starts a short
//! timer; when it fires, the windows are listed once, so bursts of events
//! cost one refresh and nothing runs while windows are left alone.
//!
//! Commands and icon requests from the app are carried out on the same
//! thread, where COM is set up for the shell calls they need. The thread
//! also owns the pinned apps: it starts them, and saves them whenever the
//! user pins, unpins or moves one. The launcher's list of installed apps
//! is read here too, so starting one or drawing its icon works the same
//! way as for a pin.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use islet_core::apps::{AppKey, AppsCommand, RunningApp, RunningApps, WindowId};
use islet_core::launcher::{self, InstalledApp};
use islet_core::pins::{Pin, PinStore, PinnedApp, Pins};
use islet_core::system::RecentFile;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, CreateWindowExW, DefWindowProcW, DeregisterShellHookWindow, DestroyWindow,
    DispatchMessageW, EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND,
    EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, GetMessageW, KillTimer, MSG,
    OBJID_WINDOW, PostMessageW, PostQuitMessage, RegisterClassW, RegisterShellHookWindow,
    RegisterWindowMessageW, SetTimer, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP,
    WM_CLOSE, WM_DESTROY, WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::w;

use crate::apps::{
    AppSource, EndError, WindowLister, app_icon, foreground_window, launch, perform, recent_files,
};
use crate::launcher::{LauncherError, apps_folder};

/// How long to wait for more events after the first one before listing
/// the windows again, in milliseconds.
const SETTLE_MS: u32 = 80;

/// Edge of the app icons sent to the UI, in pixels. Large enough to stay
/// sharp at 200% scale.
const ICON_SIZE: u32 = 64;

/// `HSHELL_REDRAW` with the high bit set: a window flashed.
const HSHELL_FLASH: usize = 0x8006;

/// Posted to the watcher window when a request is waiting.
const WM_REQUEST: u32 = WM_APP + 1;

const TIMER_ID: usize = 1;

/// What the island shows about running apps, after a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppsChange {
    /// The apps with listed windows, in the order they appeared.
    pub apps: Vec<RunningApp>,
    /// The pinned apps, in the order the user chose.
    pub pins: Vec<PinnedApp>,
    /// The app whose window just started asking for attention, if any.
    pub attention: Option<AppKey>,
}

/// Errors from starting or using the app watcher.
#[derive(Debug, thiserror::Error)]
pub enum AppsError {
    #[error("failed to start the app watcher thread")]
    Thread(#[source] std::io::Error),
    #[error("failed to create the app watcher window")]
    Window(#[source] windows::core::Error),
    #[error("failed to register for taskbar notifications")]
    ShellHook,
    #[error("the app watcher thread stopped")]
    Stopped,
    #[error("failed to read the installed apps")]
    Installed(#[source] LauncherError),
    #[error("failed to end the app")]
    End(#[source] EndError),
}

enum Request {
    Command(AppsCommand),
    Launch(AppKey, Sender<bool>),
    End(AppKey, Sender<Result<(), EndError>>),
    Icon(AppKey, Sender<Option<String>>),
    Installed(Sender<Result<Vec<InstalledApp>, LauncherError>>),
    Recent(AppKey, Sender<Vec<RecentFile>>),
}

/// Follows running apps and acts on their windows.
///
/// Dropping the watcher closes its window, which unregisters every hook
/// and stops the thread.
#[derive(Debug)]
pub struct AppsWatcher {
    tx: Sender<Request>,
    /// The watcher window, as an address, since window handles cannot
    /// cross threads as they are.
    window: usize,
}

impl AppsWatcher {
    /// Starts watching. `on_change` runs on the worker thread with the
    /// current apps right away, then whenever what the island shows
    /// changes.
    ///
    /// Pins are read from `store` and saved back to it when they change.
    /// Without a store, pins last until Islet exits.
    ///
    /// # Errors
    ///
    /// Returns an error if the thread, its window or the shell hook cannot
    /// be set up.
    pub fn start(
        store: Option<PinStore>,
        on_change: impl Fn(AppsChange) + Send + 'static,
    ) -> Result<Self, AppsError> {
        let (tx, rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        thread::Builder::new()
            .name("islet-apps".to_owned())
            .spawn(move || run(&ready_tx, &rx, store, on_change))
            .map_err(AppsError::Thread)?;
        let window = ready_rx.recv().map_err(|_| AppsError::Stopped)??;
        Ok(Self { tx, window })
    }

    /// Carries out `command` on the worker thread. Failures are logged,
    /// since apps may refuse.
    ///
    /// # Errors
    ///
    /// Returns an error if the worker thread has stopped.
    pub fn send(&self, command: AppsCommand) -> Result<(), AppsError> {
        self.request(Request::Command(command))
    }

    /// Starts a launcher entry, returning whether the shell accepted it.
    ///
    /// # Errors
    ///
    /// Returns an error when the worker stops before answering.
    pub fn launch(&self, app: AppKey) -> Result<bool, AppsError> {
        let (reply, answer) = mpsc::channel();
        self.request(Request::Launch(app, reply))?;
        answer.recv().map_err(|_| AppsError::Stopped)
    }

    /// Ends the running `app` at once, without asking it. Its unsaved work
    /// is lost.
    ///
    /// # Errors
    ///
    /// Returns an error if the worker thread has stopped, the app is not
    /// running or must keep running, or Windows refused.
    pub fn end(&self, app: AppKey) -> Result<(), AppsError> {
        let (reply, answer) = mpsc::channel();
        self.request(Request::End(app, reply))?;
        answer
            .recv()
            .map_err(|_| AppsError::Stopped)?
            .map_err(AppsError::End)
    }

    /// The app's icon as a PNG `data:` URL, or `None` if the app is not
    /// listed or has no icon. Blocks until the worker thread has drawn it,
    /// which takes a few milliseconds.
    ///
    /// # Errors
    ///
    /// Returns an error if the worker thread has stopped.
    pub fn icon(&self, app: AppKey) -> Result<Option<String>, AppsError> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.request(Request::Icon(app, reply_tx))?;
        reply_rx.recv().map_err(|_| AppsError::Stopped)
    }

    /// The installed apps, as the launcher offers them, sorted by name.
    /// Blocks while the worker thread reads the shell's Apps folder, which
    /// takes some tens of milliseconds.
    ///
    /// Each app can then be started with [`AppsCommand::Launch`] and its
    /// icon loaded with [`AppsWatcher::icon`], like a pinned app.
    ///
    /// # Errors
    ///
    /// Returns an error if the worker thread has stopped or the folder
    /// cannot be read.
    pub fn installed(&self) -> Result<Vec<InstalledApp>, AppsError> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.request(Request::Installed(reply_tx))?;
        reply_rx
            .recv()
            .map_err(|_| AppsError::Stopped)?
            .map_err(AppsError::Installed)
    }

    /// The files the user opened lately in `app`. Blocks while the worker
    /// thread reads them.
    ///
    /// # Errors
    ///
    /// Returns an error if the worker thread has stopped.
    pub fn recent(&self, app: AppKey) -> Result<Vec<RecentFile>, AppsError> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.request(Request::Recent(app, reply_tx))?;
        reply_rx.recv().map_err(|_| AppsError::Stopped)
    }

    fn request(&self, request: Request) -> Result<(), AppsError> {
        self.tx.send(request).map_err(|_| AppsError::Stopped)?;
        // SAFETY: posting to the watcher's own window; if it is gone the
        // call fails and the request is never read.
        unsafe { PostMessageW(Some(hwnd(self.window)), WM_REQUEST, WPARAM(0), LPARAM(0)) }
            .map_err(|_| AppsError::Stopped)
    }
}

impl Drop for AppsWatcher {
    fn drop(&mut self) {
        // SAFETY: as in `request`.
        unsafe {
            let _ = PostMessageW(Some(hwnd(self.window)), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}

thread_local! {
    /// The watcher window of this thread, for the event callbacks.
    static WINDOW: Cell<usize> = const { Cell::new(0) };
    /// The message the shell sends taskbar notifications as.
    static SHELL_MESSAGE: Cell<u32> = const { Cell::new(0) };
    /// Whether the settle timer is running.
    static PENDING: Cell<bool> = const { Cell::new(false) };
    /// Whether the settle timer fired and the windows should be listed.
    static DUE: Cell<bool> = const { Cell::new(false) };
    /// Windows that flashed since the last refresh.
    static FLASHES: RefCell<Vec<WindowId>> = const { RefCell::new(Vec::new()) };
}

fn run(
    ready: &Sender<Result<usize, AppsError>>,
    rx: &Receiver<Request>,
    store: Option<PinStore>,
    on_change: impl Fn(AppsChange),
) {
    // SAFETY: initializing COM for this thread, undone at the end. The
    // shell objects used for names and icons need an apartment.
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let setup = Setup::new();
    match setup {
        Ok(setup) => {
            let _ = ready.send(Ok(setup.window as usize));
            let pins = store
                .as_ref()
                .map_or_else(|| Some(Pins::default()), load_pins);
            Worker {
                lister: WindowLister::new(),
                apps: RunningApps::default(),
                pins_unread: pins.is_none(),
                pins: pins.unwrap_or_default(),
                store,
                installed: HashMap::new(),
                on_change,
            }
            .run(rx);
            drop(setup);
        }
        Err(err) => {
            let _ = ready.send(Err(err));
        }
    }
    if com {
        // SAFETY: balances the successful `CoInitializeEx` above.
        unsafe { CoUninitialize() };
    }
}

/// The watcher window and its hooks, removed when dropped.
struct Setup {
    window: isize,
    hooks: Vec<HWINEVENTHOOK>,
}

impl Setup {
    fn new() -> Result<Self, AppsError> {
        let window = create_window().map_err(AppsError::Window)?;
        WINDOW.set(window.0 as usize);

        // SAFETY: registering this thread's own window; the message name
        // is a valid static wide string.
        unsafe {
            SHELL_MESSAGE.set(RegisterWindowMessageW(w!("SHELLHOOK")));
            if !RegisterShellHookWindow(window).as_bool() {
                let _ = DestroyWindow(window);
                return Err(AppsError::ShellHook);
            }
        }

        let ranges = [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
        ];
        let hooks = ranges
            .into_iter()
            .filter_map(|(min, max)| {
                // SAFETY: an out-of-context hook only queues calls to
                // `on_win_event` on this thread, which runs a message loop
                // until the hook is removed in `drop`.
                let hook = unsafe {
                    SetWinEventHook(
                        min,
                        max,
                        None,
                        Some(on_win_event),
                        0,
                        0,
                        WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                    )
                };
                if hook.is_invalid() {
                    tracing::warn!(min, max, "failed to subscribe to window events");
                    None
                } else {
                    Some(hook)
                }
            })
            .collect();

        Ok(Self {
            window: window.0 as isize,
            hooks,
        })
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
        // SAFETY: undoing the registrations made in `new` on this thread.
        unsafe {
            for hook in &self.hooks {
                let _ = UnhookWinEvent(*hook);
            }
            let window = hwnd(self.window as usize);
            let _ = DeregisterShellHookWindow(window);
            let _ = DestroyWindow(window);
        }
        WINDOW.set(0);
    }
}

/// Reads the saved pins, or returns `None` if they cannot be read. Islet
/// then runs without pins rather than not at all.
fn load_pins(store: &PinStore) -> Option<Pins> {
    match store.load() {
        Ok(pins) => {
            tracing::info!(pins = pins.len(), "loaded pinned apps");
            Some(pins)
        }
        Err(err) => {
            tracing::warn!(error = %err, path = %store.path().display(), "no pinned apps for now");
            None
        }
    }
}

struct Worker<F> {
    lister: WindowLister,
    apps: RunningApps,
    pins: Pins,
    /// Whether the saved pins could not be read yet. Nothing is saved
    /// until they are, which would replace them.
    pins_unread: bool,
    store: Option<PinStore>,
    /// How to start each app the launcher listed last.
    installed: HashMap<AppKey, AppSource>,
    on_change: F,
}

impl<F: Fn(AppsChange)> Worker<F> {
    fn run(mut self, rx: &Receiver<Request>) {
        self.refresh(true);
        let mut msg = MSG::default();
        loop {
            // SAFETY: a standard message loop for this thread's window and
            // hooks; `msg` outlives each call.
            let result = unsafe { GetMessageW(&raw mut msg, None, 0, 0) };
            if result.0 <= 0 {
                // `WM_QUIT` after the window was closed, or an error.
                return;
            }
            // SAFETY: dispatching the message just retrieved.
            unsafe { DispatchMessageW(&raw const msg) };

            while let Ok(request) = rx.try_recv() {
                self.handle(request);
            }
            if DUE.replace(false) {
                self.refresh(false);
            }
        }
    }

    fn handle(&mut self, request: Request) {
        match request {
            Request::Command(command) => self.command(command),
            Request::Launch(app, reply) => {
                let _ = reply.send(self.launch(&app));
            }
            Request::End(app, reply) => {
                let ended = self
                    .apps
                    .to_end(&app)
                    .ok_or(EndError::NotEndable)
                    .and_then(|windows| self.lister.end(&windows));
                let _ = reply.send(ended);
            }
            Request::Icon(app, reply) => {
                // The UI shares one copy across the row and the launcher.
                let icon = self
                    .source(&app)
                    .and_then(|source| app_icon(&source, ICON_SIZE))
                    .map(|icon| icon.data_url());
                let _ = reply.send(icon);
            }
            Request::Installed(reply) => {
                let _ = reply.send(self.read_installed());
            }
            Request::Recent(app, reply) => {
                let files = self
                    .source(&app)
                    .and_then(|source| source.aumid)
                    .map_or_else(Vec::new, |aumid| recent_files(&aumid));
                let _ = reply.send(files);
            }
        }
    }

    /// Reads the installed apps, and remembers how to start each one.
    fn read_installed(&mut self) -> Result<Vec<InstalledApp>, LauncherError> {
        let catalog = launcher::catalog(apps_folder()?);
        self.installed = catalog
            .iter()
            .map(|(app, entry)| {
                let source = AppSource {
                    aumid: Some(entry.id.clone()),
                    path: None,
                };
                (app.id.clone(), source)
            })
            .collect();
        tracing::debug!(apps = catalog.len(), "read installed apps");
        Ok(catalog.into_iter().map(|(app, _)| app).collect())
    }

    fn command(&mut self, command: AppsCommand) {
        let changes_pins = matches!(
            command,
            AppsCommand::Pin { .. } | AppsCommand::Unpin { .. } | AppsCommand::MovePin { .. }
        );
        if changes_pins && !self.read_pins() {
            return;
        }
        let changed = match command {
            AppsCommand::Launch { app } => {
                self.launch(&app);
                false
            }
            // A pinned app that is not running starts, like a taskbar pin.
            AppsCommand::Click { app }
                if !self.apps.is_running(&app) && self.pins.contains(&app) =>
            {
                self.launch(&app);
                false
            }
            AppsCommand::Pin { app, index } => match self.pin_for(&app) {
                Some(pin) => self.pins.pin(pin, index),
                None => {
                    tracing::debug!(?app, "cannot pin an app that is not running");
                    false
                }
            },
            AppsCommand::Unpin { app } => self.pins.unpin(&app),
            AppsCommand::MovePin { app, index } => self.pins.move_to(&app, index),
            command => {
                match self.apps.resolve(&command) {
                    Some((window, action)) => match perform(window, action) {
                        Ok(()) => tracing::debug!(?window, ?action, "window action sent"),
                        Err(err) => {
                            tracing::warn!(error = %err, ?window, ?action, "window action failed");
                        }
                    },
                    None => tracing::debug!(?command, "command for a window that is not listed"),
                }
                false
            }
        };
        if changed {
            self.save_pins();
            self.report(None);
        }
    }

    /// Where the app's name and icon come from: what its windows told the
    /// lister, its pin, or its entry in the launcher.
    fn source(&self, app: &AppKey) -> Option<AppSource> {
        self.lister
            .source(app)
            .cloned()
            .or_else(|| self.pins.get(app).map(AppSource::from))
            .or_else(|| self.installed.get(app).cloned())
    }

    /// A pin for a running app, with what its windows told the lister.
    fn pin_for(&self, app: &AppKey) -> Option<Pin> {
        if !self.apps.is_running(app) {
            return None;
        }
        let source = self.lister.source(app)?;
        let pin = Pin {
            name: self.lister.name(app).unwrap_or_default().to_owned(),
            aumid: source.aumid.clone(),
            path: source.path.clone(),
        };
        // The pin must stand for the same app as the windows, or the
        // running app would show twice.
        (pin.key().as_ref() == Some(app)).then_some(pin)
    }

    fn launch(&self, app: &AppKey) -> bool {
        let Some(source) = self.source(app) else {
            tracing::debug!(
                ?app,
                "cannot start an app that is not pinned, running or installed"
            );
            return false;
        };
        match launch(&source) {
            Ok(()) => {
                tracing::debug!(?app, "app started");
                true
            }
            Err(err) => {
                tracing::warn!(error = %err, ?app, "failed to start app");
                false
            }
        }
    }

    /// Reads the saved pins if that did not work before. Returns whether
    /// they are known now.
    fn read_pins(&mut self) -> bool {
        if self.pins_unread
            && let Some(store) = &self.store
        {
            match store.load() {
                Ok(pins) => {
                    tracing::info!(pins = pins.len(), "loaded pinned apps after all");
                    self.pins = pins;
                    self.pins_unread = false;
                }
                // Told at startup already, and this can happen often.
                Err(err) => tracing::debug!(error = %err, "still no pinned apps"),
            }
        }
        !self.pins_unread
    }

    fn save_pins(&self) {
        if let Some(store) = &self.store
            && let Err(err) = store.save(&self.pins)
        {
            tracing::warn!(error = %err, path = %store.path().display(), "failed to save pinned apps");
        }
    }

    fn report(&self, attention: Option<AppKey>) {
        let apps = self.apps.apps();
        let pins = self.pins.list();
        tracing::debug!(
            apps = apps.len(),
            pins = pins.len(),
            ?attention,
            "apps changed"
        );
        (self.on_change)(AppsChange {
            apps,
            pins,
            attention,
        });
    }

    /// Lists the windows again and reports what changed. The first
    /// refresh always reports, so the app starts with the current list.
    fn refresh(&mut self, first: bool) {
        let windows = self.lister.list();
        let mut changed = self.apps.update(windows, foreground_window()) || first;
        changed |= self.pins_unread && self.read_pins();
        let mut attention = None;
        for window in FLASHES.take() {
            if self.apps.flash(window) {
                changed = true;
                attention = self.apps.app_of(window).cloned();
            }
        }
        if changed {
            self.report(attention);
        }
    }
}

/// Starts the settle timer unless it is already running.
fn schedule() {
    if PENDING.replace(true) {
        return;
    }
    let window = hwnd(WINDOW.get());
    // SAFETY: a timer on this thread's own window, killed when it fires.
    if unsafe { SetTimer(Some(window), TIMER_ID, SETTLE_MS, None) } == 0 {
        // Without a timer, list the windows on the next message instead.
        PENDING.set(false);
        DUE.set(true);
    }
}

unsafe extern "system" fn on_win_event(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    // Only whole windows matter, not the controls inside them.
    if object == OBJID_WINDOW.0 && child == CHILDID_SELF.cast_signed() && !hwnd.is_invalid() {
        schedule();
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER if wparam.0 == TIMER_ID => {
            // SAFETY: killing the timer set in `schedule` on this window.
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER_ID);
            }
            PENDING.set(false);
            DUE.set(true);
            LRESULT(0)
        }
        WM_CLOSE => {
            // SAFETY: destroying this thread's own window.
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            // SAFETY: ends this thread's message loop.
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        WM_REQUEST => LRESULT(0),
        _ if msg == SHELL_MESSAGE.get() && msg != 0 => {
            // Every notification names a window in `lparam`. Window
            // created, destroyed, activated and retitled all just mean the
            // list may have changed.
            if wparam.0 == HSHELL_FLASH {
                FLASHES.with_borrow_mut(|flashes| flashes.push(WindowId(lparam.0 as i64)));
            }
            schedule();
            LRESULT(0)
        }
        // SAFETY: forwarding the message the system just gave us.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn create_window() -> windows::core::Result<HWND> {
    let class_name = w!("IsletAppsWatcher");
    // SAFETY: registering a class with a static name and a window
    // procedure that lives for the whole program, then creating a hidden
    // window of it that is never shown.
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance.into(),
            lpszClassName: class_name,
            ..WNDCLASSW::default()
        };
        // Fails harmlessly if a previous watcher registered it already.
        RegisterClassW(&raw const class);
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name,
            w!("Islet apps"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )
    }
}

fn hwnd(address: usize) -> HWND {
    HWND(address as *mut std::ffi::c_void)
}

#[cfg(test)]
mod tests {
    use std::fs::{self, OpenOptions};
    use std::os::windows::fs::OpenOptionsExt as _;

    use super::*;
    use crate::com::with_com;

    /// A worker that is not following any windows.
    fn worker(store: Option<PinStore>) -> Worker<impl Fn(AppsChange)> {
        Worker {
            lister: WindowLister::new(),
            apps: RunningApps::default(),
            pins: Pins::default(),
            pins_unread: false,
            store,
            installed: HashMap::new(),
            on_change: |_| {},
        }
    }

    #[test]
    fn a_removed_launcher_entry_reports_failure() {
        let (reply, answer) = mpsc::channel();
        let app = AppKey::from_aumid("missing").expect("key");
        worker(None).handle(Request::Launch(app, reply));
        assert!(!answer.recv().expect("launch result"));
    }

    #[test]
    fn an_app_that_is_not_running_is_not_ended() {
        let (reply, answer) = mpsc::channel();
        let app = AppKey::from_aumid("missing").expect("key");
        worker(None).handle(Request::End(app, reply));
        let ended = answer.recv().expect("answer");
        assert!(matches!(ended, Err(EndError::NotEndable)));
    }

    #[test]
    fn draws_an_icon_that_was_missing_before() {
        let exe = std::env::var("ComSpec").expect("command prompt");
        let app = AppKey::from_path(&exe).expect("key");
        let mut worker = worker(None);
        let icon = |worker: &mut Worker<_>| {
            let (reply, answer) = mpsc::channel();
            with_com(|| worker.handle(Request::Icon(app.clone(), reply)));
            answer.recv().expect("answer")
        };
        assert_eq!(icon(&mut worker), None, "nobody knows the app yet");

        let source = AppSource {
            aumid: None,
            path: Some(exe),
        };
        worker.installed.insert(app.clone(), source);
        let drawn = icon(&mut worker);
        assert!(drawn.is_some());

        // A stale request after the app disappears must not return its old icon.
        worker.installed.clear();
        assert_eq!(icon(&mut worker), None);
    }

    #[test]
    fn pins_survive_a_file_that_was_held_at_startup() {
        let dir = std::env::temp_dir().join(format!("islet-held-pins-{}", std::process::id()));
        let store = PinStore::new(dir.join("pins.json"));
        let pin = |name: &str| Pin {
            name: name.to_owned(),
            aumid: None,
            path: Some(format!(r"C:\Apps\{name}.exe")),
        };
        let [a, b] = ["A", "B"].map(|name| pin(name).key().expect("key"));
        let mut saved = Pins::default();
        saved.pin(pin("A"), None);
        saved.pin(pin("B"), None);
        store.save(&saved).expect("save");

        // As a backup or virus scanner does.
        let held = OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(store.path())
            .expect("held");
        assert!(load_pins(&store).is_none());
        let mut worker = worker(Some(store.clone()));
        worker.pins_unread = true;
        worker.command(AppsCommand::Unpin { app: a.clone() });
        drop(held);
        assert_eq!(store.load().expect("load"), saved, "left alone");

        // Once it can be read, the change is made to the saved pins.
        worker.command(AppsCommand::Unpin { app: a.clone() });
        let left = store.load().expect("load");
        assert!(left.contains(&b) && !left.contains(&a));
        fs::remove_dir_all(dir).expect("remove");
    }
}
