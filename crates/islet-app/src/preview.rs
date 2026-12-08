//! Window previews: live thumbnails of running apps' windows.
//!
//! The UI draws a card for each window of the app under the pointer and
//! reports where each card's picture goes, in CSS pixels, with
//! `set_previews`. The window manager then draws each window's live
//! thumbnail into the island window at that spot, over the web content.
//! An empty list removes them all.
//!
//! Only windows the island lists as running apps can be previewed.

use std::sync::{Mutex, PoisonError};

use anyhow::Context as _;
use islet_core::apps::WindowId;
use islet_core::hit_area::LogicalRect;
use islet_core::layout::Size;
use islet_core::preview::{self, Thumbnails};
use islet_windows::thumbnail::Thumbnail;
use serde::Deserialize;
use tauri::{State, WebviewWindow};

use crate::apps::Apps;

/// Most windows previewed at once, well above what the UI shows.
const MAX_PREVIEWS: usize = 16;

/// Where the UI wants a window's thumbnail, in CSS pixels relative to the
/// viewport.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct PreviewRequest {
    window: WindowId,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    /// From 0 (hidden) to 1 (opaque), for fading in.
    opacity: f64,
}

/// The thumbnails shown now.
#[derive(Debug, Default)]
pub struct Previews(Mutex<Thumbnails<Thumbnail>>);

/// Shows a live thumbnail of each requested window at its spot, and
/// removes every other thumbnail.
#[tauri::command]
pub fn set_previews(
    window: WebviewWindow,
    previews: State<'_, Previews>,
    apps: State<'_, Apps>,
    requests: Vec<PreviewRequest>,
) -> Result<(), String> {
    apply(&window, &previews, &apps, &requests).map_err(|err| {
        tracing::warn!(error = format!("{err:#}"), "failed to show window previews");
        format!("{err:#}")
    })
}

fn apply(
    window: &WebviewWindow,
    previews: &Previews,
    apps: &Apps,
    requests: &[PreviewRequest],
) -> anyhow::Result<()> {
    let mut thumbnails = previews.0.lock().unwrap_or_else(PoisonError::into_inner);
    let requests: Vec<&PreviewRequest> = requests
        .iter()
        .filter(|req| apps.is_listed(req.window))
        .take(MAX_PREVIEWS)
        .collect();
    if requests.is_empty() {
        thumbnails.clear();
        return Ok(());
    }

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
    let own = crate::window::own_window(window)?;

    let wanted: Vec<WindowId> = requests.iter().map(|req| req.window).collect();
    let shown = thumbnails.sync(&wanted, |id| match own.thumbnail(id) {
        Ok(thumbnail) => Some(thumbnail),
        Err(err) => {
            tracing::debug!(error = %err, window = id.0, "no thumbnail for window");
            None
        }
    });
    for (id, thumbnail) in shown {
        let Some(req) = requests.iter().find(|req| req.window == id) else {
            continue;
        };
        let bounds = LogicalRect {
            x: req.x,
            y: req.y,
            width: req.width,
            height: req.height,
        };
        let Some(frame) = preview::physical_frame(bounds, scale, size) else {
            // Nothing of the frame is inside the window: keep the
            // thumbnail but hide it.
            if let Err(err) = thumbnail.hide() {
                tracing::debug!(error = %err, window = id.0, "failed to hide a thumbnail");
            }
            continue;
        };
        if let Err(err) = thumbnail.place(frame, preview::opacity_byte(req.opacity)) {
            tracing::debug!(error = %err, window = id.0, "failed to place a thumbnail");
        }
    }
    Ok(())
}
