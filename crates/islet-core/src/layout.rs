//! Screen geometry for placing the island window.
//!
//! All values are physical pixels in virtual-screen coordinates, so the
//! origin of a secondary monitor can be negative.

/// A point in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// A size in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

/// A rectangle in physical pixels, given by its top-left corner and size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

/// Returns the top-left position that centers a window of `window` size
/// horizontally on `monitor`, `top_margin` pixels below its top edge.
///
/// If the window is wider than the monitor it is aligned to the monitor's
/// left edge instead of overflowing to the left.
#[must_use]
pub fn top_center(monitor: Rect, window: Size, top_margin: u32) -> Point {
    let free = i64::from(monitor.size.width).saturating_sub(i64::from(window.width));
    let offset_x = (free / 2).max(0);
    let x = i64::from(monitor.origin.x) + offset_x;
    let y = i64::from(monitor.origin.y) + i64::from(top_margin);
    Point {
        x: clamp_to_i32(x),
        y: clamp_to_i32(y),
    }
}

/// Converts a logical length to physical pixels for the given DPI scale.
#[must_use]
pub fn to_physical(logical: f64, scale_factor: f64) -> u32 {
    let physical = (logical * scale_factor).round();
    if physical.is_nan() || physical <= 0.0 {
        0
    } else if physical >= f64::from(u32::MAX) {
        u32::MAX
    } else {
        // In range and non-negative, checked above.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let value = physical as u32;
        value
    }
}

fn clamp_to_i32(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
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

    const WINDOW: Size = Size {
        width: 400,
        height: 160,
    };

    #[test]
    fn centers_on_primary_monitor() {
        let pos = top_center(rect(0, 0, 1920, 1080), WINDOW, 8);
        assert_eq!(pos, Point { x: 760, y: 8 });
    }

    #[test]
    fn respects_monitor_origin() {
        let pos = top_center(rect(1920, 0, 2560, 1440), WINDOW, 0);
        assert_eq!(
            pos,
            Point {
                x: 1920 + 1080,
                y: 0
            }
        );
    }

    #[test]
    fn handles_negative_origin() {
        let pos = top_center(rect(-1920, -200, 1920, 1080), WINDOW, 10);
        assert_eq!(pos, Point { x: -1160, y: -190 });
    }

    #[test]
    fn odd_free_space_rounds_down() {
        let pos = top_center(rect(0, 0, 1001, 800), WINDOW, 0);
        assert_eq!(pos.x, 300);
    }

    #[test]
    fn wider_window_aligns_left() {
        let pos = top_center(rect(100, 0, 300, 800), WINDOW, 0);
        assert_eq!(pos.x, 100);
    }

    #[test]
    fn scales_logical_lengths() {
        assert_eq!(to_physical(8.0, 1.0), 8);
        assert_eq!(to_physical(8.0, 1.5), 12);
        assert_eq!(to_physical(400.0, 1.25), 500);
        assert_eq!(to_physical(-4.0, 2.0), 0);
        assert_eq!(to_physical(f64::NAN, 1.0), 0);
    }
}
