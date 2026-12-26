//! Fullscreen awareness: hide the island while a fullscreen app or game is
//! in front.
//!
//! The Windows shell tells Islet when a fullscreen app opens or closes on
//! the island's monitor, the same signal the taskbar uses to get out of the
//! way. The Windows layer adds what it sees in front at that moment and
//! hands both to [`FullscreenTracker`], which decides whether the island
//! should be visible and reports only changes.

use crate::layout::Rect;

/// The window in front when the shell reports a fullscreen change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foreground {
    /// No window is in front.
    None,
    /// The desktop or the taskbar. The shell sometimes reports these as
    /// fullscreen because the desktop covers the whole monitor.
    Shell,
    /// An app window on a monitor other than the island's.
    OtherMonitor,
    /// An app window on the island's monitor.
    App,
}

impl Foreground {
    /// Classifies the foreground window from its window class name and
    /// whether it sits on the island's monitor.
    #[must_use]
    pub fn classify(class_name: &str, on_island_monitor: bool) -> Self {
        if is_shell_class(class_name) {
            Self::Shell
        } else if on_island_monitor {
            Self::App
        } else {
            Self::OtherMonitor
        }
    }
}

/// Whether `class_name` is a window class of the desktop or a taskbar.
#[must_use]
pub fn is_shell_class(class_name: &str) -> bool {
    matches!(
        class_name,
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    )
}

/// A window's place and state, to tell a fullscreen app from a maximized one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowShape {
    pub rect: Rect,
    /// Whether Windows has the window maximized. Browsers stay maximized
    /// after F11, and so do many borderless games.
    pub maximized: bool,
    /// Whether the window has a title bar or a resize border, even one the
    /// app draws over. Apps drop both to go fullscreen.
    pub framed: bool,
}

impl WindowShape {
    /// Whether this is an ordinary maximized window, whatever it covers.
    #[must_use]
    pub fn is_plainly_maximized(self) -> bool {
        self.maximized && self.framed
    }

    /// Whether the window fills `monitor` the way a fullscreen app does.
    ///
    /// While the taskbar hides itself, which Islet turns on, a maximized
    /// window covers the whole monitor too, so its size alone does not tell.
    #[must_use]
    pub fn is_fullscreen_on(self, monitor: Rect) -> bool {
        !self.is_plainly_maximized() && covers(self.rect, monitor)
    }
}

/// Whether `window` covers all of `monitor`.
fn covers(window: Rect, monitor: Rect) -> bool {
    let (left, top, right, bottom) = edges(window);
    let (m_left, m_top, m_right, m_bottom) = edges(monitor);
    monitor.size.width > 0
        && monitor.size.height > 0
        && left <= m_left
        && top <= m_top
        && right >= m_right
        && bottom >= m_bottom
}

fn edges(rect: Rect) -> (i64, i64, i64, i64) {
    let left = i64::from(rect.origin.x);
    let top = i64::from(rect.origin.y);
    (
        left,
        top,
        left + i64::from(rect.size.width),
        top + i64::from(rect.size.height),
    )
}

/// Whether the island is on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Shown,
    Hidden,
}

impl Visibility {
    /// What the island should do after the shell reports that a fullscreen
    /// app opened (`fullscreen` is `true`) or closed, with `foreground` in
    /// front.
    ///
    /// The island only hides for a real app on its own monitor, so a false
    /// report for the desktop or a fullscreen app elsewhere leaves it alone.
    #[must_use]
    pub fn for_report(fullscreen: bool, foreground: Foreground) -> Self {
        if fullscreen && foreground == Foreground::App {
            Self::Hidden
        } else {
            Self::Shown
        }
    }
}

/// Remembers whether the island is hidden and reports only changes, so a
/// repeated report does not show or hide the window again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FullscreenTracker {
    visibility: Visibility,
}

impl Default for FullscreenTracker {
    fn default() -> Self {
        Self {
            visibility: Visibility::Shown,
        }
    }
}

impl FullscreenTracker {
    /// The visibility the island should have now.
    #[must_use]
    pub fn visibility(&self) -> Visibility {
        self.visibility
    }

    /// Records a shell report and returns the new visibility if it changed.
    pub fn update(&mut self, fullscreen: bool, foreground: Foreground) -> Option<Visibility> {
        let next = Visibility::for_report(fullscreen, foreground);
        (next != self.visibility).then(|| {
            self.visibility = next;
            next
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Point, Size};

    fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
        Rect {
            origin: Point { x, y },
            size: Size { width, height },
        }
    }

    #[test]
    fn a_window_the_size_of_the_monitor_covers_it() {
        let monitor = rect(0, 0, 1920, 1080);
        assert!(covers(monitor, monitor));
        let right_monitor = rect(1920, 0, 2560, 1440);
        assert!(covers(right_monitor, right_monitor));
    }

    #[test]
    fn a_window_past_the_edges_covers_the_monitor() {
        assert!(covers(rect(-8, -8, 1936, 1096), rect(0, 0, 1920, 1080)));
    }

    #[test]
    fn a_maximized_window_above_the_taskbar_does_not_cover() {
        assert!(!covers(rect(-8, -8, 1936, 1040), rect(0, 0, 1920, 1080)));
    }

    /// What Windows reports for windows on a 1080p monitor while the
    /// taskbar hides itself.
    const MONITOR: Rect = Rect {
        origin: Point { x: 0, y: 0 },
        size: Size {
            width: 1920,
            height: 1080,
        },
    };

    #[test]
    fn a_maximized_window_is_not_fullscreen_while_the_taskbar_hides_itself() {
        let maximized = WindowShape {
            rect: rect(-8, -8, 1936, 1096),
            maximized: true,
            framed: true,
        };
        assert!(covers(maximized.rect, MONITOR));
        assert!(maximized.is_plainly_maximized());
        assert!(!maximized.is_fullscreen_on(MONITOR));
    }

    #[test]
    fn a_browser_after_f11_and_a_borderless_game_are_fullscreen() {
        for maximized in [true, false] {
            let window = WindowShape {
                rect: MONITOR,
                maximized,
                framed: false,
            };
            assert!(!window.is_plainly_maximized());
            assert!(window.is_fullscreen_on(MONITOR), "maximized: {maximized}");
        }
    }

    #[test]
    fn a_framed_window_that_was_stretched_over_the_monitor_is_fullscreen() {
        let window = WindowShape {
            rect: MONITOR,
            maximized: false,
            framed: true,
        };
        assert!(window.is_fullscreen_on(MONITOR));
    }

    #[test]
    fn a_borderless_window_smaller_than_the_monitor_is_not_fullscreen() {
        let window = WindowShape {
            rect: rect(0, 0, 1920, 1032),
            maximized: true,
            framed: false,
        };
        assert!(!window.is_fullscreen_on(MONITOR));
    }

    #[test]
    fn a_window_on_another_monitor_does_not_cover() {
        assert!(!covers(rect(1920, 0, 1920, 1080), rect(0, 0, 1920, 1080)));
    }

    #[test]
    fn nothing_covers_an_empty_monitor() {
        assert!(!covers(rect(0, 0, 100, 100), rect(0, 0, 0, 0)));
    }

    #[test]
    fn classifies_shell_windows_on_any_monitor() {
        for class in [
            "Progman",
            "WorkerW",
            "Shell_TrayWnd",
            "Shell_SecondaryTrayWnd",
        ] {
            assert_eq!(Foreground::classify(class, true), Foreground::Shell);
            assert_eq!(Foreground::classify(class, false), Foreground::Shell);
        }
    }

    #[test]
    fn classifies_app_windows_by_monitor() {
        assert_eq!(
            Foreground::classify("Chrome_WidgetWin_1", true),
            Foreground::App
        );
        assert_eq!(
            Foreground::classify("UnityWndClass", false),
            Foreground::OtherMonitor
        );
    }

    #[test]
    fn hides_only_for_a_fullscreen_app_on_the_island_monitor() {
        assert_eq!(
            Visibility::for_report(true, Foreground::App),
            Visibility::Hidden
        );
        for foreground in [
            Foreground::None,
            Foreground::Shell,
            Foreground::OtherMonitor,
        ] {
            assert_eq!(
                Visibility::for_report(true, foreground),
                Visibility::Shown,
                "{foreground:?}"
            );
        }
    }

    #[test]
    fn shows_when_the_fullscreen_app_closes() {
        for foreground in [
            Foreground::None,
            Foreground::Shell,
            Foreground::OtherMonitor,
            Foreground::App,
        ] {
            assert_eq!(
                Visibility::for_report(false, foreground),
                Visibility::Shown,
                "{foreground:?}"
            );
        }
    }

    #[test]
    fn starts_shown() {
        assert_eq!(FullscreenTracker::default().visibility(), Visibility::Shown);
    }

    #[test]
    fn reports_only_changes() {
        let mut tracker = FullscreenTracker::default();
        assert_eq!(tracker.update(false, Foreground::App), None);
        assert_eq!(
            tracker.update(true, Foreground::App),
            Some(Visibility::Hidden)
        );
        assert_eq!(tracker.update(true, Foreground::App), None);
        assert_eq!(tracker.visibility(), Visibility::Hidden);
        assert_eq!(
            tracker.update(false, Foreground::App),
            Some(Visibility::Shown)
        );
        assert_eq!(tracker.update(false, Foreground::None), None);
    }

    #[test]
    fn ignores_a_false_report_for_the_desktop() {
        let mut tracker = FullscreenTracker::default();
        assert_eq!(tracker.update(true, Foreground::Shell), None);
        assert_eq!(tracker.visibility(), Visibility::Shown);
    }

    #[test]
    fn shows_again_when_a_report_points_elsewhere() {
        let mut tracker = FullscreenTracker::default();
        let _ = tracker.update(true, Foreground::App);
        assert_eq!(
            tracker.update(true, Foreground::OtherMonitor),
            Some(Visibility::Shown)
        );
    }
}
