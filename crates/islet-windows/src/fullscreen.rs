//! Notifications when a fullscreen app opens or closes on the island's
//! monitor, and showing or hiding the island without taking focus.
//!
//! The shell sends `ABN_FULLSCREENAPP` to every registered appbar when a
//! fullscreen app (a game, a video, a browser after F11) comes to the front
//! or leaves it. This is the same signal the taskbar uses to get out of the
//! way. Islet registers its own window with `ABM_NEW` to receive it, but
//! never calls `ABM_SETPOS`, so no screen space is reserved. The message
//! arrives at the window procedure, so the window is subclassed like in
//! `display.rs`. There is no polling and no hook, so this costs nothing
//! while idle.

use islet_core::fullscreen::{self, Foreground};
use islet_core::layout::{Point, Rect, Size};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITORINFO,
    MonitorFromWindow,
};
use windows::Win32::UI::Shell::{
    ABM_NEW, ABM_REMOVE, ABN_FULLSCREENAPP, APPBARDATA, DefSubclassProc, GetWindowSubclass,
    QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN, RemoveWindowSubclass, SHAppBarMessage,
    SHQueryUserNotificationState, SetWindowSubclass,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowRect, RegisterWindowMessageW, SW_HIDE,
    SW_SHOWNOACTIVATE, ShowWindow, WM_NCDESTROY,
};
use windows::core::w;

use crate::region::OwnWindow;

/// What the shell reported, and what was in front at that moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FullscreenReport {
    /// `true` when a fullscreen app came to the front, `false` when it left.
    pub fullscreen: bool,
    /// The window in front when the report arrived.
    pub foreground: Foreground,
}

/// Errors from watching fullscreen apps.
#[derive(Debug, thiserror::Error)]
pub enum FullscreenWatchError {
    #[error("fullscreen apps are already being watched for this window")]
    AlreadyWatching,
    #[error("failed to register a window message for appbar notifications")]
    Message,
    #[error("failed to subclass the window")]
    Subclass,
    #[error("failed to register the window as an appbar")]
    Register,
}

struct Watch {
    message: u32,
    on_report: Box<dyn Fn(FullscreenReport)>,
}

/// Identifies this subclass among any others on the same window.
const SUBCLASS_ID: usize = 0x4953_4C46;

impl OwnWindow {
    /// Calls `on_report` on the window's thread whenever a fullscreen app
    /// opens or closes on the window's monitor, until the window is
    /// destroyed. Can be called once per window.
    ///
    /// Must be called on the thread that created the window. `on_report`
    /// runs inside the window procedure, so it should only schedule work
    /// rather than show or hide the window itself.
    ///
    /// # Errors
    ///
    /// Returns an error if the window is already watched, or cannot be
    /// subclassed or registered with the shell.
    pub fn watch_fullscreen(
        self,
        on_report: impl Fn(FullscreenReport) + 'static,
    ) -> Result<(), FullscreenWatchError> {
        // SAFETY: `self.0` is a valid window of this process (see
        // `OwnWindow::from_raw`).
        let watched =
            unsafe { GetWindowSubclass(self.0, Some(subclass_proc), SUBCLASS_ID, None) }.as_bool();
        if watched {
            return Err(FullscreenWatchError::AlreadyWatching);
        }

        // A registered message cannot collide with the messages Tauri and
        // the webview use for themselves.
        // SAFETY: the name is a valid, null-terminated wide string.
        let message = unsafe { RegisterWindowMessageW(w!("IsletAppBarNotify")) };
        if message == 0 {
            return Err(FullscreenWatchError::Message);
        }

        let data = Box::into_raw(Box::new(Watch {
            message,
            on_report: Box::new(on_report),
        }));
        // SAFETY: as above. `data` stays valid until the subclass is removed
        // in `WM_NCDESTROY`, which frees it.
        let installed =
            unsafe { SetWindowSubclass(self.0, Some(subclass_proc), SUBCLASS_ID, data as usize) }
                .as_bool();
        if !installed {
            // SAFETY: the subclass was not installed, so nothing else holds
            // `data`.
            drop(unsafe { Box::from_raw(data) });
            return Err(FullscreenWatchError::Subclass);
        }

        let mut appbar = appbar_data(self.0);
        appbar.uCallbackMessage = message;
        // SAFETY: `appbar` is a fully initialized `APPBARDATA` for a window
        // of this process.
        if unsafe { SHAppBarMessage(ABM_NEW, &raw mut appbar) } == 0 {
            // SAFETY: the subclass was installed above on this thread, and
            // nothing else holds `data` once it is removed.
            unsafe {
                let _ = RemoveWindowSubclass(self.0, Some(subclass_proc), SUBCLASS_ID);
                drop(Box::from_raw(data));
            }
            return Err(FullscreenWatchError::Register);
        }
        Ok(())
    }

    /// Whether a fullscreen app is in front right now, for the state at
    /// startup before the shell has sent any report.
    #[must_use]
    pub fn fullscreen_now(self) -> FullscreenReport {
        // SAFETY: plain query without arguments.
        let busy = unsafe { SHQueryUserNotificationState() }
            .is_ok_and(|state| state == QUNS_BUSY || state == QUNS_RUNNING_D3D_FULL_SCREEN);
        // SAFETY: plain query without arguments.
        let front = unsafe { GetForegroundWindow() };
        FullscreenReport {
            fullscreen: busy && covers_its_monitor(front),
            foreground: foreground(self.0, front),
        }
    }

    /// Shows the window without activating it, so it never takes focus
    /// from the app the user is in.
    ///
    /// Tauri's own `show` activates the window once it has been shown
    /// before. Tauri does not hear about this call, though, and applies
    /// its own idea of visibility whenever its window flags change. The
    /// app tells it the window is shown before it changes any of them.
    pub fn show_without_focus(self) {
        // SAFETY: `self.0` is a valid window of this process. The return
        // value is the previous visibility, not an error.
        let _ = unsafe { ShowWindow(self.0, SW_SHOWNOACTIVATE) };
    }

    /// Hides the window.
    pub fn hide(self) {
        // SAFETY: as in `show_without_focus`.
        let _ = unsafe { ShowWindow(self.0, SW_HIDE) };
    }
}

fn appbar_data(hwnd: HWND) -> APPBARDATA {
    APPBARDATA {
        cbSize: u32::try_from(size_of::<APPBARDATA>()).unwrap_or(u32::MAX),
        hWnd: hwnd,
        ..APPBARDATA::default()
    }
}

/// Classifies the foreground window `front` relative to the island.
fn foreground(island: HWND, front: HWND) -> Foreground {
    if front.is_invalid() {
        return Foreground::None;
    }
    let mut buffer = [0u16; 64];
    // SAFETY: `front` is a window handle from the system; a stale handle
    // makes the call fail and return 0.
    let len = unsafe { GetClassNameW(front, &mut buffer) };
    let class = String::from_utf16_lossy(&buffer[..usize::try_from(len).unwrap_or(0)]);
    // SAFETY: monitor lookups only read the windows' positions.
    let (front_monitor, island_monitor) = unsafe {
        (
            MonitorFromWindow(front, MONITOR_DEFAULTTONULL),
            MonitorFromWindow(island, MONITOR_DEFAULTTONEAREST),
        )
    };
    let same_monitor = !front_monitor.is_invalid() && front_monitor == island_monitor;
    Foreground::classify(&class, same_monitor)
}

fn covers_its_monitor(front: HWND) -> bool {
    if front.is_invalid() {
        return false;
    }
    let mut window = RECT::default();
    // SAFETY: `window` outlives the call; a stale handle makes it fail.
    if unsafe { GetWindowRect(front, &raw mut window) }.is_err() {
        return false;
    }
    // SAFETY: as in `foreground`.
    let monitor = unsafe { MonitorFromWindow(front, MONITOR_DEFAULTTONULL) };
    monitor_rect(monitor).is_some_and(|monitor| fullscreen::covers(to_rect(window), monitor))
}

fn monitor_rect(monitor: HMONITOR) -> Option<Rect> {
    if monitor.is_invalid() {
        return None;
    }
    let mut info = MONITORINFO {
        cbSize: u32::try_from(size_of::<MONITORINFO>()).unwrap_or(u32::MAX),
        ..MONITORINFO::default()
    };
    // SAFETY: `monitor` came from the system and `info` has its size set.
    unsafe { GetMonitorInfoW(monitor, &raw mut info) }
        .as_bool()
        .then(|| to_rect(info.rcMonitor))
}

pub(crate) fn to_rect(rect: RECT) -> Rect {
    let width = rect.right.saturating_sub(rect.left);
    let height = rect.bottom.saturating_sub(rect.top);
    Rect {
        origin: Point {
            x: rect.left,
            y: rect.top,
        },
        size: Size {
            width: u32::try_from(width).unwrap_or(0),
            height: u32::try_from(height).unwrap_or(0),
        },
    }
}

unsafe extern "system" fn subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        let mut appbar = appbar_data(hwnd);
        // SAFETY: the window is being destroyed on its own thread, and
        // `data` was created by `watch_fullscreen` and is not used again
        // once the subclass is removed.
        unsafe {
            let _ = SHAppBarMessage(ABM_REMOVE, &raw mut appbar);
            let _ = RemoveWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID);
            drop(Box::from_raw(data as *mut Watch));
        }
        // SAFETY: forwarding the message the system just gave us.
        return unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    }

    // SAFETY: `data` points to the watch installed with this subclass,
    // which lives until `WM_NCDESTROY`.
    let watch = unsafe { &*(data as *const Watch) };
    if msg == watch.message {
        // The notification code is in `wparam`. For `ABN_FULLSCREENAPP`,
        // `lparam` is nonzero when a fullscreen app opens.
        if u32::try_from(wparam.0).ok() == Some(ABN_FULLSCREENAPP) {
            // SAFETY: plain query without arguments.
            let front = unsafe { GetForegroundWindow() };
            // The report can come while another window is briefly in
            // front, such as the island giving the keyboard back to the
            // desktop. Only a window that covers its monitor counts.
            (watch.on_report)(FullscreenReport {
                fullscreen: lparam.0 != 0 && covers_its_monitor(front),
                foreground: foreground(hwnd, front),
            });
        }
        return LRESULT(0);
    }
    // SAFETY: forwarding the message the system just gave us.
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}
