//! Reserving a strip of the screen for the island, the way the taskbar
//! reserves its own, so maximized windows stop at its edge.
//!
//! The island window is registered as an appbar with `ABM_NEW` for the
//! fullscreen notifications (see `fullscreen.rs`). Docking asks the shell
//! where the strip can go with `ABM_QUERYPOS`, which moves it below any
//! other appbar at that edge, then reserves it with `ABM_SETPOS`. The
//! shell takes the strip out of the monitor's work area and tells the
//! other windows. A strip with no height reserves nothing, which is how
//! it is given back while the window stays registered.

use islet_core::layout::Rect;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::{ABE_TOP, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, SHAppBarMessage};
use windows::Win32::UI::WindowsAndMessaging::IsWindow;

use crate::fullscreen::{appbar_data, to_rect};
use crate::region::OwnWindow;

impl OwnWindow {
    /// Where the shell would put `strip` along the top of its monitor: in
    /// the same place, or lower if another appbar is docked at the top.
    /// The strip keeps its height. Only other appbars count, so a strip
    /// this window already holds does not push it down.
    #[must_use]
    pub fn dock_place(self, strip: Rect) -> Rect {
        let mut data = appbar_data(self.0);
        data.uEdge = ABE_TOP;
        data.rc = to_win_rect(strip);
        // SAFETY: `data` is a fully initialized `APPBARDATA` for a window
        // of this process that outlives the call. The shell writes the
        // place it allows back into `data.rc`.
        let _ = unsafe { SHAppBarMessage(ABM_QUERYPOS, &raw mut data) };
        let mut place = to_rect(data.rc);
        place.size.height = strip.size.height;
        place
    }

    /// Reserves `strip`, from [`Self::dock_place`], for the island. A
    /// strip with no height gives back whatever was reserved.
    ///
    /// Does nothing if the window is not a registered appbar, as when
    /// fullscreen apps are not followed.
    pub fn reserve(self, strip: Rect) {
        set_place(self.0, strip);
    }

    /// The window's handle as a number, to record which window holds the
    /// strip.
    #[must_use]
    pub fn id(self) -> i64 {
        self.0.0 as i64
    }
}

/// Gives back the strip `window`, the [`OwnWindow::id`] of the island,
/// holds, by reserving `none`, a strip with no height on its monitor.
///
/// Unlike [`OwnWindow::reserve`] this needs no live window, so it can run
/// from any thread, also while Islet exits or panics. The shell ignores a
/// window it no longer knows.
pub fn give_back(window: i64, none: Rect) {
    if let Ok(raw) = isize::try_from(window) {
        set_place(HWND(raw as *mut _), none);
    }
}

fn set_place(hwnd: HWND, strip: Rect) {
    let mut data = appbar_data(hwnd);
    data.uEdge = ABE_TOP;
    data.rc = to_win_rect(strip);
    // SAFETY: `data` is a fully initialized `APPBARDATA` that outlives the
    // call. The shell only looks the handle up in its list of appbars.
    // `ABM_SETPOS` always returns `TRUE`.
    let _ = unsafe { SHAppBarMessage(ABM_SETPOS, &raw mut data) };
}

/// Gives back the strip of `window`, a handle an earlier run recorded,
/// if that window is gone. Returns whether it was gone. A window that is
/// still there may belong to someone else by now, and is left alone.
#[must_use]
pub fn release_left_behind(window: i64) -> bool {
    let Ok(raw) = isize::try_from(window) else {
        return true;
    };
    let hwnd = HWND(raw as *mut _);
    // SAFETY: `IsWindow` takes any value and only checks it.
    if unsafe { IsWindow(Some(hwnd)) }.as_bool() {
        return false;
    }
    let mut data = appbar_data(hwnd);
    // SAFETY: as in `OwnWindow::dock_place`. The shell only looks the
    // handle up in its list of appbars, and ignores one it does not know.
    let _ = unsafe { SHAppBarMessage(ABM_REMOVE, &raw mut data) };
    true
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

#[cfg(test)]
mod tests {
    use islet_core::layout::{Point, Size};

    use super::*;

    #[test]
    fn converts_rects_both_ways() {
        let rect = Rect {
            origin: Point { x: -1920, y: -200 },
            size: Size {
                width: 1920,
                height: 64,
            },
        };
        let win = to_win_rect(rect);
        assert_eq!(
            (win.left, win.top, win.right, win.bottom),
            (-1920, -200, 0, -136)
        );
        assert_eq!(to_rect(win), rect);
    }

    #[test]
    fn leaves_a_live_window_alone() {
        // SAFETY: plain query without arguments.
        let desktop = unsafe { windows::Win32::UI::WindowsAndMessaging::GetDesktopWindow() };
        assert!(!release_left_behind(desktop.0 as i64));
        assert!(release_left_behind(0x7FFF_FFF0));
    }
}
