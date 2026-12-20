//! Light or dark for Islet's own windows, whatever Windows uses.
//!
//! A window's theme is also its web view's preferred color scheme, so the
//! stylesheets, themes included, follow it with `prefers-color-scheme`.

use islet_core::settings::ColorMode;
use tauri::{AppHandle, Manager as _, Theme};

use crate::settings::Config;

/// The theme to ask Tauri for, or `None` to follow Windows.
pub fn window_theme(app: &AppHandle) -> Option<Theme> {
    theme_for(app.state::<Config>().settings().look.mode)
}

fn theme_for(mode: ColorMode) -> Option<Theme> {
    match mode {
        ColorMode::System => None,
        ColorMode::Light => Some(Theme::Light),
        ColorMode::Dark => Some(Theme::Dark),
    }
}

/// Puts every window that is open in the colors the settings ask for.
pub fn refresh(app: &AppHandle) {
    let theme = window_theme(app);
    for (label, window) in app.webview_windows() {
        if let Err(err) = window.set_theme(theme) {
            tracing::warn!(error = %err, label, "failed to change between light and dark");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_chosen_mode_overrules_windows() {
        assert_eq!(theme_for(ColorMode::System), None);
        assert_eq!(theme_for(ColorMode::Light), Some(Theme::Light));
        assert_eq!(theme_for(ColorMode::Dark), Some(Theme::Dark));
    }
}
