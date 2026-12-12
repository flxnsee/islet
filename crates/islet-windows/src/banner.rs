//! Hearing when Windows shows a notification banner, so the island can
//! peek at the notification.
//!
//! Windows only tells packaged apps when a notification comes:
//! `UserNotificationListener::NotificationChanged` fails with "Element not
//! found" for Islet. Reading the notifications every few seconds would
//! cost CPU all the time. So a worker thread follows the banner instead:
//! Windows shows it in a window of `ShellExperienceHost.exe`, which gets a
//! name when it is first made, for the first banner, and is then hidden
//! by cloaking and uncloaked for each new one.
//!
//! The thread subscribes with `SetWinEventHook` in out-of-context mode to
//! name changes and uncloaking in that one process (with the few kinds of
//! events between them, which it ignores), which only queues events for this
//! thread and loads nothing into it. Every few minutes it looks again
//! which process that is, in case Windows started a new one. Windows shows
//! no banner while Do not disturb is on, or for an app whose banners the
//! user turned off, and then nothing is heard either.

use std::cell::RefCell;
use std::sync::mpsc::{self, Sender};
use std::thread;

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, DispatchMessageW, EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_UNCLOAKED, GetClassNameW,
    GetMessageW, KillTimer, MSG, OBJID_WINDOW, PM_NOREMOVE, PeekMessageW, PostThreadMessageW,
    SetTimer, WINEVENT_OUTOFCONTEXT, WM_QUIT, WM_TIMER,
};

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
    /// The processes that show banners, and the subscriptions to them.
    followed: Vec<(u32, HWINEVENTHOOK)>,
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
        followed: Vec::new(),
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
    if let Some(state) = STATE.take() {
        for (_, hook) in state.followed {
            unhook(hook);
        }
    }
}

/// Subscribes to the banner's events in the processes that show it, unless
/// they are the ones followed already.
fn follow() {
    let hosts = find_hosts();
    STATE.with_borrow_mut(|state| {
        let Some(state) = state else {
            return;
        };
        if state
            .followed
            .iter()
            .map(|(process, _)| *process)
            .eq(hosts.iter().copied())
        {
            return;
        }
        for (_, hook) in state.followed.drain(..) {
            unhook(hook);
        }
        if hosts.is_empty() {
            tracing::debug!("no process shows notification banners yet");
        }
        for process in hosts {
            // SAFETY: an out-of-context hook only queues calls to
            // `on_win_event` on this thread, which runs a message loop
            // until the hook is removed.
            let hook = unsafe {
                SetWinEventHook(
                    EVENT_OBJECT_NAMECHANGE,
                    EVENT_OBJECT_UNCLOAKED,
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
                state.followed.push((process, hook));
            }
        }
    });
}

fn unhook(hook: HWINEVENTHOOK) {
    // SAFETY: removing a hook this thread installed.
    unsafe {
        let _ = UnhookWinEvent(hook);
    }
}

/// The processes of `ShellExperienceHost.exe`, by their names in a
/// snapshot of the running processes. The banner window only exists
/// while a banner shows, so it cannot be found any other way beforehand.
/// There is one for each signed-in user; only this user's sends events
/// here.
fn find_hosts() -> Vec<u32> {
    // SAFETY: a snapshot of the process list, closed below.
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return Vec::new();
    };
    let mut hosts = Vec::new();
    let mut entry = PROCESSENTRY32W {
        dwSize: u32::try_from(size_of::<PROCESSENTRY32W>()).unwrap_or(0),
        ..PROCESSENTRY32W::default()
    };
    // SAFETY: `entry` has its size set and outlives each call.
    let mut more = unsafe { Process32FirstW(snapshot, &raw mut entry) }.is_ok();
    while more {
        let len = entry
            .szExeFile
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(entry.szExeFile.len());
        if is_host(&String::from_utf16_lossy(&entry.szExeFile[..len])) {
            hosts.push(entry.th32ProcessID);
        }
        // SAFETY: as above.
        more = unsafe { Process32NextW(snapshot, &raw mut entry) }.is_ok();
    }
    // SAFETY: closing the snapshot opened above, once.
    unsafe {
        let _ = CloseHandle(snapshot);
    }
    hosts.sort_unstable();
    hosts
}

/// Whether the program at `path` is the one that shows banners.
fn is_host(path: &str) -> bool {
    path.rsplit(['\\', '/'])
        .next()
        .is_some_and(|name| name.eq_ignore_ascii_case(BANNER_HOST))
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
    event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    // Only whole windows of the banner's kind, not the controls in them.
    if !matches!(event, EVENT_OBJECT_NAMECHANGE | EVENT_OBJECT_UNCLOAKED)
        || object != OBJID_WINDOW.0
        || child != CHILDID_SELF.cast_signed()
        || !is_banner_class(window)
    {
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
