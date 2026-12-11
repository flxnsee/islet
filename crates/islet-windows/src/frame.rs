//! Keeps Windows from painting a title bar into Islet's frameless windows.
//!
//! The windowing library keeps the caption style on a frameless window and
//! only makes its client area cover the whole window.
//! `DefWindowProc` still paints the caption when the window's active state
//! changes, straight into the window's own surface, so a light title bar
//! shows through wherever the transparent page draws nothing: around the
//! island's line, in its notches, and in the margin of the settings sheet.
//!
//! The window is subclassed with `SetWindowSubclass`, and the non-client
//! messages are passed on in their documented no-paint form. Only Islet's own
//! windows are touched, and nothing runs while idle.

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{WM_NCACTIVATE, WM_NCDESTROY, WM_NCPAINT};

use crate::region::OwnWindow;

/// Errors from keeping the frame unpainted.
#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    #[error("failed to subclass the window")]
    Subclass,
}

/// Identifies this subclass among any others on the same window.
const SUBCLASS_ID: usize = 0x4953_4C46;

impl OwnWindow {
    /// Stops Windows from painting a title bar or frame into the window,
    /// until it is destroyed. Calling it again changes nothing.
    ///
    /// Must be called on the thread that created the window. Only for
    /// windows without decorations, whose client area is the whole window.
    ///
    /// # Errors
    ///
    /// Returns an error if the window cannot be subclassed.
    pub fn keep_frame_unpainted(self) -> Result<(), FrameError> {
        // SAFETY: `self.0` is a valid window of this process (see
        // `OwnWindow::from_raw`). The subclass holds no data, and installing
        // it again with the same id only replaces it.
        let installed =
            unsafe { SetWindowSubclass(self.0, Some(subclass_proc), SUBCLASS_ID, 0) }.as_bool();
        if installed {
            Ok(())
        } else {
            Err(FrameError::Subclass)
        }
    }
}

unsafe extern "system" fn subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    match msg {
        // The window procedure still learns the new active state; an lParam
        // of -1 tells `DefWindowProc` not to repaint the non-client area.
        // SAFETY: forwarding the message the system just gave us.
        WM_NCACTIVATE => unsafe { DefSubclassProc(hwnd, msg, wparam, LPARAM(-1)) },
        // There is no non-client area to paint: the client area is the
        // whole window.
        WM_NCPAINT => LRESULT(0),
        WM_NCDESTROY => {
            // SAFETY: the window is being destroyed on its own thread, and
            // the subclass holds no data to free.
            unsafe {
                let _ = RemoveWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID);
                DefSubclassProc(hwnd, msg, wparam, lparam)
            }
        }
        // SAFETY: forwarding the message the system just gave us.
        _ => unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) },
    }
}
