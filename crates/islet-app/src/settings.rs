//! User settings, read from `settings.json` in the app's config folder.

use std::path::{Path, PathBuf};

use islet_core::settings::{Settings, SettingsStore};
use tauri::{AppHandle, Manager as _};

/// Name of the settings file in the app's config folder.
const SETTINGS_FILE: &str = "settings.json";

/// The app's config folder and the settings read from it at startup.
#[derive(Debug, Clone)]
pub struct Config {
    /// `%APPDATA%\app.islet.desktop`, or `None` if the system has no
    /// place for it; the defaults are used then.
    pub dir: Option<PathBuf>,
    pub settings: Settings,
}

impl Config {
    /// Finds the config folder and reads the settings in it.
    pub fn load(app: &AppHandle) -> Self {
        match app.path().app_config_dir() {
            Ok(dir) => Self {
                settings: load(&dir),
                dir: Some(dir),
            },
            Err(err) => {
                tracing::warn!(error = %err, "no config folder: using the default settings");
                Self {
                    dir: None,
                    settings: Settings::default(),
                }
            }
        }
    }
}

/// Reads the settings in `dir`. Writes the defaults if there is no file
/// yet, so every setting can be found and changed there. A file that
/// cannot be read is left alone, and the defaults are used.
fn load(dir: &Path) -> Settings {
    let store = SettingsStore::new(dir.join(SETTINGS_FILE));
    match store.load() {
        Ok(Some(settings)) => settings,
        Ok(None) => {
            let settings = Settings::default();
            if let Err(err) = store.save(&settings) {
                tracing::warn!(error = %err, "failed to write the default settings");
            }
            settings
        }
        Err(err) => {
            tracing::warn!(
                error = %err,
                path = %store.path().display(),
                "settings are not valid, using the defaults"
            );
            Settings::default()
        }
    }
}
