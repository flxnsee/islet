//! The island overlay window: placement, first show, and following display
//! changes, fullscreen apps and windows that reach under the island.

use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context as _, anyhow};
use islet_core::dock;
use islet_core::fullscreen::Visibility;
use islet_core::layout::{self, LogicalSize, Point, Rect, Size};
use islet_windows::display::DisplayChange;
use islet_windows::region::OwnWindow;
use tauri::utils::config::WindowConfig;
use tauri::{
    AppHandle, Manager as _, Monitor, PhysicalPosition, PhysicalSize, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::settings::Config;

/// Label of the island window declared in `tauri.conf.json`. It is made
/// in [`show_island`] rather than by Tauri, so a portable copy can keep
/// the web view's files in its own folder.
pub const ISLAND_LABEL: &str = "island";

/// Gap between the top edge of the monitor and the island window, in
/// logical pixels. The window touches the edge, so the sliver the island
/// tucks away to can be reached by pushing the pointer up. The gap above
/// the line is drawn in CSS instead.
const TOP_MARGIN: f64 = 0.0;

/// How far down the line reaches, in logical pixels: `.host` sits 10 px
/// down and `.line` is 44 px tall in `style.css`. A window in front that
/// reaches above this covers the island.
const LINE_BOTTOM: f64 = 54.0;

/// Whether the island was shown through Tauri, so Tauri knows it is
/// visible (see [`sync_shown`]).
static SHOWN_BY_TAURI: AtomicBool = AtomicBool::new(false);

/// Places the island at the top of the primary monitor, shows it, and
/// keeps it there when monitors, resolutions or DPI scales change. Hides it
/// while a fullscreen app is in front of that monitor.
///
/// The window starts hidden (see `tauri.conf.json`) so it never flashes at
/// the default position, and starts fully click-through until the UI reports
/// where the island is.
///
/// # Errors
///
/// Returns an error if the window cannot be made, no monitor can be found, or
/// display changes cannot be watched.
pub fn show_island(app: &AppHandle) -> anyhow::Result<()> {
    let window = make_island(app)?;

    place(&window)?;
    crate::hit_area::clear(&window)?;
    crate::cover::start(app, zone(&window)?);
    let own = own_window(&window)?;
    if let Err(err) = own.keep_frame_unpainted() {
        tracing::warn!(error = %err, "a title bar may show around the island");
    }
    watch_displays(app, own)?;

    let visibility = crate::fullscreen::watch(app, own).unwrap_or_else(|err| {
        tracing::warn!(
            error = format!("{err:#}"),
            "fullscreen apps are not detected, the island stays visible"
        );
        Visibility::Shown
    });
    // The window is an appbar now, so it can dock.
    crate::dock::start(app, own);
    place(&window)?;
    match visibility {
        Visibility::Shown => {
            window.show().context("failed to show the island window")?;
            SHOWN_BY_TAURI.store(true, Ordering::Relaxed);
        }
        Visibility::Hidden => {
            tracing::info!("a fullscreen app is in front, starting hidden");
            crate::webview::set_seen(app, false, |_| {});
        }
    }
    Ok(())
}

/// Lets Tauri know that the island is shown, before a change that makes
/// Tauri apply its own window flags again, such as `set_focusable`.
///
/// An island that started hidden behind a fullscreen app is shown later
/// with `ShowWindow` (see `fullscreen.rs`), so Tauri still takes it for
/// hidden. Applying its flags would then hide the island again, and
/// `set_focus` would do nothing. Showing it through Tauri once puts that
/// right. That may activate the window, so call it only when the island
/// is about to take focus anyway.
///
/// # Errors
///
/// Returns an error if the window's visibility cannot be read or changed.
pub fn sync_shown(window: &WebviewWindow) -> anyhow::Result<()> {
    let visible = window
        .is_visible()
        .context("failed to read the island's visibility")?;
    if needs_sync(SHOWN_BY_TAURI.load(Ordering::Relaxed), visible) {
        tracing::info!("telling the window library the island is shown");
        window.show().context("failed to show the island window")?;
        SHOWN_BY_TAURI.store(true, Ordering::Relaxed);
    }
    Ok(())
}

/// Whether Tauri has to be told the island is shown: it is on screen, but
/// was never shown through Tauri. An island that is hidden right now stays
/// hidden.
fn needs_sync(shown_by_tauri: bool, visible: bool) -> bool {
    visible && !shown_by_tauri
}

/// The island window declared in `tauri.conf.json`.
/// Makes the island window as `tauri.conf.json` declares it, hidden.
fn make_island(app: &AppHandle) -> anyhow::Result<WebviewWindow> {
    let config = island_config(app.config())?;
    let mut builder = WebviewWindowBuilder::from_config(app, config)
        .context("failed to read the island window's config")?;
    if let Some(dir) = crate::folders::webview() {
        builder = builder.data_directory(dir);
    }
    builder.build().context("failed to make the island window")
}

pub fn island_window(app: &AppHandle) -> anyhow::Result<WebviewWindow> {
    app.get_webview_window(ISLAND_LABEL)
        .ok_or_else(|| anyhow!("window `{ISLAND_LABEL}` is not declared"))
}

/// The island's native window, for the Windows integrations.
pub fn own_window(window: &WebviewWindow) -> anyhow::Result<OwnWindow> {
    let hwnd = window
        .hwnd()
        .map_err(|err| anyhow!("failed to get the island window handle: {err}"))?;
    // SAFETY: the handle comes from a live Tauri window of this process, and
    // every watch on it is removed when the window is destroyed.
    Ok(unsafe { OwnWindow::from_raw(hwnd.0) })
}

fn watch_displays(app: &AppHandle, own: OwnWindow) -> anyhow::Result<()> {
    let app = app.clone();
    own.watch_display_changes(move |change| {
        // The callback runs inside the window procedure, so moving the
        // window here would re-enter it. Queue the work on the event loop.
        let handle = app.clone();
        if let Err(err) = app.run_on_main_thread(move || follow_display_change(&handle, change)) {
            tracing::warn!(error = %err, "failed to schedule island placement");
        }
    })
    .context("failed to watch display changes")
}

fn follow_display_change(app: &AppHandle, change: DisplayChange) {
    tracing::debug!(?change, "displays changed");
    settle(app);
}

/// Moves the island to the place in the settings, from the event loop.
pub fn schedule_place(app: &AppHandle) {
    let handle = app.clone();
    if let Err(err) = app.run_on_main_thread(move || settle(&handle)) {
        tracing::warn!(error = %err, "failed to schedule island placement");
    }
}

/// Like [`schedule_place`], but always once the message being handled is
/// done, also from inside the window procedure. On the main thread, Tauri
/// runs the work right away, which would re-enter the window procedure.
pub fn queue_place(app: &AppHandle) {
    let handle = app.clone();
    let spawned = std::thread::Builder::new()
        .name("islet-place".to_owned())
        .spawn(move || schedule_place(&handle));
    if let Err(err) = spawned {
        tracing::warn!(error = %err, "failed to schedule island placement");
    }
}

/// Puts the island where it belongs, and everything that depends on where
/// it is.
fn settle(app: &AppHandle) {
    let result = island_window(app).and_then(|window| {
        place(&window)?;
        crate::cover::set_zone(app, zone(&window)?);
        // The island's CSS bounds stay the same when the scale changes, so
        // the UI does not report them again. Convert them for the new scale.
        crate::hit_area::reapply(&window)
    });
    if let Err(err) = result {
        tracing::warn!(error = format!("{err:#}"), "failed to place the island");
    }
}

/// Sizes the island for the primary monitor's scale and puts it at its
/// place along the top, in its strip if it docks, which this docks or
/// gives back first. Does nothing if it is already there, so repeated
/// display events cost nothing.
///
/// Moving onto a monitor with another scale makes Windows send
/// `WM_DPICHANGED`, which resizes the window and triggers another call to
/// this function. That second call settles on the same frame and stops.
fn place(window: &WebviewWindow) -> anyhow::Result<()> {
    let monitor = target_monitor(window)?;
    let scale = monitor.scale_factor();
    let area = monitor_rect(&monitor);
    let below = crate::dock::follow(window.app_handle(), own_window(window)?, area, scale);
    let mut logical = island_size(window)?;
    logical.height = window
        .state::<crate::hit_area::LastHitArea>()
        .height(logical.height);
    let frame = dock::lowered(
        layout::island_frame(
            area,
            scale,
            logical,
            window.state::<Config>().settings().island.place,
            TOP_MARGIN,
        ),
        below,
    );

    let size = window
        .outer_size()
        .context("failed to read the island window size")?;
    let position = window
        .outer_position()
        .context("failed to read the island window position")?;
    let current = Rect {
        origin: Point {
            x: position.x,
            y: position.y,
        },
        size: Size {
            width: size.width,
            height: size.height,
        },
    };
    if current == frame {
        return Ok(());
    }

    tracing::debug!(
        monitor = monitor.name().map_or("unknown", String::as_str),
        scale,
        x = frame.origin.x,
        y = frame.origin.y,
        width = frame.size.width,
        height = frame.size.height,
        "placing island"
    );
    window
        .set_size(PhysicalSize::new(frame.size.width, frame.size.height))
        .context("failed to resize the island window")?;
    window
        .set_position(PhysicalPosition::new(frame.origin.x, frame.origin.y))
        .context("failed to move the island window")
}

/// The part of the screen the island's line can take up, in physical
/// pixels: the window's columns, from the top of its monitor down to the
/// bottom of the line.
fn zone(window: &WebviewWindow) -> anyhow::Result<Rect> {
    let monitor = target_monitor(window)?;
    let position = window
        .outer_position()
        .context("failed to read the island window position")?;
    let size = window
        .outer_size()
        .context("failed to read the island window size")?;
    let frame = Rect {
        origin: Point {
            x: position.x,
            y: position.y,
        },
        size: Size {
            width: size.width,
            height: size.height,
        },
    };
    Ok(islet_core::cover::island_zone(
        frame,
        monitor_rect(&monitor),
        monitor.scale_factor(),
        LINE_BOTTOM,
    ))
}

/// The island's size in logical pixels, as declared in `tauri.conf.json`.
pub(crate) fn island_size(window: &WebviewWindow) -> anyhow::Result<LogicalSize> {
    let config = island_config(window.config())?;
    Ok(LogicalSize {
        width: config.width,
        height: config.height,
    })
}

/// The island window as `tauri.conf.json` declares it.
fn island_config(config: &tauri::Config) -> anyhow::Result<&WindowConfig> {
    config
        .app
        .windows
        .iter()
        .find(|w| w.label == ISLAND_LABEL)
        .ok_or_else(|| anyhow!("window `{ISLAND_LABEL}` is not in the config"))
}

fn monitor_rect(monitor: &Monitor) -> Rect {
    Rect {
        origin: Point {
            x: monitor.position().x,
            y: monitor.position().y,
        },
        size: Size {
            width: monitor.size().width,
            height: monitor.size().height,
        },
    }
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

/// Quits Islet. The native taskbar is put back on the way out.
#[tauri::command]
pub fn quit(app: AppHandle) {
    tracing::info!("quitting at the user's request");
    app.exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_tauri_only_about_an_island_it_did_not_show() {
        assert!(
            needs_sync(false, true),
            "shown with ShowWindow after a fullscreen start"
        );
        assert!(!needs_sync(true, true), "shown through Tauri at startup");
        assert!(
            !needs_sync(false, false),
            "still hidden behind a fullscreen app"
        );
        assert!(!needs_sync(true, false));
    }
}
