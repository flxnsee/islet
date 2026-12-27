//! Light or dark for Islet's own windows, whatever Windows uses.
//!
//! A background of the user's own decides it, so what a theme draws for
//! dark mode also goes with a dark background.
//!
//! A window's theme is also its web view's preferred color scheme, so the
//! stylesheets, themes included, follow it with `prefers-color-scheme`.

use islet_core::background::{self, Background};
use islet_core::settings::{ColorMode, LookSettings};
use tauri::{AppHandle, Manager as _, Theme};

use crate::settings::Config;

/// The theme to ask Tauri for, or `None` to follow Windows.
pub fn window_theme(app: &AppHandle) -> Option<Theme> {
    theme_for(&app.state::<Config>().settings().look)
}

/// The theme `look` asks for, or `None` to follow Windows.
pub fn theme_for(look: &LookSettings) -> Option<Theme> {
    if let Background::Color(color) = look.background {
        return Some(if background::is_dark(color) {
            Theme::Dark
        } else {
            Theme::Light
        });
    }
    match look.mode {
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
        let theme = |mode| {
            theme_for(&LookSettings {
                mode,
                ..LookSettings::default()
            })
        };
        assert_eq!(theme(ColorMode::System), None);
        assert_eq!(theme(ColorMode::Light), Some(Theme::Light));
        assert_eq!(theme(ColorMode::Dark), Some(Theme::Dark));
    }

    #[test]
    fn a_chosen_background_overrules_the_mode() {
        let theme = |color: &str| {
            theme_for(&LookSettings {
                mode: ColorMode::Light,
                background: Background::Color(color.parse().expect("color")),
                ..LookSettings::default()
            })
        };
        assert_eq!(theme("#101418"), Some(Theme::Dark));
        assert_eq!(theme("#f4efe6"), Some(Theme::Light));
    }
}
