//! Notifications when a fullscreen app opens or closes on the island's
//! monitor, and showing or hiding the island without taking focus.
//!
//! The shell sends `ABN_FULLSCREENAPP` to every registered appbar when a
//! fullscreen app (a game, a video, a browser after F11) comes to the front
//! or leaves it. This is the same signal the taskbar uses to get out of the
//! way. Islet registers its own window with `ABM_NEW` to receive it.
//! That reserves no screen space unless the island docks (see `dock.rs`).
//! The message arrives at the window procedure, so the window is
//! subclassed like in `display.rs`. There is no polling and no hook, so
//! this costs nothing while idle.
//!
//! The registration lives in Explorer and goes away with it. When Explorer
//! restarts it broadcasts `TaskbarCreated`, and the window registers again.

use islet_core::fullscreen::{Foreground, WindowShape};
use islet_core::layout::{Point, Rect, Size};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITORINFO,
    MonitorFromWindow,
};
use windows::Win32::UI::Shell::{
    ABM_NEW, ABM_REMOVE, ABN_FULLSCREENAPP, ABN_POSCHANGED, APPBARDATA, DefSubclassProc,
    GetWindowSubclass, QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN, RemoveWindowSubclass,
    SHQueryUserNotificationState, SetWindowSubclass,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowRect, IsZoomed,
    RegisterWindowMessageW, SW_HIDE, SW_SHOWNOACTIVATE, ShowWindow, WM_NCDESTROY, WS_CAPTION,
    WS_THICKFRAME,
};
use windows::core::w;

use crate::region::OwnWindow;
use crate::tray_host::appbar_message;

/// What the shell reported, and what was in front at that moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FullscreenReport {
    /// `true` when a fullscreen app came to the front, `false` when it left.
    pub fullscreen: bool,
    /// The window in front when the report arrived.
    pub foreground: Foreground,
}

/// What the fullscreen watcher tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FullscreenEvent {
    /// The shell reported a fullscreen app opening or closing.
    Reported {
        report: FullscreenReport,
        /// Whether the shell said that one opened. The report can still say
        /// otherwise, if another window was in front at that moment. The
        /// shell does not tell again once the fullscreen app is.
        opened: bool,
    },
    /// Explorer restarted and forgot the window, which has registered
    /// again. This is what is in front now. The shell only reports a
    /// fullscreen app closing to appbars that saw it open, so one that is
    /// open now closes without a report.
    Restarted(FullscreenReport),
    /// Another appbar, such as the taskbar, moved, changed size or
    /// started or stopped hiding itself. A docked island checks where its
    /// strip can go.
    AppBarsMoved,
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
    /// The broadcast that says Explorer restarted, or 0 if Windows did not
    /// name it. No message a window handles has that number.
    taskbar_created: u32,
    on_event: Box<dyn Fn(FullscreenEvent)>,
}

/// Identifies this subclass among any others on the same window.
const SUBCLASS_ID: usize = 0x4953_4C46;

impl OwnWindow {
    /// Calls `on_event` on the window's thread whenever a fullscreen app
    /// opens or closes on the window's monitor, and after Explorer
    /// restarted, until the window is destroyed. Can be called once per
    /// window.
    ///
    /// Must be called on the thread that created the window. `on_event`
    /// runs inside the window procedure, so it should only schedule work
    /// rather than show or hide the window itself.
    ///
    /// Returns false when Explorer is unavailable. Keep listening for
    /// TaskbarCreated so the next successful registration can recover.
    ///
    /// # Errors
    ///
    /// Returns an error if the window is already watched or cannot be subclassed.
    pub fn watch_fullscreen(
        self,
        on_event: impl Fn(FullscreenEvent) + 'static,
    ) -> Result<bool, FullscreenWatchError> {
        // SAFETY: `self.0` is a valid window of this process (see
        // `OwnWindow::from_raw`).
        let watched =
            unsafe { GetWindowSubclass(self.0, Some(subclass_proc), SUBCLASS_ID, None) }.as_bool();
        if watched {
            return Err(FullscreenWatchError::AlreadyWatching);
        }
        self.follow_fullscreen(on_event, register)
    }

    /// The part of [`Self::watch_fullscreen`] that the unit test can run:
    /// `GetWindowSubclass` needs version 6 of the common controls, which
    /// only an app with a manifest gets.
    fn follow_fullscreen(
        self,
        on_event: impl Fn(FullscreenEvent) + 'static,
        register_window: impl FnOnce(HWND, u32) -> bool,
    ) -> Result<bool, FullscreenWatchError> {
        // A registered message cannot collide with the messages Tauri and
        // the webview use for themselves.
        // SAFETY: the name is a valid, null-terminated wide string.
        let message = unsafe { RegisterWindowMessageW(w!("IsletAppBarNotify")) };
        if message == 0 {
            return Err(FullscreenWatchError::Message);
        }
        // SAFETY: as above.
        let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };

        let data = Box::into_raw(Box::new(Watch {
            message,
            taskbar_created,
            on_event: Box::new(on_event),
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

        let registered = register_window(self.0, message);
        if !registered && taskbar_created == 0 {
            // SAFETY: the subclass was installed above on this thread, and
            // nothing else holds `data` once it is removed.
            unsafe {
                let _ = RemoveWindowSubclass(self.0, Some(subclass_proc), SUBCLASS_ID);
                drop(Box::from_raw(data));
            }
            return Err(FullscreenWatchError::Register);
        }
        Ok(registered)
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
            fullscreen: busy && is_fullscreen(front),
            foreground: foreground(self.0, front),
        }
    }

    /// Whether an ordinary maximized window on the island's monitor is in
    /// front right now, so no fullscreen app is.
    #[must_use]
    pub fn maximized_in_front(self) -> bool {
        // SAFETY: plain query without arguments.
        let front = unsafe { GetForegroundWindow() };
        foreground(self.0, front) == Foreground::App && is_plainly_maximized(front)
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

/// Registers `hwnd` as an appbar that gets its notifications as `message`.
/// Returns `false` if the shell refuses, which it also does for a window it
/// already knows.
fn register(hwnd: HWND, message: u32) -> bool {
    let mut appbar = appbar_data(hwnd);
    appbar.uCallbackMessage = message;
    appbar_message(ABM_NEW, &mut appbar) != 0
}

pub(crate) fn appbar_data(hwnd: HWND) -> APPBARDATA {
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

/// Whether `front` fills its monitor as a fullscreen app does.
fn is_fullscreen(front: HWND) -> bool {
    let Some(shape) = window_shape(front) else {
        return false;
    };
    // SAFETY: as in `foreground`.
    let monitor = unsafe { MonitorFromWindow(front, MONITOR_DEFAULTTONULL) };
    monitor_rect(monitor).is_some_and(|monitor| shape.is_fullscreen_on(monitor))
}

/// Whether `window` is an ordinary maximized window.
pub(crate) fn is_plainly_maximized(window: HWND) -> bool {
    window_shape(window).is_some_and(WindowShape::is_plainly_maximized)
}

/// The place and state of `window`, or `None` if it is gone.
fn window_shape(window: HWND) -> Option<WindowShape> {
    if window.is_invalid() {
        return None;
    }
    let mut rect = RECT::default();
    // SAFETY: `rect` outlives the call; a stale handle makes it fail.
    unsafe { GetWindowRect(window, &raw mut rect) }.ok()?;
    // SAFETY: plain queries; a stale handle makes them return 0.
    let (maximized, style) = unsafe {
        (
            IsZoomed(window).as_bool(),
            GetWindowLongW(window, GWL_STYLE).cast_unsigned(),
        )
    };
    let has = |flags: u32| style & flags == flags;
    Some(WindowShape {
        rect: to_rect(rect),
        maximized,
        framed: has(WS_CAPTION.0) || has(WS_THICKFRAME.0),
    })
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
            appbar_message(ABM_REMOVE, &mut appbar);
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
        let code = u32::try_from(wparam.0).ok();
        if code == Some(ABN_POSCHANGED) {
            (watch.on_event)(FullscreenEvent::AppBarsMoved);
        } else if code == Some(ABN_FULLSCREENAPP) {
            // SAFETY: plain query without arguments.
            let front = unsafe { GetForegroundWindow() };
            // The report can come while another window is briefly in
            // front, such as the island giving the keyboard back to the
            // desktop, and the shell can take a maximized window for a
            // fullscreen one. Only a window that is fullscreen counts.
            let opened = lparam.0 != 0;
            (watch.on_event)(FullscreenEvent::Reported {
                report: FullscreenReport {
                    fullscreen: opened && is_fullscreen(front),
                    foreground: foreground(hwnd, front),
                },
                opened,
            });
        }
        return LRESULT(0);
    }
    // Other programs send this broadcast too, Islet's own tray window among
    // them. The shell still knows the window then and refuses it.
    if msg != 0 && msg == watch.taskbar_created && register(hwnd, watch.message) {
        (watch.on_event)(FullscreenEvent::Restarted(OwnWindow(hwnd).fullscreen_now()));
    }
    // Others watch for the broadcast on this window as well.
    // SAFETY: forwarding the message the system just gave us.
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, SendMessageW, WS_POPUP,
    };

    use super::*;

    /// The shell holds the registration, so this needs one to be running.
    /// Without it the test has nothing to check.
    #[test]
    fn registers_again_after_explorer_restarts() {
        // SAFETY: this thread creates, uses and destroys a private hidden
        // window with a system class.
        unsafe {
            let hwnd = CreateWindowExW(
                Default::default(),
                w!("STATIC"),
                None,
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                None,
                None,
            )
            .expect("window");
            let events = Rc::new(RefCell::new(Vec::new()));
            let seen = Rc::clone(&events);
            let watched = OwnWindow(hwnd)
                .follow_fullscreen(move |event| seen.borrow_mut().push(event), register);
            if matches!(watched, Ok(false) | Err(FullscreenWatchError::Register)) {
                let _ = DestroyWindow(hwnd);
                return;
            }
            watched.expect("watch");
            let created = RegisterWindowMessageW(w!("TaskbarCreated"));

            // Another program's broadcast: the shell still knows the window.
            SendMessageW(hwnd, created, None, None);
            assert!(events.borrow().is_empty());

            // A new Explorer has never heard of the window.
            let mut appbar = appbar_data(hwnd);
            appbar_message(ABM_REMOVE, &mut appbar);
            SendMessageW(hwnd, created, None, None);
            assert!(matches!(
                events.borrow().as_slice(),
                [FullscreenEvent::Restarted(_)]
            ));

            // Registered again, so the next broadcast changes nothing.
            SendMessageW(hwnd, created, None, None);
            assert_eq!(events.borrow().len(), 1);

            // What the shell sends is passed on, whatever is in front.
            let message = RegisterWindowMessageW(w!("IsletAppBarNotify"));
            for opens in [true, false] {
                events.borrow_mut().clear();
                let code = WPARAM(ABN_FULLSCREENAPP as usize);
                SendMessageW(hwnd, message, Some(code), Some(LPARAM(opens.into())));
                assert!(matches!(
                    events.borrow().as_slice(),
                    [FullscreenEvent::Reported { opened, .. }] if *opened == opens
                ));
            }
            DestroyWindow(hwnd).expect("destroy");
        }
    }

    #[test]
    fn delayed_explorer_can_register_after_an_initial_refusal() {
        // SAFETY: only this thread uses this private hidden test window.
        unsafe {
            let hwnd = CreateWindowExW(
                Default::default(),
                w!("STATIC"),
                None,
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                None,
                None,
            )
            .expect("window");
            let events = Rc::new(RefCell::new(Vec::new()));
            let seen = Rc::clone(&events);
            let registered = OwnWindow(hwnd)
                .follow_fullscreen(move |event| seen.borrow_mut().push(event), |_, _| false)
                .expect("keep the restart listener");
            assert!(!registered);
            assert!(events.borrow().is_empty());
            if crate::tray_host::taskbar().is_some() {
                SendMessageW(
                    hwnd,
                    RegisterWindowMessageW(w!("TaskbarCreated")),
                    None,
                    None,
                );
                assert!(matches!(
                    events.borrow().as_slice(),
                    [FullscreenEvent::Restarted(_)]
                ));
            }
            DestroyWindow(hwnd).expect("destroy");
        }
    }
}
