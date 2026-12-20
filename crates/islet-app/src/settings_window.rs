//! The settings window. It is made when it opens and destroyed when it
//! closes, so it costs nothing the rest of the time.

use anyhow::Context as _;
use tauri::{
    AppHandle, LogicalSize, Manager as _, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

/// Label of the settings window, as in `capabilities/settings.json`.
const SETTINGS_LABEL: &str = "settings";

/// The window's page.
const SETTINGS_PAGE: &str = "settings.html";

/// The window's width in logical pixels: `.window` in `settings.css`.
const WIDTH: f64 = 432.0;

/// The window's height until its page reports how tall it is.
const FIRST_HEIGHT: f64 = 700.0;

/// Opens the settings window, or brings it to the front.
///
/// Asynchronous on purpose: making a window inside a synchronous command
/// would block the event loop the new window waits for.
#[tauri::command]
pub async fn open_settings(app: AppHandle) -> Result<(), String> {
    open(&app).map_err(|err| {
        tracing::warn!(error = format!("{err:#}"), "failed to open the settings");
        format!("{err:#}")
    })
}

fn open(app: &AppHandle) -> anyhow::Result<()> {
    if let Some(window) = app.get_webview_window(SETTINGS_LABEL) {
        return window
            .set_focus()
            .context("failed to bring the settings to the front");
    }
    // It stays hidden until its page calls `fit_settings`.
    let mut builder =
        WebviewWindowBuilder::new(app, SETTINGS_LABEL, WebviewUrl::App(SETTINGS_PAGE.into()))
            .title("Islet settings")
            .inner_size(WIDTH, FIRST_HEIGHT)
            .theme(crate::look::window_theme(app))
            .visible(false)
            .transparent(true)
            .decorations(false)
            .shadow(false)
            .resizable(false)
            .maximizable(false)
            .minimizable(false);
    // The island's, so both share one browser process.
    if let Some(dir) = crate::folders::webview() {
        builder = builder.data_directory(dir);
    }
    let window = builder
        .build()
        .context("failed to make the settings window")?;
    keep_frame_unpainted(app, &window);
    Ok(())
}

/// Keeps Windows from painting a title bar into the margin around the
/// sheet. The window procedure can only be subclassed from the event loop.
fn keep_frame_unpainted(app: &AppHandle, window: &WebviewWindow) {
    let window = window.clone();
    let scheduled = app.run_on_main_thread(move || {
        let kept = crate::window::own_window(&window)
            .and_then(|own| own.keep_frame_unpainted().map_err(anyhow::Error::from));
        if let Err(err) = kept {
            tracing::warn!(
                error = format!("{err:#}"),
                "a title bar may show around the settings"
            );
        }
    });
    if let Err(err) = scheduled {
        tracing::warn!(error = %err, "a title bar may show around the settings");
    }
}

/// Makes the settings window `height` logical pixels tall, or as tall as
/// the screen has room for, and shows it if it is still hidden.
#[tauri::command]
pub fn fit_settings(window: WebviewWindow, height: f64) -> Result<(), String> {
    fit(&window, height).map_err(|err| {
        tracing::warn!(error = format!("{err:#}"), "failed to show the settings");
        format!("{err:#}")
    })
}

fn fit(window: &WebviewWindow, height: f64) -> anyhow::Result<()> {
    anyhow::ensure!(
        window.label() == SETTINGS_LABEL,
        "only the settings window can be fitted"
    );
    anyhow::ensure!(
        height.is_finite() && height > 0.0,
        "{height} is not a height"
    );
    let height = match window
        .current_monitor()
        .context("failed to query the settings' monitor")?
    {
        Some(monitor) => {
            height.min(f64::from(monitor.work_area().size.height) / monitor.scale_factor())
        }
        None => height,
    };
    window
        .set_size(LogicalSize::new(WIDTH, height))
        .context("failed to resize the settings")?;
    if window
        .is_visible()
        .context("failed to look at the settings")?
    {
        return Ok(());
    }
    window.center().context("failed to center the settings")?;
    window.show().context("failed to show the settings")?;
    window.set_focus().context("failed to focus the settings")
}
