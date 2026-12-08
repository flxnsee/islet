//! Window previews: where each live thumbnail goes in the island window.
//!
//! The UI draws a frame for every window it previews and reports the
//! frames in logical (CSS) pixels. The Windows layer asks the desktop
//! window manager to draw each window's thumbnail into the island window,
//! inside its frame. The thumbnail keeps the window's shape, is centred in
//! the frame and is never drawn larger than the window itself.
//!
//! [`Thumbnails`] keeps one thumbnail per previewed window, so a window
//! keeps its thumbnail while its frame moves, and thumbnails of windows no
//! longer previewed are released.

use std::collections::HashMap;

use crate::apps::WindowId;
use crate::hit_area::LogicalRect;
use crate::layout::{Point, Rect, Size};

/// Turns a frame reported in logical pixels into physical pixels for
/// `scale_factor`, clipped to a client area of size `window`.
///
/// Edges are rounded inwards, so the thumbnail never spills over the frame
/// the UI drew. Returns `None` for a frame that is invalid, empty or
/// entirely outside the window.
#[must_use]
pub fn physical_frame(frame: LogicalRect, scale_factor: f64, window: Size) -> Option<Rect> {
    let values = [frame.x, frame.y, frame.width, frame.height, scale_factor];
    if values.iter().any(|v| !v.is_finite()) || scale_factor <= 0.0 {
        return None;
    }
    let max_x = f64::from(window.width);
    let max_y = f64::from(window.height);
    let left = (frame.x * scale_factor).ceil().clamp(0.0, max_x);
    let top = (frame.y * scale_factor).ceil().clamp(0.0, max_y);
    let right = ((frame.x + frame.width) * scale_factor)
        .floor()
        .clamp(0.0, max_x);
    let bottom = ((frame.y + frame.height) * scale_factor)
        .floor()
        .clamp(0.0, max_y);
    if right <= left || bottom <= top {
        return None;
    }
    Some(Rect {
        origin: Point {
            x: whole_i32(left),
            y: whole_i32(top),
        },
        size: Size {
            width: whole_u32(right - left),
            height: whole_u32(bottom - top),
        },
    })
}

/// Where a thumbnail of a window of size `source` goes inside `frame`: as
/// large as fits without changing its shape or growing past its own size,
/// centred. Returns `None` if either is empty.
#[must_use]
pub fn fit(source: Size, frame: Rect) -> Option<Rect> {
    if source.width == 0 || source.height == 0 || frame.size.width == 0 || frame.size.height == 0 {
        return None;
    }
    let scale = (f64::from(frame.size.width) / f64::from(source.width))
        .min(f64::from(frame.size.height) / f64::from(source.height))
        .min(1.0);
    let width = (f64::from(source.width) * scale)
        .round()
        .clamp(1.0, f64::from(frame.size.width));
    let height = (f64::from(source.height) * scale)
        .round()
        .clamp(1.0, f64::from(frame.size.height));
    let width = whole_u32(width);
    let height = whole_u32(height);
    let x = i64::from(frame.origin.x) + i64::from((frame.size.width - width) / 2);
    let y = i64::from(frame.origin.y) + i64::from((frame.size.height - height) / 2);
    Some(Rect {
        origin: Point {
            x: i32::try_from(x).ok()?,
            y: i32::try_from(y).ok()?,
        },
        size: Size { width, height },
    })
}

/// Converts an opacity from `0.0` to `1.0` to the byte the window manager
/// takes. Anything that is not a number counts as fully opaque.
#[must_use]
pub fn opacity_byte(opacity: f64) -> u8 {
    if opacity.is_nan() {
        return u8::MAX;
    }
    // Clamped to 0..=255 first, so the cast cannot truncate.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let byte = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    byte
}

/// One thumbnail per previewed window.
///
/// `T` is the thumbnail itself; dropping it releases it.
#[derive(Debug)]
pub struct Thumbnails<T> {
    shown: HashMap<WindowId, T>,
}

impl<T> Default for Thumbnails<T> {
    fn default() -> Self {
        Self {
            shown: HashMap::new(),
        }
    }
}

impl<T> Thumbnails<T> {
    /// Keeps thumbnails for exactly the windows in `wanted`: releases the
    /// others, and creates the missing ones with `create`, which may fail
    /// by returning `None` (that window is then simply not previewed, and
    /// is tried again on the next call). Returns each wanted window that
    /// has a thumbnail, in the order of `wanted`, so the caller can place
    /// it.
    pub fn sync(
        &mut self,
        wanted: &[WindowId],
        mut create: impl FnMut(WindowId) -> Option<T>,
    ) -> Vec<(WindowId, &mut T)> {
        self.shown.retain(|id, _| wanted.contains(id));
        for &id in wanted {
            if !self.shown.contains_key(&id)
                && let Some(thumbnail) = create(id)
            {
                self.shown.insert(id, thumbnail);
            }
        }
        // Collect in the order asked for; a window asked for twice is
        // placed once.
        let mut placed: Vec<WindowId> = Vec::with_capacity(wanted.len());
        for &id in wanted {
            if self.shown.contains_key(&id) && !placed.contains(&id) {
                placed.push(id);
            }
        }
        let mut out: Vec<(WindowId, &mut T)> = self
            .shown
            .iter_mut()
            .map(|(&id, thumbnail)| (id, thumbnail))
            .collect();
        out.sort_by_key(|(id, _)| placed.iter().position(|p| p == id));
        out
    }

    /// Releases every thumbnail.
    pub fn clear(&mut self) {
        self.shown.clear();
    }

    /// How many windows have a thumbnail.
    #[must_use]
    pub fn len(&self) -> usize {
        self.shown.len()
    }

    /// Whether no window has a thumbnail.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.shown.is_empty()
    }
}

/// Converts a whole number already clamped to the window size.
fn whole_i32(value: f64) -> i32 {
    // `as` saturates for out-of-range floats, and callers clamp anyway.
    #[allow(clippy::cast_possible_truncation)]
    let out = value as i32;
    out
}

/// Converts a whole, non-negative number already clamped to the window size.
fn whole_u32(value: f64) -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let out = value as u32;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Size = Size {
        width: 1200,
        height: 300,
    };

    fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
        Rect {
            origin: Point { x, y },
            size: Size { width, height },
        }
    }

    fn logical(x: f64, y: f64, width: f64, height: f64) -> LogicalRect {
        LogicalRect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn frames_scale_and_round_inwards() {
        assert_eq!(
            physical_frame(logical(10.0, 20.0, 100.0, 60.0), 1.0, WINDOW),
            Some(rect(10, 20, 100, 60))
        );
        assert_eq!(
            physical_frame(logical(10.3, 20.5, 100.0, 60.0), 1.5, WINDOW),
            Some(rect(16, 31, 149, 89))
        );
    }

    #[test]
    fn frames_are_clipped_to_the_window() {
        assert_eq!(
            physical_frame(logical(1150.0, 280.0, 100.0, 60.0), 1.0, WINDOW),
            Some(rect(1150, 280, 50, 20))
        );
        assert_eq!(
            physical_frame(logical(1300.0, 0.0, 100.0, 60.0), 1.0, WINDOW),
            None
        );
    }

    #[test]
    fn bad_frames_are_left_out() {
        assert_eq!(
            physical_frame(logical(0.0, 0.0, 0.0, 60.0), 1.0, WINDOW),
            None
        );
        assert_eq!(
            physical_frame(logical(f64::NAN, 0.0, 10.0, 10.0), 1.0, WINDOW),
            None
        );
        assert_eq!(
            physical_frame(logical(0.0, 0.0, 10.0, 10.0), 0.0, WINDOW),
            None
        );
        assert_eq!(
            physical_frame(logical(0.0, 0.0, 10.0, 10.0), f64::INFINITY, WINDOW),
            None
        );
    }

    #[test]
    fn wide_windows_fit_the_width_and_centre_vertically() {
        let source = Size {
            width: 1920,
            height: 1080,
        };
        assert_eq!(
            fit(source, rect(100, 50, 200, 120)),
            Some(rect(100, 53, 200, 113))
        );
    }

    #[test]
    fn tall_windows_fit_the_height_and_centre_horizontally() {
        let source = Size {
            width: 600,
            height: 1200,
        };
        assert_eq!(
            fit(source, rect(0, 0, 200, 120)),
            Some(rect(70, 0, 60, 120))
        );
    }

    #[test]
    fn small_windows_are_not_enlarged() {
        let source = Size {
            width: 80,
            height: 40,
        };
        assert_eq!(
            fit(source, rect(0, 0, 200, 120)),
            Some(rect(60, 40, 80, 40))
        );
    }

    #[test]
    fn empty_sources_do_not_fit() {
        assert_eq!(
            fit(
                Size {
                    width: 0,
                    height: 0
                },
                rect(0, 0, 200, 120)
            ),
            None
        );
        let source = Size {
            width: 10,
            height: 10,
        };
        assert_eq!(fit(source, rect(0, 0, 0, 120)), None);
    }

    #[test]
    fn extreme_shapes_keep_at_least_a_pixel() {
        let source = Size {
            width: 100_000,
            height: 1,
        };
        assert_eq!(fit(source, rect(0, 0, 200, 120)), Some(rect(0, 59, 200, 1)));
    }

    #[test]
    fn opacity_maps_to_a_byte() {
        assert_eq!(opacity_byte(0.0), 0);
        assert_eq!(opacity_byte(0.5), 128);
        assert_eq!(opacity_byte(1.0), 255);
        assert_eq!(opacity_byte(-3.0), 0);
        assert_eq!(opacity_byte(7.0), 255);
        assert_eq!(opacity_byte(f64::NAN), 255);
    }

    #[test]
    fn thumbnails_follow_the_wanted_windows() {
        let mut thumbnails: Thumbnails<i64> = Thumbnails::default();
        let mut created = Vec::new();
        let ids = |list: Vec<(WindowId, &mut i64)>| -> Vec<i64> {
            list.into_iter().map(|(id, _)| id.0).collect()
        };

        let shown = thumbnails.sync(&[WindowId(1), WindowId(2)], |id| {
            created.push(id.0);
            Some(id.0)
        });
        assert_eq!(ids(shown), vec![1, 2]);
        assert_eq!(created, vec![1, 2]);

        // Window 1 keeps its thumbnail, 2 is released, 3 is new.
        let shown = thumbnails.sync(&[WindowId(3), WindowId(1)], |id| {
            created.push(id.0);
            Some(id.0)
        });
        assert_eq!(ids(shown), vec![3, 1]);
        assert_eq!(created, vec![1, 2, 3]);
        assert_eq!(thumbnails.len(), 2);

        thumbnails.clear();
        assert!(thumbnails.is_empty());
    }

    #[test]
    fn failed_thumbnails_are_retried_and_duplicates_placed_once() {
        let mut thumbnails: Thumbnails<i64> = Thumbnails::default();
        let shown = thumbnails.sync(&[WindowId(1), WindowId(2)], |id| {
            (id.0 != 2).then_some(id.0)
        });
        assert_eq!(shown.len(), 1);

        let mut tried = Vec::new();
        let shown = thumbnails.sync(&[WindowId(2), WindowId(1), WindowId(2)], |id| {
            tried.push(id.0);
            Some(id.0)
        });
        assert_eq!(shown.len(), 2);
        assert_eq!(tried, vec![2]);
    }
}
