//! Click-through: only the island's visible shapes catch the mouse.
//!
//! The UI reports the bounds of what it draws (the line, plus an open
//! dropdown or tooltip) whenever they change, and the window region is
//! clipped to them. Clicks outside the region go to whatever is below the
//! island. The last report is kept so the region can be rebuilt when the DPI
//! scale changes and the UI has nothing new to report.

use std::sync::{Mutex, PoisonError};

use anyhow::{Context as _, anyhow};
use islet_core::hit_area::{HitArea, LogicalRect};
use islet_core::layout::Size;
use islet_windows::region::OwnWindow;
use serde::Deserialize;
use tauri::{Manager as _, State, WebviewWindow};

/// One shape's bounds as reported by the UI, in CSS pixels relative to the
/// viewport.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct HitAreaRequest {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    radius: f64,
}

/// The shapes the UI reported last.
#[derive(Debug, Default)]
pub struct LastHitArea(Mutex<Option<Vec<HitAreaRequest>>>);

impl LastHitArea {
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
    let mut areas = Vec::with_capacity(requests.len());
    if !requests.is_empty() {
        let scale = window
            .scale_factor()
            .context("failed to read the window scale factor")?;
        let size = window
            .inner_size()
            .context("failed to read the window size")?;
        let size = Size {
            width: size.width,
            height: size.height,
        };
        for req in requests {
            let bounds = LogicalRect {
                x: req.x,
                y: req.y,
                width: req.width,
                height: req.height,
            };
            // Shapes entirely outside the window are simply left out.
            if let Some(area) = HitArea::from_logical(bounds, req.radius, scale, size)
                .context("invalid hit area")?
            {
                areas.push(area);
            }
        }
    }

    let hwnd = window
        .hwnd()
        .map_err(|err| anyhow!("failed to get the island window handle: {err}"))?;
    // SAFETY: the handle comes from a live Tauri window of this process, and
    // it is only used for the duration of this call.
    let own = unsafe { OwnWindow::from_raw(hwnd.0) };
    own.set_region(&areas)
        .context("failed to apply the window region")?;

    tracing::debug!(?areas, "hit area updated");
    Ok(())
}
