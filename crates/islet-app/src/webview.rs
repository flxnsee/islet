//! Tells WebView2 whether anyone can see the island, so it can let go of
//! memory while no one can.
//!
//! The island hides behind fullscreen apps with `ShowWindow` on its own
//! handle (see `fullscreen.rs`), which WebView2 does not notice. Told that
//! it cannot be seen, it stops drawing, and with a low memory target it
//! gives back what it can until the island shows again.

use tauri::AppHandle;
use tauri::webview::PlatformWebview;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    ICoreWebView2_19,
};
use webview2_windows_core::Interface as _;

/// Tells the island's web view whether it can be seen, then calls `then`.
///
/// Both happen later on the event loop, which owns the web view, in the
/// order they were asked for. When the island is about to show, `then`
/// shows its window, so the web view draws again before anyone sees it.
///
/// Returns `false` if the web view could not be reached, and `then` will
/// not be called.
pub fn set_seen(app: &AppHandle, seen: bool, then: fn(&AppHandle)) -> bool {
    let window = match crate::window::island_window(app) {
        Ok(window) => window,
        Err(err) => {
            tracing::warn!(
                error = format!("{err:#}"),
                "failed to find the island's web view"
            );
            return false;
        }
    };
    let handle = app.clone();
    let queued = window.with_webview(move |webview| {
        apply(&webview, seen);
        then(&handle);
    });
    if let Err(err) = queued {
        tracing::warn!(error = %err, "failed to reach the island's web view");
        return false;
    }
    true
}

fn apply(webview: &PlatformWebview, seen: bool) {
    let controller = webview.controller();
    // SAFETY: a plain COM call on the live controller, on the event loop
    // thread that owns it.
    if let Err(err) = unsafe { controller.SetIsVisible(seen) } {
        tracing::warn!(error = %err, seen, "failed to tell the web view whether it is seen");
    }

    let level = if seen {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
    } else {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
    };
    // SAFETY: as above. `ICoreWebView2_19` is queried, not assumed.
    let set = unsafe { controller.CoreWebView2() }
        .and_then(|core| core.cast::<ICoreWebView2_19>())
        .and_then(|core| unsafe { core.SetMemoryUsageTargetLevel(level) });
    match set {
        Ok(()) => tracing::debug!(seen, "web view told whether it is seen"),
        // A WebView2 runtime older than version 114 has no memory target.
        Err(err) => tracing::debug!(error = %err, "failed to set the web view's memory target"),
    }
}
