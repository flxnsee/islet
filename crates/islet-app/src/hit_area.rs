//! Click-through: only the island's visible shapes catch the mouse.
//!
//! The UI reports the bounds of what it draws (the line, plus an open
//! dropdown or tooltip) whenever they change, and the window region is
//! clipped to them. Clicks outside the region go to whatever is below the
//! island. The last report is kept so the region can be rebuilt when the DPI
//! scale changes and the UI has nothing new to report.

use std::sync::{Mutex, PoisonError};

use anyhow::Context as _;
use islet_core::hit_area::{HitArea, LogicalRect};
use islet_core::layout::{Edge, Point, Rect, Size, to_physical};
use serde::Deserialize;
use tauri::{Manager as _, State, WebviewWindow};

/// Enough for the line, the lyrics beside it and a one-line tooltip.
/// Keep the full width so opening a panel never moves its anchor.
const COMPACT_HEIGHT: f64 = 112.0;

fn surface_height(requests: &[HitAreaRequest], full: f64) -> f64 {
    if requests
        .iter()
        .any(|area| area.y + area.height > COMPACT_HEIGHT)
    {
        full
    } else {
        COMPACT_HEIGHT.min(full)
    }
}

/// The UI measures y inward from the chosen edge so an open panel can
/// request the full surface while the viewport is still compact.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct HitAreaRequest {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    radius: f64,
}

impl HitAreaRequest {
    fn physical(self, edge: Edge, scale: f64, size: Size) -> anyhow::Result<Option<HitArea>> {
        let bounds = LogicalRect {
            x: self.x,
            y: self.y,
            width: self.width,
            height: self.height,
        };
        let Some(mut area) =
            HitArea::from_logical(bounds, self.radius, scale, size).context("invalid hit area")?
        else {
            return Ok(None);
        };
        if edge == Edge::Bottom {
            // Mirror after clipping and rounding to physical pixels.
            let y = i64::from(size.height)
                - i64::from(area.rect.size.height)
                - i64::from(area.rect.origin.y);
            area.rect.origin.y = i32::try_from(y).context("hit area outside the window")?;
        }
        Ok(Some(area))
    }
}

/// The shapes the UI reported last.
#[derive(Debug, Default)]
pub struct LastHitArea(Mutex<Option<Vec<HitAreaRequest>>>);

impl LastHitArea {
    /// Keep the same surface when the monitor or DPI changes.
    pub fn height(&self, full: f64) -> f64 {
        let last = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        surface_height(last.as_deref().unwrap_or_default(), full)
    }

    fn get(&self) -> Option<Vec<HitAreaRequest>> {
        // The value is replaced whole, so a panic elsewhere cannot leave it
        // half written.
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set(&self, areas: Vec<HitAreaRequest>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(areas);
    }
}

/// Restricts mouse input on the island window to the reported shapes.
#[tauri::command]
pub fn set_hit_area(
    window: WebviewWindow,
    last: State<'_, LastHitArea>,
    areas: Vec<HitAreaRequest>,
) -> Result<(), String> {
    last.set(areas.clone());
    apply(&window, &areas).map_err(|err| {
        tracing::warn!(error = format!("{err:#}"), "failed to set hit area");
        format!("{err:#}")
    })
}

/// Makes the whole window click-through and invisible until the UI reports
/// its shapes, so the window never blocks clicks while it loads.
///
/// # Errors
///
/// Returns an error if the window region cannot be changed.
pub fn clear(window: &WebviewWindow) -> anyhow::Result<()> {
    apply(window, &[])
}

/// Rebuilds the region from the last reported shapes for the window's
/// current scale and size. Does nothing before the UI's first report.
///
/// # Errors
///
/// Returns an error if the window region cannot be changed.
pub fn reapply(window: &WebviewWindow) -> anyhow::Result<()> {
    match window.state::<LastHitArea>().get() {
        Some(areas) => apply(window, &areas),
        None => Ok(()),
    }
}

fn apply(window: &WebviewWindow, requests: &[HitAreaRequest]) -> anyhow::Result<()> {
    let own = crate::window::own_window(window)?;
    let mut areas = Vec::with_capacity(requests.len());
    if !requests.is_empty() {
        let scale = window
            .scale_factor()
            .context("failed to read the window scale factor")?;
        let size = window
            .inner_size()
            .context("failed to read the window size")?;
        // Measure panels at their full height even while compact. Grow
        // before clipping the region, and shrink once the panel is gone.
        let height = to_physical(
            surface_height(requests, crate::window::island_size(window)?.height),
            scale,
        );
        let edge = window
            .state::<crate::settings::Config>()
            .settings()
            .island
            .edge;
        if size.height != height {
            let pos = window
                .outer_position()
                .context("failed to read island position")?;
            let frame = Rect {
                origin: Point { x: pos.x, y: pos.y },
                size: Size {
                    width: size.width,
                    height: size.height,
                },
            };
            own.set_frame(edge.anchored(frame, height))
                .context("failed to fit the island to its content")?;
        }
        let size = Size {
            width: size.width,
            height,
        };
        for req in requests {
            if let Some(area) = req.physical(edge, scale, size)? {
                areas.push(area);
            }
        }
    }

    own.set_region(&areas)
        .context("failed to apply the window region")?;

    tracing::debug!(?areas, "hit area updated");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bottom_regions_follow_the_resized_surface_at_fractional_scale() {
        let sliver = HitAreaRequest {
            x: 12.0,
            y: 0.0,
            width: 200.0,
            height: 6.0,
            radius: 3.0,
        };
        let panel = HitAreaRequest {
            y: 52.0,
            height: 581.0,
            ..sliver
        };
        for height in [140, 800] {
            let size = Size {
                width: 1500,
                height,
            };
            let hit = sliver
                .physical(Edge::Bottom, 1.25, size)
                .unwrap()
                .unwrap()
                .rect;
            assert_eq!(hit.size.height, 8);
            assert_eq!(hit.origin.y, i32::try_from(height).unwrap() - 8);
            let hit = panel
                .physical(Edge::Bottom, 1.25, size)
                .unwrap()
                .unwrap()
                .rect;
            assert_eq!(hit.origin.y, if height == 140 { 0 } else { 8 });
            assert_eq!(
                hit.origin.y + i32::try_from(hit.size.height).unwrap(),
                i32::try_from(height).unwrap() - 65
            );
        }
    }

    #[test]
    fn only_a_panel_needs_the_tall_surface() {
        let area = |y, height| HitAreaRequest {
            x: 0.0,
            y,
            width: 300.0,
            height,
            radius: 8.0,
        };
        let line = area(7.0, 53.0);
        let tip = area(62.0, 26.0);
        let panel = area(59.0, 581.0);
        let last = LastHitArea::default();
        assert_eq!(last.height(640.0), COMPACT_HEIGHT);
        last.set(vec![line, line, tip]);
        assert_eq!(last.height(640.0), COMPACT_HEIGHT);
        last.set(vec![line, panel, tip]);
        assert_eq!(last.height(640.0), 640.0);
        last.set(vec![line]);
        assert_eq!(last.height(640.0), COMPACT_HEIGHT);
    }
}
