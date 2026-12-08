//! User settings, read from `settings.json` in the app's config folder.

use std::path::Path;

use islet_core::settings::{Settings, SettingsStore};

/// Name of the settings file in the app's config folder.
const SETTINGS_FILE: &str = "settings.json";

/// Reads the settings in `dir`. Writes the defaults if there is no file
/// yet, so every setting can be found and changed there. A file that
/// cannot be read is left alone, and the defaults are used.
pub fn load(dir: &Path) -> Settings {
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
