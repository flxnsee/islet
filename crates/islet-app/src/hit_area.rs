//! Click-through: only the pill catches the mouse.
//!
//! The UI reports the pill's bounds whenever they change, and the window
//! region is clipped to them. Clicks outside the region go to whatever is
//! below the island.

use anyhow::{Context as _, anyhow};
use islet_core::hit_area::{HitArea, LogicalRect};
use islet_core::layout::Size;
use islet_windows::region::OwnWindow;
use serde::Deserialize;
use tauri::WebviewWindow;

/// Pill bounds as reported by the UI, in CSS pixels relative to the viewport.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct HitAreaRequest {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    radius: f64,
}

/// Restricts mouse input on the island window to the reported pill bounds.
#[tauri::command]
pub fn set_hit_area(window: WebviewWindow, area: HitAreaRequest) -> Result<(), String> {
    apply(&window, Some(area)).map_err(|err| {
        tracing::warn!(error = format!("{err:#}"), "failed to set hit area");
        format!("{err:#}")
    })
}

/// Makes the whole window click-through and invisible until the UI reports
/// the pill, so the window never blocks clicks while it loads.
///
/// # Errors
///
/// Returns an error if the window region cannot be changed.
pub fn clear(window: &WebviewWindow) -> anyhow::Result<()> {
    apply(window, None)
}

fn apply(window: &WebviewWindow, request: Option<HitAreaRequest>) -> anyhow::Result<()> {
    let area = match request {
        None => None,
        Some(req) => {
            let scale = window
                .scale_factor()
                .context("failed to read the window scale factor")?;
            let size = window
                .inner_size()
                .context("failed to read the window size")?;
            let bounds = LogicalRect {
                x: req.x,
                y: req.y,
                width: req.width,
                height: req.height,
            };
            HitArea::from_logical(
                bounds,
                req.radius,
                scale,
                Size {
                    width: size.width,
                    height: size.height,
                },
            )
            .context("invalid hit area")?
        }
    };

    let hwnd = window
        .hwnd()
        .map_err(|err| anyhow!("failed to get the island window handle: {err}"))?;
    // SAFETY: the handle comes from a live Tauri window of this process, and
    // it is only used for the duration of this call.
    let own = unsafe { OwnWindow::from_raw(hwnd.0) };
    own.set_region(area)
        .context("failed to apply the window region")?;

    tracing::debug!(?area, "hit area updated");
    Ok(())
}
