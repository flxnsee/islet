//! Reserving a strip of the screen for the island, the way the taskbar
//! reserves its own, so maximized windows stop at its edge.
//!
//! The island window is registered as an appbar with `ABM_NEW` for the
//! fullscreen notifications (see `fullscreen.rs`). Docking asks the shell
//! where the strip can go with `ABM_QUERYPOS`, which moves it inward past any
//! other appbar at that edge, then reserves it with `ABM_SETPOS`. The
//! shell takes the strip out of the monitor's work area and tells the
//! other windows. A strip with no height reserves nothing, which is how
//! it is given back while the window stays registered.

use islet_core::layout::{Edge, Rect};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::{ABE_BOTTOM, ABE_TOP, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS};
use windows::Win32::UI::WindowsAndMessaging::IsWindow;

use crate::fullscreen::{appbar_data, to_rect};
use crate::region::OwnWindow;
use crate::tray_host::appbar_message;

impl OwnWindow {
    /// Ask the shell for the outer boundary, then restore the requested
    /// thickness inward from that boundary, past any other appbars.
    #[must_use]
    pub fn dock_place(self, strip: Rect, edge: Edge) -> Rect {
        let mut data = appbar_data(self.0);
        data.uEdge = match edge {
            Edge::Top => ABE_TOP,
            Edge::Bottom => ABE_BOTTOM,
        };
        data.rc = to_win_rect(strip);
        appbar_message(ABM_QUERYPOS, &mut data);
        // A taller existing taskbar can make the queried rectangle empty.
        // In that case to_rect would lose the shell's bottom coordinate.
        let mut place = to_rect(data.rc);
        if edge == Edge::Bottom {
            place.origin.y = data.rc.bottom;
            place.size.height = 0;
        }
        edge.anchored(place, strip.size.height)
    }

    /// Reserves `strip`, from [`Self::dock_place`], for the island. A
    /// strip with no height gives back whatever was reserved.
    ///
    /// Does nothing if the window is not a registered appbar, as when
    /// fullscreen apps are not followed.
    #[must_use]
    pub fn reserve(self, strip: Rect, edge: Edge) -> bool {
        set_place(self.0, strip, edge)
    }

    /// The window's handle as a number, to record which window holds the
    /// strip.
    #[must_use]
    pub fn id(self) -> i64 {
        self.0.0 as i64
    }
}

/// Gives back the strip `window`, the [`OwnWindow::id`] of the island,
/// holds, by reserving a strip with no height on its monitor.
///
/// Unlike [`OwnWindow::reserve`] this needs no live window, so it can run
/// from any thread, also while Islet exits or panics. The shell ignores a
/// window it no longer knows.
pub fn give_back(window: i64, strip: Rect, edge: Edge) {
    if let Ok(raw) = isize::try_from(window) {
        set_place(HWND(raw as *mut _), edge.anchored(strip, 0), edge);
    }
}

fn set_place(hwnd: HWND, strip: Rect, edge: Edge) -> bool {
    let mut data = appbar_data(hwnd);
    data.uEdge = match edge {
        Edge::Top => ABE_TOP,
        Edge::Bottom => ABE_BOTTOM,
    };
    data.rc = to_win_rect(strip);
    appbar_message(ABM_SETPOS, &mut data) != 0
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
    appbar_message(ABM_REMOVE, &mut data);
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
