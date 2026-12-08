//! The native taskbar's auto-hide setting, and the moments Islet has to
//! act on it.
//!
//! The setting is read and changed with `ABM_GETSTATE` and `ABM_SETSTATE`,
//! the documented AppBar messages behind the "Automatically hide the
//! taskbar" switch in Settings. It applies to the taskbars on every
//! monitor, and Explorer keeps it across restarts. An auto-hidden taskbar
//! still slides in from its screen edge, so nothing on it is out of reach.
//!
//! Islet's own window is subclassed, like in `display.rs`, to hear when
//! Explorer recreates the taskbar (the `TaskbarCreated` broadcast) and when
//! Windows ends the session (`WM_ENDSESSION`), after which the process is
//! closed without any further notice.

use islet_core::taskbar::TaskbarState;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{
    ABM_GETSTATE, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA, DefSubclassProc, GetWindowSubclass,
    RemoveWindowSubclass, SHAppBarMessage, SetWindowSubclass,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, RegisterWindowMessageW, WM_ENDSESSION, WM_NCDESTROY,
};
use windows::core::w;

use crate::region::OwnWindow;

/// Errors from reading or changing the taskbar.
#[derive(Debug, thiserror::Error)]
pub enum TaskbarError {
    #[error("the taskbar is not running")]
    NotRunning,
    #[error("the taskbar did not take the new auto-hide setting")]
    NotApplied,
}

/// Something that happened to the taskbar or the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskbarEvent {
    /// Explorer created the taskbar again, after it restarted.
    Created,
    /// Windows is ending the session: signing out, restarting or shutting
    /// down. The process is closed soon after the callback returns.
    SessionEnding,
}

/// Errors from watching the taskbar.
#[derive(Debug, thiserror::Error)]
pub enum TaskbarWatchError {
    #[error("the taskbar is already being watched for this window")]
    AlreadyWatching,
    #[error("failed to register the taskbar created message")]
    Message,
    #[error("failed to subclass the window")]
    Subclass,
}

/// The taskbar's state now.
///
/// # Errors
///
/// Returns an error if the taskbar is not running, as when Explorer is
/// restarting.
pub fn state() -> Result<TaskbarState, TaskbarError> {
    let bits = raw_state()?;
    Ok(TaskbarState {
        auto_hide: bits & ABS_AUTOHIDE != 0,
    })
}

/// Changes the taskbar to `state`, keeping the rest of its settings.
///
/// # Errors
///
/// Returns an error if the taskbar is not running or did not take the
/// change.
pub fn set_state(state: TaskbarState) -> Result<(), TaskbarError> {
    let bits = raw_state()?;
    let wanted = if state.auto_hide {
        bits | ABS_AUTOHIDE
    } else {
        bits & !ABS_AUTOHIDE
    };
    if wanted != bits {
        let mut data = appbar_data(tray()?);
        data.lParam = LPARAM(isize::try_from(wanted).map_err(|_| TaskbarError::NotApplied)?);
        // SAFETY: `data` is a fully initialized `APPBARDATA` that outlives
        // the call. `ABM_SETSTATE` always returns `TRUE`, so the result is
        // checked by reading the state back.
        let _ = unsafe { SHAppBarMessage(ABM_SETSTATE, &raw mut data) };
    }
    if self::state()? == state {
        Ok(())
    } else {
        Err(TaskbarError::NotApplied)
    }
}

/// The taskbar's `ABS_*` state bits.
fn raw_state() -> Result<u32, TaskbarError> {
    let mut data = appbar_data(tray()?);
    // SAFETY: as in `set_state`.
    let bits = unsafe { SHAppBarMessage(ABM_GETSTATE, &raw mut data) };
    u32::try_from(bits).map_err(|_| TaskbarError::NotRunning)
}

/// The primary taskbar's window.
fn tray() -> Result<HWND, TaskbarError> {
    // SAFETY: the class name is a valid, null-terminated wide string.
    unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }
        .ok()
        .filter(|hwnd| !hwnd.is_invalid())
        .ok_or(TaskbarError::NotRunning)
}

fn appbar_data(hwnd: HWND) -> APPBARDATA {
    APPBARDATA {
        cbSize: u32::try_from(size_of::<APPBARDATA>()).unwrap_or(u32::MAX),
        hWnd: hwnd,
        ..APPBARDATA::default()
    }
}

struct Watch {
    taskbar_created: u32,
    on_event: Box<dyn Fn(TaskbarEvent)>,
}

/// Identifies this subclass among any others on the same window.
const SUBCLASS_ID: usize = 0x4953_4C42;

impl OwnWindow {
    /// Calls `on_event` on the window's thread when Explorer recreates the
    /// taskbar or Windows ends the session, until the window is destroyed.
    /// Can be called once per window.
    ///
    /// Must be called on the thread that created the window. For
    /// [`TaskbarEvent::SessionEnding`], whatever has to happen before the
    /// process closes must happen inside `on_event`.
    ///
    /// # Errors
    ///
    /// Returns an error if the window is already watched or cannot be
    /// subclassed.
    pub fn watch_taskbar(
        self,
        on_event: impl Fn(TaskbarEvent) + 'static,
    ) -> Result<(), TaskbarWatchError> {
        // SAFETY: `self.0` is a valid window of this process (see
        // `OwnWindow::from_raw`).
        let watched =
            unsafe { GetWindowSubclass(self.0, Some(subclass_proc), SUBCLASS_ID, None) }.as_bool();
        if watched {
            return Err(TaskbarWatchError::AlreadyWatching);
        }

        // SAFETY: the name is a valid, null-terminated wide string.
        let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        if taskbar_created == 0 {
            return Err(TaskbarWatchError::Message);
        }

        let data = Box::into_raw(Box::new(Watch {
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
            return Err(TaskbarWatchError::Subclass);
        }
        Ok(())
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
        // SAFETY: the window is being destroyed on its own thread, and
        // `data` was created by `watch_taskbar` and is not used again once
        // the subclass is removed.
        unsafe {
            let _ = RemoveWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID);
            drop(Box::from_raw(data as *mut Watch));
        }
        // SAFETY: forwarding the message the system just gave us.
        return unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    }

    // SAFETY: `data` points to the watch installed with this subclass,
    // which lives until `WM_NCDESTROY`.
    let watch = unsafe { &*(data as *const Watch) };
    if msg == watch.taskbar_created {
        (watch.on_event)(TaskbarEvent::Created);
    } else if msg == WM_ENDSESSION && wparam.0 != 0 {
        // A zero `wparam` means the session is not ending after all.
        (watch.on_event)(TaskbarEvent::SessionEnding);
    }
    // SAFETY: forwarding the message the system just gave us.
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}
