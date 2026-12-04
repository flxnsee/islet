//! Click-through: only the pill catches the mouse.
//!
//! The UI reports the pill's bounds whenever they change, and the window
//! region is clipped to them. Clicks outside the region go to whatever is
//! below the island. The last report is kept so the region can be rebuilt
//! when the DPI scale changes and the UI has nothing new to report.

use std::sync::{Mutex, PoisonError};

use anyhow::{Context as _, anyhow};
use islet_core::hit_area::{HitArea, LogicalRect};
use islet_core::layout::Size;
use islet_windows::region::OwnWindow;
use serde::Deserialize;
use tauri::{Manager as _, State, WebviewWindow};

/// Pill bounds as reported by the UI, in CSS pixels relative to the viewport.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct HitAreaRequest {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    radius: f64,
}

/// The pill bounds the UI reported last.
#[derive(Debug, Default)]
pub struct LastHitArea(Mutex<Option<HitAreaRequest>>);

impl LastHitArea {
    fn get(&self) -> Option<HitAreaRequest> {
        // The value is a plain copy, so a panic elsewhere cannot leave it
        // half written.
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, area: HitAreaRequest) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(area);
    }
}

/// Restricts mouse input on the island window to the reported pill bounds.
#[tauri::command]
pub fn set_hit_area(
    window: WebviewWindow,
    last: State<'_, LastHitArea>,
    area: HitAreaRequest,
) -> Result<(), String> {
    last.set(area);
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

/// Rebuilds the region from the last reported bounds for the window's
/// current scale and size. Does nothing before the UI's first report.
///
/// # Errors
///
/// Returns an error if the window region cannot be changed.
pub fn reapply(window: &WebviewWindow) -> anyhow::Result<()> {
    match window.state::<LastHitArea>().get() {
        Some(area) => apply(window, Some(area)),
        None => Ok(()),
    }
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
