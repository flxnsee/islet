//! Hearing when Windows shows a notification banner, so the island can
//! peek at the notification.
//!
//! Windows only tells packaged apps when a notification comes:
//! `UserNotificationListener::NotificationChanged` fails with "Element not
//! found" for Islet. Reading the notifications every few seconds would
//! cost CPU all the time. So a worker thread follows the banner instead:
//! Windows shows it in a window of `ShellExperienceHost.exe`, which takes a
//! new name as each banner comes up.
//!
//! The thread subscribes with `SetWinEventHook` in out-of-context mode to
//! name changes in that one process, which only queues events for this
//! thread and loads nothing into it. Every few minutes it looks again
//! which process that is, in case Windows started a new one. Windows shows
//! no banner while Do not disturb is on, or for an app whose banners the
//! user turned off, and then nothing is heard either.

use std::cell::RefCell;
use std::sync::mpsc::{self, Sender};
use std::thread;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, DispatchMessageW, EVENT_OBJECT_NAMECHANGE, EnumWindows, GetClassNameW,
    GetMessageW, GetWindowThreadProcessId, KillTimer, MSG, OBJID_WINDOW, PM_NOREMOVE, PeekMessageW,
    PostThreadMessageW, SetTimer, WINEVENT_OUTOFCONTEXT, WM_QUIT, WM_TIMER,
};
use windows::core::BOOL;

use crate::apps::Process;

/// The class of the window that shows the banners.
const BANNER_CLASS: &str = "Windows.UI.Core.CoreWindow";

/// The program that owns it.
const BANNER_HOST: &str = "ShellExperienceHost.exe";

/// How often the thread looks again for the process that shows banners,
/// in milliseconds.
const RESCAN_MS: u32 = 5 * 60 * 1000;

/// Errors from starting the banner watcher.
#[derive(Debug, thiserror::Error)]
pub enum BannerError {
    #[error("failed to start the banner watcher thread")]
    Thread(#[source] std::io::Error),
    #[error("the banner watcher thread stopped")]
    Stopped,
}

/// Calls back whenever Windows shows a notification banner.
///
/// Dropping the watcher removes its subscription and stops its thread.
#[derive(Debug)]
pub struct BannerWatcher {
    thread: u32,
}

impl BannerWatcher {
    /// Starts watching. `on_banner` runs on the worker thread, so it
    /// should hand any real work to another thread. It may also run when
    /// that window changes its name for another reason.
    ///
    /// # Errors
    ///
    /// Returns an error if the thread cannot be started.
    pub fn start(on_banner: impl Fn() + Send + 'static) -> Result<Self, BannerError> {
        let (ready_tx, ready_rx) = mpsc::channel();
        thread::Builder::new()
            .name("islet-banner".to_owned())
            .spawn(move || run(&ready_tx, Box::new(on_banner)))
            .map_err(BannerError::Thread)?;
        let thread = ready_rx.recv().map_err(|_| BannerError::Stopped)?;
        Ok(Self { thread })
    }
}

impl Drop for BannerWatcher {
    fn drop(&mut self) {
        // SAFETY: posting `WM_QUIT` to the worker thread, which has a
        // message queue; if it has stopped, the post fails harmlessly.
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

/// What the worker thread knows, for the event callback.
struct State {
    on_banner: Box<dyn Fn()>,
    /// The process that shows banners, and the subscription to it.
    followed: Option<(u32, HWINEVENTHOOK)>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn run(ready: &Sender<u32>, on_banner: Box<dyn Fn()>) {
    let mut msg = MSG::default();
    // SAFETY: creates this thread's message queue, so posts to it work
    // from now on; `msg` outlives the call.
    unsafe {
        let _ = PeekMessageW(&raw mut msg, None, 0, 0, PM_NOREMOVE);
    }
    STATE.set(Some(State {
        on_banner,
        followed: None,
    }));
    follow();
    // SAFETY: a thread timer without a window, which posts `WM_TIMER` to
    // this thread's queue until it is killed below.
    let timer = unsafe { SetTimer(None, 0, RESCAN_MS, None) };
    // SAFETY: plain query without arguments.
    let _ = ready.send(unsafe { GetCurrentThreadId() });

    loop {
        // SAFETY: a standard message loop for this thread's hook, timer
        // and posted messages; `msg` outlives each call.
        let result = unsafe { GetMessageW(&raw mut msg, None, 0, 0) };
        if result.0 <= 0 {
            // `WM_QUIT` from the watcher being dropped, or an error.
            break;
        }
        if msg.hwnd.is_invalid() && msg.message == WM_TIMER {
            follow();
        } else {
            // SAFETY: dispatching the message just retrieved.
            unsafe { DispatchMessageW(&raw const msg) };
        }
    }

    if timer != 0 {
        // SAFETY: killing the thread timer set above.
        unsafe {
            let _ = KillTimer(None, timer);
        }
    }
    if let Some(state) = STATE.take()
        && let Some((_, hook)) = state.followed
    {
        unhook(hook);
    }
}

/// Subscribes to name changes in the process that shows banners, if it
/// is not the one followed already.
fn follow() {
    let host = find_host();
    STATE.with_borrow_mut(|state| {
        let Some(state) = state else {
            return;
        };
        let followed = state.followed.map(|(process, _)| process);
        if followed == host {
            return;
        }
        if let Some((_, hook)) = state.followed.take() {
            unhook(hook);
        }
        let Some(process) = host else {
            tracing::debug!("no process shows notification banners yet");
            return;
        };
        // SAFETY: an out-of-context hook only queues calls to
        // `on_win_event` on this thread, which runs a message loop until
        // the hook is removed.
        let hook = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_NAMECHANGE,
                EVENT_OBJECT_NAMECHANGE,
                None,
                Some(on_win_event),
                process,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        if hook.is_invalid() {
            tracing::warn!(process, "failed to follow notification banners");
        } else {
            tracing::debug!(process, "following notification banners");
            state.followed = Some((process, hook));
        }
    });
}

fn unhook(hook: HWINEVENTHOOK) {
    // SAFETY: removing a hook this thread installed.
    unsafe {
        let _ = UnhookWinEvent(hook);
    }
}

/// The process of `ShellExperienceHost.exe` that has a banner window.
fn find_host() -> Option<u32> {
    let mut windows: Vec<HWND> = Vec::new();
    // SAFETY: `collect` only pushes into `windows`, which outlives the call.
    let listed = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut windows as isize)) };
    if listed.is_err() {
        return None;
    }
    let mut seen = Vec::new();
    windows.into_iter().find_map(|window| {
        let mut process = 0;
        // SAFETY: `process` outlives the call; a stale handle returns 0.
        unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
        if process == 0 || seen.contains(&process) {
            return None;
        }
        seen.push(process);
        let path = Process::open(process)?.image_path()?;
        is_host(&path).then_some(process)
    })
}

/// Whether the program at `path` is the one that shows banners.
fn is_host(path: &str) -> bool {
    path.rsplit(['\\', '/'])
        .next()
        .is_some_and(|name| name.eq_ignore_ascii_case(BANNER_HOST))
}

unsafe extern "system" fn collect(window: HWND, windows: LPARAM) -> BOOL {
    if is_banner_class(window) {
        // SAFETY: `windows` is the vector `find_host` passed in, alive for
        // the whole enumeration.
        let windows = unsafe { &mut *(windows.0 as *mut Vec<HWND>) };
        windows.push(window);
    }
    BOOL::from(true)
}

fn is_banner_class(window: HWND) -> bool {
    let mut class = [0_u16; 64];
    // SAFETY: the buffer outlives the call, which writes at most its length.
    let len = unsafe { GetClassNameW(window, &mut class) };
    let len = usize::try_from(len).unwrap_or(0);
    String::from_utf16_lossy(&class[..len]) == BANNER_CLASS
}

unsafe extern "system" fn on_win_event(
    _hook: HWINEVENTHOOK,
    _event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    // Only whole windows of the banner's kind, not the controls in them.
    if object != OBJID_WINDOW.0 || child != CHILDID_SELF.cast_signed() || !is_banner_class(window) {
        return;
    }
    STATE.with_borrow(|state| {
        if let Some(state) = state {
            (state.on_banner)();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_program_that_shows_banners() {
        assert!(is_host(
            r"C:\Windows\SystemApps\ShellExperienceHost_cw5n1h2txyewy\ShellExperienceHost.exe"
        ));
        assert!(is_host("shellexperiencehost.exe"));
        assert!(!is_host(r"C:\Windows\explorer.exe"));
    }
}
