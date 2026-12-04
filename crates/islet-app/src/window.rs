//! The island overlay window: placement and first show.

use anyhow::{Context as _, anyhow};
use islet_core::layout::{self, Point, Rect, Size};
use tauri::{AppHandle, Manager as _, Monitor, PhysicalPosition, WebviewWindow};

/// Label of the island window declared in `tauri.conf.json`.
pub const ISLAND_LABEL: &str = "island";

/// Gap between the top edge of the monitor and the island, in logical pixels.
const TOP_MARGIN: f64 = 8.0;

/// Positions the island at the top center of the primary monitor and shows it.
///
/// The window starts hidden (see `tauri.conf.json`) so it never flashes at
/// the default position, and starts fully click-through until the UI reports
/// where the pill is.
///
/// # Errors
///
/// Returns an error if the window is missing or no monitor can be found.
pub fn show_island(app: &AppHandle) -> anyhow::Result<()> {
    let window = app
        .get_webview_window(ISLAND_LABEL)
        .ok_or_else(|| anyhow!("window `{ISLAND_LABEL}` is not declared"))?;

    place_top_center(&window)?;
    crate::hit_area::clear(&window)?;
    window.show().context("failed to show the island window")?;
    Ok(())
}

fn place_top_center(window: &WebviewWindow) -> anyhow::Result<()> {
    let monitor = target_monitor(window)?;
    let window_size = window
        .outer_size()
        .context("failed to read the island window size")?;

    let monitor_rect = Rect {
        origin: Point {
            x: monitor.position().x,
            y: monitor.position().y,
        },
        size: Size {
            width: monitor.size().width,
            height: monitor.size().height,
        },
    };
    let margin = layout::to_physical(TOP_MARGIN, monitor.scale_factor());
    let pos = layout::top_center(
        monitor_rect,
        Size {
            width: window_size.width,
            height: window_size.height,
        },
        margin,
    );

    tracing::debug!(
        monitor = monitor.name().map_or("unknown", String::as_str),
        scale = monitor.scale_factor(),
        x = pos.x,
        y = pos.y,
        "placing island"
    );
    window
        .set_position(PhysicalPosition::new(pos.x, pos.y))
        .context("failed to move the island window")
}

/// Prefers the primary monitor and falls back to the window's current one.
fn target_monitor(window: &WebviewWindow) -> anyhow::Result<Monitor> {
    if let Some(monitor) = window
        .primary_monitor()
        .context("failed to query the primary monitor")?
    {
        return Ok(monitor);
    }
    window
        .current_monitor()
        .context("failed to query the current monitor")?
        .ok_or_else(|| anyhow!("no monitor available"))
}
