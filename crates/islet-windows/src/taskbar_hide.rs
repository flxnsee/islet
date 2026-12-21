//! Hiding the taskbar's windows, so it does not slide in from its screen
//! edge either.
//!
//! An auto-hidden taskbar still has a window at the edge that waits for
//! the pointer. `ShowWindow` hides that window, on every monitor. Explorer
//! shows some of them again by itself, such as a second monitor's when the
//! main one hides, or a new one when a monitor is connected. A worker
//! thread hears that with `SetWinEventHook` in out-of-context mode, which
//! only queues events for this thread and loads nothing into Explorer, and
//! hides them again. Nothing runs while the taskbar is left alone.
//!
//! Windows does not undo this when Islet ends, so the caller has to
//! remember that the taskbar is hidden and call [`show_taskbars`] after a
//! crash. A restarted Explorer starts with visible windows.

use std::cell::RefCell;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, DispatchMessageW, EVENT_OBJECT_SHOW, FindWindowExW, GetClassNameW, GetMessageW,
    IsWindowVisible, MSG, OBJID_WINDOW, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SW_HIDE,
    SW_SHOWNA, ShowWindow, ShowWindowAsync, WINEVENT_OUTOFCONTEXT, WM_APP, WM_QUIT,
};
use windows::core::{PCWSTR, w};

use crate::tray_host::{process_of, taskbar};

/// The classes of the taskbar's windows: the main one, and the ones on
/// other monitors.
const CLASSES: [PCWSTR; 2] = [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")];

/// How often the windows are looked through. One look can miss a window
/// while another one moves in front of it, as Islet's tray window does.
const LOOKS: usize = 3;

/// Posted to the worker thread when Explorer may have restarted.
const WM_FOLLOW: u32 = WM_APP + 1;

/// How long dropping the hider waits for its thread.
const STOP_TIMEOUT: Duration = Duration::from_secs(1);

/// Errors from hiding the taskbar.
#[derive(Debug, thiserror::Error)]
pub enum HideError {
    #[error("failed to start the taskbar hider thread")]
    Thread(#[source] std::io::Error),
    #[error("the taskbar hider thread stopped")]
    Stopped,
}

/// Keeps the taskbar hidden on every monitor. Dropping it shows the
/// taskbar again before it returns.
#[derive(Debug)]
pub struct TaskbarHider {
    thread: u32,
    /// Disconnects once the thread no longer hides anything.
    stopped: Receiver<()>,
}

impl TaskbarHider {
    /// Hides the taskbar, and keeps hiding it when Explorer shows it.
    ///
    /// # Errors
    ///
    /// Returns an error if the thread cannot be started.
    pub fn start() -> Result<Self, HideError> {
        let (ready_tx, ready_rx) = mpsc::channel();
        let (stopped_tx, stopped) = mpsc::channel();
        thread::Builder::new()
            .name("islet-taskbar-hide".to_owned())
            .spawn(move || {
                run(&ready_tx);
                drop(stopped_tx);
            })
            .map_err(HideError::Thread)?;
        let thread = ready_rx.recv().map_err(|_| HideError::Stopped)?;
        Ok(Self { thread, stopped })
    }

    /// Follows the Explorer that runs now and hides its taskbar, after it
    /// restarted.
    pub fn refresh(&self) {
        self.post(WM_FOLLOW);
    }

    fn post(&self, message: u32) {
        // SAFETY: posting a plain message to the worker thread, which has
        // a message queue. If it has stopped, the post fails harmlessly.
        unsafe {
            let _ = PostThreadMessageW(self.thread, message, WPARAM(0), LPARAM(0));
        }
    }
}

impl Drop for TaskbarHider {
    fn drop(&mut self) {
        self.post(WM_QUIT);
        // Nothing is ever sent: this ends when the thread does, after
        // which nothing hides what is shown here.
        let _ = self.stopped.recv_timeout(STOP_TIMEOUT);
        show_taskbars();
    }
}

/// Shows the taskbar's windows on every monitor, hidden by this Islet or
/// by one that crashed. An auto-hidden taskbar then slides in from its
/// edge again. Returns once Explorer has shown them.
pub fn show_taskbars() {
    taskbars().into_iter().for_each(show);
}

fn show(window: HWND) {
    // SAFETY: showing a window without activating it. A stale handle
    // fails harmlessly.
    unsafe {
        // One that Explorer has yet to hide still counts as visible. This
        // waits in the same queue, behind the hide, and so has the last
        // word.
        let _ = ShowWindowAsync(window, SW_SHOWNA);
        if !IsWindowVisible(window).as_bool() {
            let _ = ShowWindow(window, SW_SHOWNA);
        }
    }
}

/// Explorer's taskbar windows on every monitor, hidden or not.
fn taskbars() -> Vec<HWND> {
    let Some(explorer) = explorer() else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for _ in 0..LOOKS {
        for class in CLASSES {
            let mut last = None;
            // SAFETY: enumerating top-level windows with a static class
            // name.
            while let Ok(window) = unsafe { FindWindowExW(None, last, class, None) } {
                // Islet's tray window has the main taskbar's class too.
                if process_of(window) == explorer && !found.contains(&window) {
                    found.push(window);
                }
                last = Some(window);
            }
        }
    }
    found
}

/// The process of the taskbar.
fn explorer() -> Option<u32> {
    taskbar().map(process_of).filter(|&process| process != 0)
}

fn hide(window: HWND) {
    // SAFETY: hiding a window, without waiting for Explorer to do it. A
    // stale handle fails harmlessly.
    unsafe {
        let _ = ShowWindowAsync(window, SW_HIDE);
    }
}

thread_local! {
    /// The Explorer that is followed, and the subscription to it.
    static FOLLOWED: RefCell<Option<(u32, HWINEVENTHOOK)>> = const { RefCell::new(None) };
}

fn run(ready: &Sender<u32>) {
    let mut msg = MSG::default();
    // SAFETY: creates this thread's message queue, so posts to it work
    // from now on; `msg` outlives the call.
    unsafe {
        let _ = PeekMessageW(&raw mut msg, None, 0, 0, PM_NOREMOVE);
    }
    follow();
    // SAFETY: plain query without arguments.
    let _ = ready.send(unsafe { GetCurrentThreadId() });

    loop {
        // SAFETY: a standard message loop for this thread's hook and
        // posted messages; `msg` outlives each call.
        let result = unsafe { GetMessageW(&raw mut msg, None, 0, 0) };
        if result.0 <= 0 {
            // `WM_QUIT` from the hider being dropped, or an error.
            break;
        }
        if msg.hwnd.is_invalid() && msg.message == WM_FOLLOW {
            follow();
        } else {
            // SAFETY: dispatching the message just retrieved.
            unsafe { DispatchMessageW(&raw const msg) };
        }
    }
    if let Some((_, hook)) = FOLLOWED.take() {
        unhook(hook);
    }
}

/// Subscribes to the windows Explorer shows, unless it is followed
/// already, and hides the taskbars there are.
fn follow() {
    let Some(explorer) = explorer() else {
        // It announces its taskbar when it is back.
        return;
    };
    if FOLLOWED.with_borrow(|followed| followed.is_none_or(|(process, _)| process != explorer)) {
        if let Some((_, hook)) = FOLLOWED.take() {
            unhook(hook);
        }
        // SAFETY: an out-of-context hook only queues calls to
        // `on_win_event` on this thread, which runs a message loop until
        // the hook is removed.
        let hook = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_SHOW,
                EVENT_OBJECT_SHOW,
                None,
                Some(on_win_event),
                explorer,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        if hook.is_invalid() {
            tracing::warn!("windows may show the taskbar again");
        } else {
            FOLLOWED.set(Some((explorer, hook)));
        }
    }
    // After subscribing, so one that shows up meanwhile is not missed.
    taskbars().into_iter().for_each(hide);
}

fn unhook(hook: HWINEVENTHOOK) {
    // SAFETY: removing a hook this thread installed.
    unsafe {
        let _ = UnhookWinEvent(hook);
    }
}

/// Whether windows of this class are taskbars.
fn is_taskbar_class(class: &[u16]) -> bool {
    // SAFETY: the classes are static, null-terminated strings.
    CLASSES
        .iter()
        .any(|known| unsafe { known.as_wide() } == class)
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
    if event != EVENT_OBJECT_SHOW || object != OBJID_WINDOW.0 || child != CHILDID_SELF.cast_signed()
    {
        return;
    }
    let mut class = [0_u16; 64];
    // SAFETY: the buffer outlives the call, which writes at most its length.
    let len = unsafe { GetClassNameW(window, &mut class) };
    if is_taskbar_class(&class[..usize::try_from(len).unwrap_or(0)]) {
        hide(window);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, PM_REMOVE, WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
    };

    /// Runs `act` on a window whose thread is too busy to handle messages,
    /// then returns whether the window is visible once it caught up.
    fn visible_after(act: impl FnOnce(HWND)) -> bool {
        let (window_tx, window_rx) = mpsc::channel();
        let (go_tx, go_rx) = mpsc::channel::<()>();
        let owner = thread::spawn(move || {
            // SAFETY: a plain window without a size, used and destroyed on
            // this thread; `msg` outlives the calls.
            unsafe {
                let window = CreateWindowExW(
                    WS_EX_TOOLWINDOW,
                    w!("Static"),
                    None,
                    WS_POPUP | WS_VISIBLE,
                    0,
                    0,
                    0,
                    0,
                    None,
                    None,
                    None,
                    None,
                )
                .expect("window");
                window_tx.send(window.0 as isize).expect("send");
                // Busy, like an Explorer that lags behind.
                go_rx.recv().expect("go");
                let mut msg = MSG::default();
                while PeekMessageW(&raw mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&raw const msg);
                }
                let visible = IsWindowVisible(window).as_bool();
                let _ = DestroyWindow(window);
                visible
            }
        });
        let window = window_rx.recv().expect("window");
        act(HWND(window as *mut _));
        go_tx.send(()).expect("go");
        owner.join().expect("window thread")
    }

    #[test]
    fn showing_wins_over_a_hide_that_is_still_queued() {
        assert!(!visible_after(hide), "hides a window that is busy");
        assert!(visible_after(|window| {
            hide(window);
            show(window);
        }));
    }

    #[test]
    fn knows_the_taskbars_on_every_monitor() {
        let is_taskbar = |class: &str| is_taskbar_class(&class.encode_utf16().collect::<Vec<_>>());
        assert!(is_taskbar("Shell_TrayWnd"));
        assert!(is_taskbar("Shell_SecondaryTrayWnd"));
        assert!(!is_taskbar("CabinetWClass"));
        assert!(!is_taskbar("Progman"));
        assert!(!is_taskbar(""));
    }
}
