//! Following the window in front, to tell when it reaches under the
//! island, such as a maximized browser whose tabs sit at the top edge.
//!
//! A worker thread subscribes with `SetWinEventHook` in out-of-context
//! mode, which only queues events for this thread and loads nothing into
//! other processes:
//!
//! - foreground changes and minimizing, for every app;
//! - moves and resizes, for the process of the app in front only. The
//!   subscription moves along when another app comes to the front, so the
//!   cursor and caret movements of every other app never wake Islet.
//!
//! Each event checks the front window's frame against the island's zone
//! with a few cheap calls, and reports only changes. Nothing runs while
//! windows are left alone.

use std::cell::RefCell;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use islet_core::cover;
use islet_core::fullscreen::Foreground;
use islet_core::layout::Rect;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MonitorFromRect, MonitorFromWindow,
};
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, DispatchMessageW, EVENT_OBJECT_LOCATIONCHANGE, EVENT_SYSTEM_FOREGROUND,
    EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, GetClassNameW, GetForegroundWindow,
    GetMessageW, GetWindowRect, GetWindowThreadProcessId, IsIconic, KillTimer, MSG, OBJID_WINDOW,
    PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetTimer, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WM_APP, WM_QUIT, WM_TIMER,
};

use crate::fullscreen::{is_plainly_maximized, to_rect};

/// Posted to the worker thread when the zone changed.
const WM_RECHECK: u32 = WM_APP + 1;

/// How long to wait, in milliseconds, before looking again for a window
/// that was announced in front before it was.
const SETTLE: u32 = 50;

/// Errors from starting the cover watcher.
#[derive(Debug, thiserror::Error)]
pub enum CoverError {
    #[error("failed to start the cover watcher thread")]
    Thread(#[source] std::io::Error),
    #[error("failed to subscribe to foreground changes")]
    Hook,
    #[error("the cover watcher thread stopped")]
    Stopped,
}

/// What the cover watcher tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverEvent {
    /// The window in front started (`true`) or stopped (`false`) covering
    /// the zone.
    Covered(bool),
    /// An ordinary maximized window came to the front on the island's
    /// monitor, or the one in front became one.
    Maximized,
}

/// Tells whether the window in front covers the island's zone.
///
/// Dropping the watcher removes every subscription and stops its thread.
#[derive(Debug)]
pub struct CoverWatcher {
    thread: u32,
    zone: Arc<Mutex<Option<Rect>>>,
}

impl CoverWatcher {
    /// Starts watching. `on_event` runs on the worker thread. Nothing is
    /// reported until a zone is set.
    ///
    /// # Errors
    ///
    /// Returns an error if the thread or its foreground subscription
    /// cannot be set up.
    pub fn start(on_event: impl Fn(CoverEvent) + Send + 'static) -> Result<Self, CoverError> {
        let zone = Arc::new(Mutex::new(None));
        let (ready_tx, ready_rx) = mpsc::channel();
        let shared = Arc::clone(&zone);
        thread::Builder::new()
            .name("islet-cover".to_owned())
            .spawn(move || run(&ready_tx, shared, Box::new(on_event)))
            .map_err(CoverError::Thread)?;
        let thread = ready_rx.recv().map_err(|_| CoverError::Stopped)??;
        Ok(Self { thread, zone })
    }

    /// Sets the zone the island's line can take up, in physical screen
    /// pixels, and checks the window in front against it.
    pub fn set_zone(&self, zone: Rect) {
        *self.zone.lock().unwrap_or_else(PoisonError::into_inner) = Some(zone);
        // SAFETY: posting a plain message to the worker thread, which has
        // a message queue. If it has stopped, the post fails harmlessly.
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_RECHECK, WPARAM(0), LPARAM(0));
        }
    }
}

impl Drop for CoverWatcher {
    fn drop(&mut self) {
        // SAFETY: as in `set_zone`. `WM_QUIT` ends the thread's loop.
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

/// What the worker thread knows, for the event callbacks.
struct State {
    zone: Arc<Mutex<Option<Rect>>>,
    on_event: Box<dyn Fn(CoverEvent)>,
    covered: bool,
    /// Whether the window in front is an ordinary maximized one.
    maximized: bool,
    /// The window in front at the last check.
    front: HWND,
    /// The process whose moves are followed, and that subscription.
    followed: Option<(u32, HWINEVENTHOOK)>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn run(
    ready: &Sender<Result<u32, CoverError>>,
    zone: Arc<Mutex<Option<Rect>>>,
    on_event: Box<dyn Fn(CoverEvent)>,
) {
    let mut msg = MSG::default();
    // SAFETY: creates this thread's message queue, so posts to it work
    // from now on; `msg` outlives the call.
    unsafe {
        let _ = PeekMessageW(&raw mut msg, None, 0, 0, PM_NOREMOVE);
    }

    let hooks: Vec<HWINEVENTHOOK> = [
        (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
        (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
    ]
    .into_iter()
    .map(|(min, max)| subscribe(min, max, 0))
    .collect();
    if hooks.iter().any(HWINEVENTHOOK::is_invalid) {
        unhook_all(&hooks);
        let _ = ready.send(Err(CoverError::Hook));
        return;
    }

    STATE.set(Some(State {
        zone,
        on_event,
        covered: false,
        maximized: false,
        front: HWND::default(),
        followed: None,
    }));
    // SAFETY: plain query without arguments.
    let _ = ready.send(Ok(unsafe { GetCurrentThreadId() }));

    loop {
        // SAFETY: a standard message loop for this thread's hooks and
        // posted messages; `msg` outlives each call.
        let result = unsafe { GetMessageW(&raw mut msg, None, 0, 0) };
        if result.0 <= 0 {
            // `WM_QUIT` from the watcher being dropped, or an error.
            break;
        }
        if msg.hwnd.is_invalid() && msg.message == WM_RECHECK {
            check();
        } else if msg.hwnd.is_invalid() && msg.message == WM_TIMER {
            // SAFETY: stopping the timer `check_again` started on this
            // thread, which only has to go off once.
            unsafe {
                let _ = KillTimer(None, msg.wParam.0);
            }
            check();
        } else {
            // SAFETY: dispatching the message just retrieved.
            unsafe { DispatchMessageW(&raw const msg) };
        }
    }

    if let Some(state) = STATE.take()
        && let Some((_, hook)) = state.followed
    {
        unhook_all(&[hook]);
    }
    unhook_all(&hooks);
}

/// Subscribes to events `min` to `max` of process `process`, or of every
/// process for 0. Returns an invalid handle on failure.
fn subscribe(min: u32, max: u32, process: u32) -> HWINEVENTHOOK {
    // SAFETY: an out-of-context hook only queues calls to `on_win_event`
    // on this thread, which runs a message loop until the hook is removed.
    unsafe {
        SetWinEventHook(
            min,
            max,
            None,
            Some(on_win_event),
            process,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    }
}

fn unhook_all(hooks: &[HWINEVENTHOOK]) {
    for hook in hooks.iter().filter(|hook| !hook.is_invalid()) {
        // SAFETY: removing a hook this thread installed.
        unsafe {
            let _ = UnhookWinEvent(*hook);
        }
    }
}

unsafe extern "system" fn on_win_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    // Only whole windows matter, not the controls inside them.
    if object != OBJID_WINDOW.0 || child != CHILDID_SELF.cast_signed() {
        return;
    }
    // A move or resize only matters for the window in front.
    if event == EVENT_OBJECT_LOCATIONCHANGE
        && STATE.with_borrow(|state| state.as_ref().is_none_or(|state| state.front != hwnd))
    {
        return;
    }
    check();
    // Now and then a window that just opened is announced a moment before
    // it is in front. Nothing else tells once it is, so look again.
    // SAFETY: plain query without arguments.
    if event == EVENT_SYSTEM_FOREGROUND && hwnd != unsafe { GetForegroundWindow() } {
        tracing::debug!("a window was announced before it is in front, looking again");
        check_again();
    }
}

/// Runs one more check on this thread after [`SETTLE`].
fn check_again() {
    // SAFETY: a timer without a window or callback only posts `WM_TIMER`
    // to this thread, whose message loop stops it.
    if unsafe { SetTimer(None, 0, SETTLE, None) } == 0 {
        tracing::debug!("failed to look at the window in front again");
    }
}

/// Looks at the window in front, follows its process, and reports changes.
fn check() {
    let events = STATE.with_borrow_mut(|state| state.as_mut().map(update));
    STATE.with_borrow(|state| {
        if let Some(state) = state {
            for event in events.into_iter().flatten().flatten() {
                (state.on_event)(event);
            }
        }
    });
}

fn update(state: &mut State) -> [Option<CoverEvent>; 2] {
    // SAFETY: plain query without arguments.
    let front = unsafe { GetForegroundWindow() };
    let switched = state.front != front;
    state.front = front;
    let process = process_of(front);
    follow(state, process);

    // Islet's own launcher takes the front while the user types in it,
    // which says nothing about the apps under the island.
    // SAFETY: plain query without arguments.
    if process == unsafe { GetCurrentProcessId() } {
        return [None; 2];
    }
    let Some(zone) = *state.zone.lock().unwrap_or_else(PoisonError::into_inner) else {
        return [None; 2];
    };
    let foreground = classify(front, zone);

    let maximized = foreground == Foreground::App && is_plainly_maximized(front);
    let became_maximized = maximized && (switched || !state.maximized);
    state.maximized = maximized;

    let covered = cover::is_covered(foreground, frame(front), zone);
    let cover_changed = covered != state.covered;
    state.covered = covered;
    if cover_changed {
        tracing::debug!(covered, "window in front changed how it covers the island");
    }
    [
        cover_changed.then_some(CoverEvent::Covered(covered)),
        became_maximized.then_some(CoverEvent::Maximized),
    ]
}

/// Moves the move-and-resize subscription to `process`.
fn follow(state: &mut State, process: u32) {
    if state.followed.map(|(followed, _)| followed) == Some(process) {
        return;
    }
    if let Some((_, hook)) = state.followed.take() {
        unhook_all(&[hook]);
    }
    if process == 0 {
        return;
    }
    let hook = subscribe(
        EVENT_OBJECT_LOCATIONCHANGE,
        EVENT_OBJECT_LOCATIONCHANGE,
        process,
    );
    if hook.is_invalid() {
        tracing::debug!(process, "failed to follow the moves of the app in front");
    } else {
        state.followed = Some((process, hook));
    }
}

fn process_of(window: HWND) -> u32 {
    if window.is_invalid() {
        return 0;
    }
    let mut process = 0;
    // SAFETY: `process` outlives the call; a stale handle returns 0.
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
    process
}

/// Classifies `front` relative to the monitor that holds `zone`.
fn classify(front: HWND, zone: Rect) -> Foreground {
    if front.is_invalid() {
        return Foreground::None;
    }
    let mut buffer = [0u16; 64];
    // SAFETY: `front` is a window handle from the system; a stale handle
    // makes the call fail and return 0.
    let len = unsafe { GetClassNameW(front, &mut buffer) };
    let class = String::from_utf16_lossy(&buffer[..usize::try_from(len).unwrap_or(0)]);
    let zone = to_win_rect(zone);
    // SAFETY: monitor lookups only read positions; `zone` outlives the call.
    let (front_monitor, island_monitor) = unsafe {
        (
            MonitorFromWindow(front, MONITOR_DEFAULTTONULL),
            MonitorFromRect(&raw const zone, MONITOR_DEFAULTTONEAREST),
        )
    };
    let same_monitor = !front_monitor.is_invalid() && front_monitor == island_monitor;
    Foreground::classify(&class, same_monitor)
}

/// The visible frame of `window`, without the invisible resize borders, or
/// `None` while it is minimized or gone.
fn frame(window: HWND) -> Option<Rect> {
    // SAFETY: plain query; a stale handle returns `FALSE`.
    if window.is_invalid() || unsafe { IsIconic(window) }.as_bool() {
        return None;
    }
    let mut rect = RECT::default();
    // SAFETY: `rect` outlives the calls and has the size passed.
    let visible = unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut rect).cast(),
            u32::try_from(size_of::<RECT>()).unwrap_or(0),
        )
    };
    if visible.is_err() {
        // SAFETY: as above.
        unsafe { GetWindowRect(window, &raw mut rect) }.ok()?;
    }
    Some(to_rect(rect))
}

fn to_win_rect(rect: Rect) -> RECT {
    let right = i64::from(rect.origin.x) + i64::from(rect.size.width);
    let bottom = i64::from(rect.origin.y) + i64::from(rect.size.height);
    RECT {
        left: rect.origin.x,
        top: rect.origin.y,
        right: i32::try_from(right).unwrap_or(i32::MAX),
        bottom: i32::try_from(bottom).unwrap_or(i32::MAX),
    }
}
