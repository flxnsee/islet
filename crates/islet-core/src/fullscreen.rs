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

/// Whether `window` covers all of `monitor`, as a fullscreen app does.
///
/// The shell only reports fullscreen apps as they open or close, so this is
/// how Islet checks the window already in front when it starts.
#[must_use]
pub fn covers(window: Rect, monitor: Rect) -> bool {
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
