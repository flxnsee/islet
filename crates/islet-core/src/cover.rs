//! Whether the window in front reaches under the island, so the island
//! should tuck itself away and leave that window's tabs and title bar
//! buttons free.
//!
//! The island never moves other windows. It only gets out of their way,
//! the way an auto-hiding taskbar does, and comes back when the pointer
//! reaches the top edge or the window leaves.

use crate::fullscreen::Foreground;
use crate::layout::{Point, Rect, Size, to_physical};

/// Returns the zone the island's line can take up: the island window's
/// columns, from the top of `monitor` down to `line_bottom` logical
/// pixels, for the monitor's `scale_factor`.
#[must_use]
pub fn island_zone(window: Rect, monitor: Rect, scale_factor: f64, line_bottom: f64) -> Rect {
    Rect {
        origin: Point {
            x: window.origin.x,
            y: monitor.origin.y,
        },
        size: Size {
            width: window.size.width,
            height: to_physical(line_bottom, scale_factor),
        },
    }
}

/// Whether two rectangles share any area. Touching edges do not count.
#[must_use]
pub fn overlaps(a: Rect, b: Rect) -> bool {
    let (a_left, a_top, a_right, a_bottom) = edges(a);
    let (b_left, b_top, b_right, b_bottom) = edges(b);
    a_left < b_right && b_left < a_right && a_top < b_bottom && b_top < a_bottom
}

/// Whether the island should tuck away: an app on the island's monitor is
/// in front, and its visible `frame` reaches into `zone`. The desktop, the
/// taskbar and windows on other monitors never cover the island.
#[must_use]
pub fn is_covered(foreground: Foreground, frame: Option<Rect>, zone: Rect) -> bool {
    foreground == Foreground::App && frame.is_some_and(|frame| overlaps(frame, zone))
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

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
        Rect {
            origin: Point { x, y },
            size: Size { width, height },
        }
    }

    /// The island window and the line's zone on a 1080p monitor at 100%.
    const ZONE: Rect = Rect {
        origin: Point { x: 360, y: 0 },
        size: Size {
            width: 1200,
            height: 54,
        },
    };

    #[test]
    fn zone_spans_the_window_columns_from_the_monitor_top() {
        let zone = island_zone(rect(360, 0, 1200, 300), rect(0, 0, 1920, 1080), 1.0, 54.0);
        assert_eq!(zone, ZONE);
    }

    #[test]
    fn zone_scales_and_follows_the_monitor() {
        let zone = island_zone(
            rect(-1700, -400, 1800, 450),
            rect(-2560, -400, 2560, 1440),
            1.5,
            54.0,
        );
        assert_eq!(zone, rect(-1700, -400, 1800, 81));
    }

    #[test]
    fn overlap_needs_shared_area() {
        assert!(overlaps(rect(0, 0, 10, 10), rect(5, 5, 10, 10)));
        assert!(!overlaps(rect(0, 0, 10, 10), rect(10, 0, 10, 10)));
        assert!(!overlaps(rect(0, 0, 10, 10), rect(0, 10, 10, 10)));
        assert!(!overlaps(rect(0, 0, 0, 10), rect(0, 0, 10, 10)));
    }

    #[test]
    fn maximized_app_covers_the_island() {
        let maximized = Some(rect(0, 0, 1920, 1032));
        assert!(is_covered(Foreground::App, maximized, ZONE));
    }

    #[test]
    fn window_below_the_line_does_not() {
        let lower = Some(rect(200, 54, 1200, 700));
        assert!(!is_covered(Foreground::App, lower, ZONE));
    }

    #[test]
    fn window_beside_the_island_does_not() {
        let corner = Some(rect(0, 0, 360, 500));
        assert!(!is_covered(Foreground::App, corner, ZONE));
    }

    #[test]
    fn snapped_half_reaching_under_the_line_covers_it() {
        let left_half = Some(rect(0, 0, 960, 1032));
        assert!(is_covered(Foreground::App, left_half, ZONE));
    }

    #[test]
    fn shell_and_other_monitors_never_cover() {
        let everything = Some(rect(0, 0, 1920, 1080));
        assert!(!is_covered(Foreground::Shell, everything, ZONE));
        assert!(!is_covered(Foreground::OtherMonitor, everything, ZONE));
        assert!(!is_covered(Foreground::None, everything, ZONE));
        assert!(!is_covered(Foreground::App, None, ZONE));
    }
}
