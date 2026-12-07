//! The interactive part of the island window.
//!
//! The window is larger than the island so the island can grow and show
//! dropdowns, but only what is drawn should catch the mouse. The UI reports
//! the bounds of each shape in logical (CSS) pixels and
//! [`HitArea::from_logical`] turns each into a physical-pixel rounded
//! rectangle relative to the window's client area.

use crate::layout::{Point, Rect, Size};

/// A rectangle in logical (CSS) pixels relative to the window's client area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A rounded rectangle in physical pixels relative to the window's client area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HitArea {
    pub rect: Rect,
    /// Corner radius, at most half of the shorter side.
    pub corner_radius: u32,
}

/// Errors from converting reported bounds into a [`HitArea`].
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum HitAreaError {
    #[error("hit area contains a non-finite value")]
    NonFinite,
    #[error("scale factor must be positive and finite, got {0}")]
    InvalidScale(f64),
}

impl HitArea {
    /// Converts logical bounds and corner radius to physical pixels for
    /// `scale_factor`, clipped to a client area of size `window`.
    ///
    /// Edges are rounded outwards so anti-aliased pixels of the shape stay
    /// inside the hit area. Returns `Ok(None)` when nothing of the area is
    /// left inside the window, so the whole window should let clicks through.
    ///
    /// # Errors
    ///
    /// Returns an error if any input is NaN or infinite, or if the scale
    /// factor is not positive.
    pub fn from_logical(
        bounds: LogicalRect,
        corner_radius: f64,
        scale_factor: f64,
        window: Size,
    ) -> Result<Option<Self>, HitAreaError> {
        if !(scale_factor.is_finite() && scale_factor > 0.0) {
            return Err(HitAreaError::InvalidScale(scale_factor));
        }
        let values = [
            bounds.x,
            bounds.y,
            bounds.width,
            bounds.height,
            corner_radius,
        ];
        if values.iter().any(|v| !v.is_finite()) {
            return Err(HitAreaError::NonFinite);
        }

        let max_x = f64::from(window.width);
        let max_y = f64::from(window.height);
        let left = (bounds.x * scale_factor).floor().clamp(0.0, max_x);
        let top = (bounds.y * scale_factor).floor().clamp(0.0, max_y);
        let right = ((bounds.x + bounds.width) * scale_factor)
            .ceil()
            .clamp(0.0, max_x);
        let bottom = ((bounds.y + bounds.height) * scale_factor)
            .ceil()
            .clamp(0.0, max_y);
        if right <= left || bottom <= top {
            return Ok(None);
        }

        let width = right - left;
        let height = bottom - top;
        let radius = (corner_radius * scale_factor)
            .round()
            .clamp(0.0, width.min(height) / 2.0)
            .floor();

        Ok(Some(Self {
            rect: Rect {
                origin: Point {
                    x: to_i32(left),
                    y: to_i32(top),
                },
                size: Size {
                    width: to_u32(width),
                    height: to_u32(height),
                },
            },
            corner_radius: to_u32(radius),
        }))
    }
}

/// Converts a whole number already clamped to `0..=u32::MAX`.
fn to_u32(value: f64) -> u32 {
    // Callers clamp to the window size, which fits in u32.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let out = value as u32;
    out
}

/// Converts a whole number already clamped to the window size.
fn to_i32(value: f64) -> i32 {
    // `as` saturates for out-of-range floats, and callers clamp anyway.
    #[allow(clippy::cast_possible_truncation)]
    let out = value as i32;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Size = Size {
        width: 400,
        height: 160,
    };

    fn bounds(x: f64, y: f64, width: f64, height: f64) -> LogicalRect {
        LogicalRect {
            x,
            y,
            width,
            height,
        }
    }

    fn area(x: i32, y: i32, width: u32, height: u32, corner_radius: u32) -> HitArea {
        HitArea {
            rect: Rect {
                origin: Point { x, y },
                size: Size { width, height },
            },
            corner_radius,
        }
    }

    #[test]
    fn converts_at_100_percent() {
        let hit = HitArea::from_logical(bounds(137.0, 0.0, 126.0, 36.0), 18.0, 1.0, WINDOW);
        assert_eq!(hit, Ok(Some(area(137, 0, 126, 36, 18))));
    }

    #[test]
    fn scales_for_high_dpi() {
        let window = Size {
            width: 600,
            height: 240,
        };
        let hit = HitArea::from_logical(bounds(137.0, 0.0, 126.0, 36.0), 18.0, 1.5, window);
        assert_eq!(hit, Ok(Some(area(205, 0, 190, 54, 27))));
    }

    #[test]
    fn rounds_fractional_edges_outwards() {
        let hit = HitArea::from_logical(bounds(10.4, 0.6, 20.2, 10.2), 0.0, 1.0, WINDOW);
        assert_eq!(hit, Ok(Some(area(10, 0, 21, 11, 0))));
    }

    #[test]
    fn clips_to_window() {
        let hit = HitArea::from_logical(bounds(-20.0, -5.0, 500.0, 200.0), 0.0, 1.0, WINDOW);
        assert_eq!(hit, Ok(Some(area(0, 0, 400, 160, 0))));
    }

    #[test]
    fn caps_radius_at_half_the_short_side() {
        let hit = HitArea::from_logical(bounds(0.0, 0.0, 100.0, 30.0), 99.0, 1.0, WINDOW);
        assert_eq!(hit, Ok(Some(area(0, 0, 100, 30, 15))));
    }

    #[test]
    fn empty_or_outside_area_is_none() {
        assert_eq!(
            HitArea::from_logical(bounds(10.0, 10.0, 0.0, 20.0), 0.0, 1.0, WINDOW),
            Ok(None)
        );
        assert_eq!(
            HitArea::from_logical(bounds(500.0, 0.0, 50.0, 20.0), 0.0, 1.0, WINDOW),
            Ok(None)
        );
    }

    #[test]
    fn rejects_bad_input() {
        assert_eq!(
            HitArea::from_logical(bounds(f64::NAN, 0.0, 1.0, 1.0), 0.0, 1.0, WINDOW),
            Err(HitAreaError::NonFinite)
        );
        assert_eq!(
            HitArea::from_logical(bounds(0.0, 0.0, 1.0, 1.0), f64::INFINITY, 1.0, WINDOW),
            Err(HitAreaError::NonFinite)
        );
        assert_eq!(
            HitArea::from_logical(bounds(0.0, 0.0, 1.0, 1.0), 0.0, 0.0, WINDOW),
            Err(HitAreaError::InvalidScale(0.0))
        );
    }
}
