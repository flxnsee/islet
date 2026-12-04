//! Notifications when monitors or their DPI scale change.
//!
//! Windows sends `WM_DISPLAYCHANGE` to every top-level window when a monitor
//! is added or removed, the primary monitor or a resolution changes, and
//! `WM_DPICHANGED` when the window's monitor changes scale or the window
//! moves to a monitor with another scale. Both arrive at the window
//! procedure, so the window is subclassed with `SetWindowSubclass`. This
//! only touches Islet's own window, adds no polling, and costs nothing while
//! idle.

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{
    DefSubclassProc, GetWindowSubclass, RemoveWindowSubclass, SetWindowSubclass,
};
use windows::Win32::UI::WindowsAndMessaging::{WM_DISPLAYCHANGE, WM_DPICHANGED, WM_NCDESTROY};

use crate::region::OwnWindow;

/// What changed about the displays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayChange {
    /// Monitors were added, removed or rearranged, the primary monitor
    /// changed, or a resolution changed.
    Layout,
    /// The DPI scale of the window's monitor changed. The window has
    /// already been resized for the new scale when this is reported.
    Scale,
}

/// Errors from watching display changes.
#[derive(Debug, thiserror::Error)]
pub enum DisplayWatchError {
    #[error("failed to subclass the window")]
    Subclass,
}

type Callback = Box<dyn Fn(DisplayChange)>;

/// Identifies Islet's subclass among any others on the same window.
const SUBCLASS_ID: usize = 0x4953_4C54;

impl OwnWindow {
    /// Calls `on_change` on the window's thread whenever the displays
    /// change, until the window is destroyed. Calling it again replaces the
    /// previous callback.
    ///
    /// Must be called on the thread that created the window. `on_change`
    /// runs inside the window procedure, so it should only schedule work
    /// rather than move or resize the window itself.
    ///
    /// # Errors
    ///
    /// Returns an error if the window cannot be subclassed.
    pub fn watch_display_changes(
        self,
        on_change: impl Fn(DisplayChange) + 'static,
    ) -> Result<(), DisplayWatchError> {
        let callback: Box<Callback> = Box::new(Box::new(on_change));
        let data = Box::into_raw(callback);

        let mut previous = 0usize;
        // SAFETY: `self.0` is a valid window of this process (see
        // `OwnWindow::from_raw`) and `previous` outlives the call.
        let had_previous = unsafe {
            GetWindowSubclass(
                self.0,
                Some(subclass_proc),
                SUBCLASS_ID,
                Some(&raw mut previous),
            )
        }
        .as_bool();

        // SAFETY: as above. `data` stays valid until the subclass is removed
        // in `WM_NCDESTROY` or replaced by a later call, which frees it.
        let installed =
            unsafe { SetWindowSubclass(self.0, Some(subclass_proc), SUBCLASS_ID, data as usize) }
                .as_bool();
        if !installed {
            // SAFETY: the subclass was not installed, so nothing else holds
            // `data`.
            drop(unsafe { Box::from_raw(data) });
            return Err(DisplayWatchError::Subclass);
        }
        if had_previous && previous != 0 {
            // SAFETY: `previous` was created by an earlier call to this
            // function and is no longer referenced by the subclass.
            drop(unsafe { Box::from_raw(previous as *mut Callback) });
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
        // `data` was created by `watch_display_changes` and is not used
        // again once the subclass is removed.
        unsafe {
            let _ = RemoveWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID);
            drop(Box::from_raw(data as *mut Callback));
        }
        // SAFETY: forwarding the message the system just gave us.
        return unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    }

    // Let the window's own procedure run first, so its new size and scale
    // are already in place when the callback reads them.
    // SAFETY: forwarding the message the system just gave us.
    let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    let change = match msg {
        WM_DISPLAYCHANGE => Some(DisplayChange::Layout),
        WM_DPICHANGED => Some(DisplayChange::Scale),
        _ => None,
    };
    if let Some(change) = change {
        // SAFETY: `data` points to the callback installed with this
        // subclass, which lives until `WM_NCDESTROY`.
        let callback = unsafe { &*(data as *const Callback) };
        callback(change);
    }
    result
}
