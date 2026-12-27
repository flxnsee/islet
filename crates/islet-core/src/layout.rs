//! Screen geometry for placing the island window.
//!
//! All values are physical pixels in virtual-screen coordinates, so the
//! origin of a secondary monitor can be negative.

use serde::{Deserialize, Serialize};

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

/// The monitor edge the island stays attached to as its height changes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Edge {
    #[default]
    Top,
    Bottom,
}

impl Edge {
    /// Resize a rectangle in physical pixels, keeping the chosen edge fixed.
    #[must_use]
    pub fn anchored(self, mut rect: Rect, height: u32) -> Rect {
        if self == Self::Bottom {
            rect.origin.y = clamp_to_i32(
                i64::from(rect.origin.y) + i64::from(rect.size.height) - i64::from(height),
            );
        }
        rect.size.height = height;
        rect
    }
}

/// Horizontal alignment along the chosen edge.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Place {
    Left,
    #[default]
    Center,
    Right,
}

/// How big the island and everything in it is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IslandSize {
    Small,
    #[default]
    Normal,
    Large,
}

impl IslandSize {
    /// How much the page is zoomed. `SIZE_ZOOM` in `hitArea.ts` has the
    /// same numbers.
    #[must_use]
    pub fn zoom(self) -> f64 {
        match self {
            Self::Small => 0.85,
            Self::Normal => 1.0,
            Self::Large => 1.2,
        }
    }
}

/// `width` in logical pixels, or as much of it as fits on `monitor`.
#[must_use]
pub fn fit_width(width: f64, monitor: Rect, scale_factor: f64) -> f64 {
    width.min(f64::from(monitor.size.width) / scale_factor)
}

/// Returns the physical-pixel frame for a window of `logical` size at
/// `place` along the selected edge, inset by `margin` logical pixels.
///
/// The logical size is the same on every monitor, so the island looks the
/// same at 100%, 150% and 200% scaling and only its pixel count changes.
#[must_use]
pub fn island_frame(
    monitor: Rect,
    scale_factor: f64,
    logical: LogicalSize,
    place: Place,
    edge: Edge,
    margin: f64,
) -> Rect {
    let size = Size {
        width: to_physical(logical.width, scale_factor),
        height: to_physical(logical.height, scale_factor),
    };
    let inset = to_physical(margin, scale_factor);
    let band = edge.anchored(monitor, size.height.saturating_add(inset));
    let origin = top_edge(band, size, place, if edge == Edge::Top { inset } else { 0 });
    Rect { origin, size }
}

/// Returns the top-left position that puts a window of `window` size at
/// `place` along the top of `monitor`, `top_margin` pixels below its edge.
///
/// A window wider than the monitor keeps its left edge on screen, or its
/// right edge on the right, since that is where its content is.
#[must_use]
pub fn top_edge(monitor: Rect, window: Size, place: Place, top_margin: u32) -> Point {
    let free = i64::from(monitor.size.width).saturating_sub(i64::from(window.width));
    let offset_x = match place {
        Place::Left => 0,
        Place::Center => (free / 2).max(0),
        Place::Right => free,
    };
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
        let pos = top_edge(rect(0, 0, 1920, 1080), WINDOW, Place::Center, 8);
        assert_eq!(pos, Point { x: 760, y: 8 });
    }

    #[test]
    fn respects_monitor_origin() {
        let pos = top_edge(rect(1920, 0, 2560, 1440), WINDOW, Place::Center, 0);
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
        let pos = top_edge(rect(-1920, -200, 1920, 1080), WINDOW, Place::Center, 10);
        assert_eq!(pos, Point { x: -1160, y: -190 });
    }

    #[test]
    fn odd_free_space_rounds_down() {
        let pos = top_edge(rect(0, 0, 1001, 800), WINDOW, Place::Center, 0);
        assert_eq!(pos.x, 300);
    }

    #[test]
    fn wider_window_aligns_left() {
        let pos = top_edge(rect(100, 0, 300, 800), WINDOW, Place::Center, 0);
        assert_eq!(pos.x, 100);
    }

    #[test]
    fn sits_at_either_side() {
        let monitor = rect(-1920, -200, 1920, 1080);
        let at = |place| top_edge(monitor, WINDOW, place, 0);
        assert_eq!(at(Place::Left), Point { x: -1920, y: -200 });
        assert_eq!(at(Place::Right), Point { x: -400, y: -200 });
    }

    #[test]
    fn wider_window_keeps_the_side_it_is_on() {
        let at = |place| top_edge(rect(100, 0, 300, 800), WINDOW, place, 0).x;
        assert_eq!(at(Place::Left), 100);
        assert_eq!(at(Place::Right), 0);
    }

    const ISLAND: LogicalSize = LogicalSize {
        width: 400.0,
        height: 160.0,
    };

    #[test]
    fn frame_at_100_percent() {
        let frame = island_frame(
            rect(0, 0, 1920, 1080),
            1.0,
            ISLAND,
            Place::Center,
            Edge::Top,
            8.0,
        );
        assert_eq!(frame, rect(760, 8, 400, 160));
    }

    #[test]
    fn frame_at_125_percent() {
        let frame = island_frame(
            rect(0, 0, 1920, 1080),
            1.25,
            ISLAND,
            Place::Center,
            Edge::Top,
            8.0,
        );
        assert_eq!(frame, rect(710, 10, 500, 200));
    }

    #[test]
    fn frame_at_150_percent_on_secondary_monitor() {
        let frame = island_frame(
            rect(1920, 0, 2560, 1440),
            1.5,
            ISLAND,
            Place::Center,
            Edge::Top,
            8.0,
        );
        assert_eq!(frame, rect(1920 + 980, 12, 600, 240));
    }

    #[test]
    fn frame_at_200_percent_with_negative_origin() {
        let frame = island_frame(
            rect(-3840, -400, 3840, 2160),
            2.0,
            ISLAND,
            Place::Center,
            Edge::Top,
            8.0,
        );
        assert_eq!(frame, rect(-2320, -384, 800, 320));
    }

    #[test]
    fn bottom_stays_fixed_across_resizes_on_a_negative_origin_monitor() {
        let monitor = rect(-2560, -1440, 2560, 1440);
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
            for place in [Place::Left, Place::Center, Place::Right] {
                let compact = island_frame(monitor, scale, ISLAND, place, Edge::Bottom, 8.0);
                let full = island_frame(
                    monitor,
                    scale,
                    LogicalSize {
                        height: 640.0,
                        ..ISLAND
                    },
                    place,
                    Edge::Bottom,
                    8.0,
                );
                assert_eq!(Edge::Bottom.anchored(compact, full.size.height), full);
                assert_eq!(
                    i64::from(full.origin.y) + i64::from(full.size.height),
                    -i64::from(to_physical(8.0, scale))
                );
                assert_eq!(full.origin.x, top_edge(monitor, full.size, place, 0).x);
            }
        }
    }

    #[test]
    fn frame_keeps_logical_size_on_every_scale() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0] {
            let frame = island_frame(
                rect(0, 0, 7680, 4320),
                scale,
                ISLAND,
                Place::Center,
                Edge::Top,
                8.0,
            );
            assert_eq!(f64::from(frame.size.width), ISLAND.width * scale);
            assert_eq!(f64::from(frame.size.height), ISLAND.height * scale);
        }
    }

    #[test]
    fn a_size_scales_the_whole_frame() {
        let monitor = rect(0, 0, 1920, 1080);
        for (size, wanted) in [
            (IslandSize::Small, rect(790, 7, 340, 136)),
            (IslandSize::Normal, rect(760, 8, 400, 160)),
            (IslandSize::Large, rect(720, 10, 480, 192)),
        ] {
            let frame = island_frame(monitor, size.zoom(), ISLAND, Place::Center, Edge::Top, 8.0);
            assert_eq!(frame, wanted, "{size:?}");
        }
    }

    #[test]
    fn a_window_is_no_wider_than_its_monitor() {
        let monitor = rect(0, 0, 1920, 1080);
        assert_eq!(fit_width(1200.0, monitor, 1.5), 1200.0);
        assert_eq!(fit_width(1200.0, monitor, 2.0), 960.0);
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
