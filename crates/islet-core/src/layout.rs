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

/// A size in logical (DPI-independent) pixels, as used by CSS.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalSize {
    pub width: f64,
    pub height: f64,
}

/// Returns the physical-pixel frame for a window of `logical` size at the
/// top center of `monitor`, `top_margin` logical pixels below its top edge,
/// for the monitor's `scale_factor`.
///
/// The logical size is the same on every monitor, so the island looks the
/// same at 100%, 150% and 200% scaling and only its pixel count changes.
#[must_use]
pub fn island_frame(
    monitor: Rect,
    scale_factor: f64,
    logical: LogicalSize,
    top_margin: f64,
) -> Rect {
    let size = Size {
        width: to_physical(logical.width, scale_factor),
        height: to_physical(logical.height, scale_factor),
    };
    let origin = top_center(monitor, size, to_physical(top_margin, scale_factor));
    Rect { origin, size }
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

    const ISLAND: LogicalSize = LogicalSize {
        width: 400.0,
        height: 160.0,
    };

    #[test]
    fn frame_at_100_percent() {
        let frame = island_frame(rect(0, 0, 1920, 1080), 1.0, ISLAND, 8.0);
        assert_eq!(frame, rect(760, 8, 400, 160));
    }

    #[test]
    fn frame_at_125_percent() {
        let frame = island_frame(rect(0, 0, 1920, 1080), 1.25, ISLAND, 8.0);
        assert_eq!(frame, rect(710, 10, 500, 200));
    }

    #[test]
    fn frame_at_150_percent_on_secondary_monitor() {
        let frame = island_frame(rect(1920, 0, 2560, 1440), 1.5, ISLAND, 8.0);
        assert_eq!(frame, rect(1920 + 980, 12, 600, 240));
    }

    #[test]
    fn frame_at_200_percent_with_negative_origin() {
        let frame = island_frame(rect(-3840, -400, 3840, 2160), 2.0, ISLAND, 8.0);
        assert_eq!(frame, rect(-2320, -384, 800, 320));
    }

    #[test]
    fn frame_keeps_logical_size_on_every_scale() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0] {
            let frame = island_frame(rect(0, 0, 7680, 4320), scale, ISLAND, 8.0);
            assert_eq!(f64::from(frame.size.width), ISLAND.width * scale);
            assert_eq!(f64::from(frame.size.height), ISLAND.height * scale);
        }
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
