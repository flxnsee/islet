//! Keeps Windows from painting a title bar into Islet's frameless windows.
//!
//! The windowing library keeps the caption style on a frameless window and
//! only makes its client area cover the whole window.
//! `DefWindowProc` still paints the caption when the window's active state
//! changes, straight into the window's own surface, so a light title bar
//! shows through wherever the transparent page draws nothing: around the
//! island's line, in its notches, and in the margin of the settings sheet.
//!
//! Remove the native frame styles as well as suppressing non-client paint.
//! Windows can also draw the caption when the title or icon changes.

use islet_core::layout::Rect;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GWL_STYLE, GetWindowLongW, STYLESTRUCT, SWP_FRAMECHANGED, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongW, SetWindowPos, WINDOW_LONG_PTR_INDEX,
    WM_NCACTIVATE, WM_NCDESTROY, WM_NCPAINT, WM_STYLECHANGING, WS_CAPTION, WS_EX_WINDOWEDGE,
    WS_POPUP, WS_THICKFRAME,
};

use crate::region::OwnWindow;

/// Errors from keeping the frame unpainted.
#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    #[error("failed to subclass the window")]
    Subclass,
    #[error("failed to remove the native frame")]
    Frame(#[from] windows::core::Error),
}

/// Identifies this subclass among any others on the same window.
const SUBCLASS_ID: usize = 0x4953_4C46;

impl OwnWindow {
    /// Move and resize together so an expanding bottom panel never pushes
    /// its window off screen, even for one intermediate resize message.
    ///
    /// # Errors
    ///
    /// Returns an error if Windows cannot change the frame.
    pub fn set_frame(self, frame: Rect) -> windows::core::Result<()> {
        // SAFETY: this is our live top-level window. Keep focus and z-order.
        unsafe {
            SetWindowPos(
                self.0,
                None,
                frame.origin.x,
                frame.origin.y,
                i32::try_from(frame.size.width).unwrap_or(i32::MAX),
                i32::try_from(frame.size.height).unwrap_or(i32::MAX),
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
        }
    }

    /// Stops Windows from painting a title bar or frame into the window,
    /// until it is destroyed. Calling it again changes nothing.
    ///
    /// Must be called on the thread that created the window. Only for
    /// windows without decorations, whose client area is the whole window.
    ///
    /// # Errors
    ///
    /// Returns an error if the window cannot be subclassed or reframed.
    pub fn keep_frame_unpainted(self) -> Result<(), FrameError> {
        // SAFETY: `self.0` is a valid window of this process (see
        // `OwnWindow::from_raw`). The subclass holds no data, and installing
        // it again with the same id only replaces it.
        let installed =
            unsafe { SetWindowSubclass(self.0, Some(subclass_proc), SUBCLASS_ID, 0) }.as_bool();
        if !installed {
            return Err(FrameError::Subclass);
        }
        // SAFETY: this is our own top-level window on its owning thread.
        // Recalculate the frame without moving, resizing or focusing it.
        unsafe {
            for index in [GWL_STYLE, GWL_EXSTYLE] {
                let old = GetWindowLongW(self.0, index) as u32;
                let new = frameless(index, old);
                if old != new && SetWindowLongW(self.0, index, new as i32) == 0 {
                    return Err(windows::core::Error::from_thread().into());
                }
            }
            SetWindowPos(
                self.0,
                None,
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
            )?;
        }
        Ok(())
    }
}

fn frameless(index: WINDOW_LONG_PTR_INDEX, style: u32) -> u32 {
    match index {
        GWL_STYLE => (style & !(WS_CAPTION | WS_THICKFRAME).0) | WS_POPUP.0,
        GWL_EXSTYLE => style & !WS_EX_WINDOWEDGE.0,
        _ => style,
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
        // Tao writes both styles again when showing a hidden window. Keep
        // the other flags it requests, including visibility and activation.
        WM_STYLECHANGING => unsafe {
            // SAFETY: Windows supplies a writable STYLESTRUCT for the
            // duration of WM_STYLECHANGING. Do not retain it across calls.
            let style = &mut *(lparam.0 as *mut STYLESTRUCT);
            style.styleNew = frameless(WINDOW_LONG_PTR_INDEX(wparam.0 as i32), style.styleNew);
            DefSubclassProc(hwnd, msg, wparam, lparam)
        },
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

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, WS_CLIPSIBLINGS, WS_EX_NOACTIVATE, WS_SYSMENU,
    };
    use windows::core::w;

    #[test]
    fn expanding_and_closing_a_panel_keeps_the_native_bottom_fixed() {
        use islet_core::layout::{Edge, Point, Size};
        use windows::Win32::Foundation::RECT;
        use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

        let compact = Rect {
            origin: Point { x: 40, y: 608 },
            size: Size {
                width: 400,
                height: 112,
            },
        };
        // SAFETY: this thread owns the hidden window throughout the test.
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_NOACTIVATE,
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
            .unwrap();
            let own = OwnWindow(hwnd);
            let mut bounds = RECT::default();
            for height in [112, 640, 112] {
                own.set_frame(Edge::Bottom.anchored(compact, height))
                    .unwrap();
                GetWindowRect(hwnd, &raw mut bounds).unwrap();
                assert_eq!((bounds.left, bounds.right, bounds.bottom), (40, 440, 720));
                assert_eq!(bounds.bottom - bounds.top, i32::try_from(height).unwrap());
            }
            DestroyWindow(hwnd).unwrap();
        }
    }

    #[test]
    fn hidden_window_stays_frameless_when_styles_are_reapplied() {
        // SAFETY: this thread creates, uses and destroys a private hidden
        // window with a system class. No other process is involved.
        unsafe {
            let style = WS_CAPTION | WS_SYSMENU | WS_CLIPSIBLINGS;
            let ex = WS_EX_WINDOWEDGE;
            let hwnd = CreateWindowExW(
                ex,
                w!("STATIC"),
                w!("Settings"),
                style,
                0,
                0,
                432,
                700,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            OwnWindow(hwnd).keep_frame_unpainted().unwrap();
            assert_eq!(GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_CAPTION.0, 0);
            SetWindowLongW(hwnd, GWL_STYLE, (style | WS_THICKFRAME).0 as i32);
            SetWindowLongW(hwnd, GWL_EXSTYLE, (ex | WS_EX_NOACTIVATE).0 as i32);
            let actual = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            let extended = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            DestroyWindow(hwnd).unwrap();
            assert_eq!(actual & (WS_CAPTION | WS_THICKFRAME).0, 0);
            assert_ne!(actual & WS_CLIPSIBLINGS.0, 0);
            assert_eq!(extended & WS_EX_WINDOWEDGE.0, 0);
            assert_ne!(extended & WS_EX_NOACTIVATE.0, 0);
        }
    }
}
