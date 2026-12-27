//! User settings, kept in `settings.json` in the app's config folder and
//! changed in the settings window.
//!
//! A change is saved and takes effect right away, and every window hears
//! of it as the `settings-changed` event. A window calls
//! `settings_state` once when it loads, since events sent before it
//! listened are lost. Every change gets a higher revision, so the two can
//! be merged even when they arrive out of order.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use islet_core::settings::{Settings, SettingsChange, SettingsStore};
use islet_themes::scheduler::ThemeMode;
use serde::Serialize;
use tauri::{AppHandle, Emitter as _, Manager as _, State};

/// Name of the settings file in the app's config folder.
const SETTINGS_FILE: &str = "settings.json";

/// Name of the event that carries a [`SettingsPayload`] to the UI.
pub const SETTINGS_CHANGED: &str = "settings-changed";

/// What the UI receives about the settings.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPayload {
    /// Increases with every change; the UI ignores anything older than
    /// what it has.
    revision: u64,
    settings: Settings,
}

/// The app's config folder and the settings in it.
#[derive(Debug)]
pub struct Config {
    /// `%APPDATA%\app.islet.desktop`, or `data\config` in a portable
    /// copy (see `folders`), or `None` if the system has no
    /// place for it; the defaults are used then, and changes are lost
    /// when Islet quits.
    pub dir: Option<PathBuf>,
    current: Mutex<SettingsPayload>,
}

impl Config {
    /// Finds the config folder and reads the settings in it.
    pub fn load(app: &AppHandle) -> Self {
        match crate::folders::config(app) {
            Ok(dir) => Self::new(load(&dir), Some(dir)),
            Err(err) => {
                tracing::warn!(error = %err, "no config folder: using the default settings");
                Self::new(Settings::default(), None)
            }
        }
    }

    fn new(settings: Settings, dir: Option<PathBuf>) -> Self {
        Self {
            dir,
            current: Mutex::new(SettingsPayload {
                revision: 0,
                settings,
            }),
        }
    }

    /// The settings as they are now.
    pub fn settings(&self) -> Settings {
        self.lock().settings.clone()
    }

    /// Makes and saves `change`. Returns the settings from before it, and
    /// the payload announcing it.
    fn change(&self, change: SettingsChange) -> Result<(Settings, SettingsPayload), String> {
        // Held while saving, so two changes cannot overwrite each other.
        let mut current = self.lock();
        let after = match &self.dir {
            Some(dir) => store(dir)
                .change(&current.settings, change)
                .map_err(|err| err.to_string())?,
            None => {
                let mut settings = current.settings.clone();
                settings.apply(change);
                settings
            }
        };
        let before = std::mem::replace(&mut current.settings, after);
        current.revision += 1;
        Ok((before, current.clone()))
    }

    fn lock(&self) -> MutexGuard<'_, SettingsPayload> {
        // Only whole values are ever stored, so a panic elsewhere cannot
        // leave this half written.
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn store(dir: &Path) -> SettingsStore {
    SettingsStore::new(dir.join(SETTINGS_FILE))
}

/// Reads the settings in `dir`. Writes the defaults if there is no file
/// yet, so every setting can be found and changed there. A file that
/// cannot be read is left alone, and the defaults are used.
fn load(dir: &Path) -> Settings {
    let store = store(dir);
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

/// Returns the settings as they are now.
#[tauri::command]
pub fn settings_state(config: State<'_, Config>) -> SettingsPayload {
    config.lock().clone()
}

/// Makes `change`, saves it and puts it into effect. Runs off the main
/// thread, since it writes a file.
#[tauri::command(async)]
pub fn change_settings(app: AppHandle, change: SettingsChange) -> Result<(), String> {
    if let SettingsChange::Theme { id, auto } = &change {
        ThemeMode::from_settings(id.as_deref(), *auto).map_err(|err| err.to_string())?;
    }
    let (before, payload) = app
        .state::<Config>()
        .change(change)
        .inspect_err(|err| tracing::warn!(error = %err, "failed to change the settings"))?;
    take_effect(&app, &before, &payload.settings);
    if let Err(err) = app.emit(SETTINGS_CHANGED, payload) {
        tracing::warn!(error = %err, "failed to send the settings to the ui");
    }
    Ok(())
}

/// Follows what changed from `before` to `after`. The UI follows the rest
/// by itself.
fn take_effect(app: &AppHandle, before: &Settings, after: &Settings) {
    if before.taskbar != after.taskbar {
        crate::taskbar::refresh(app);
        crate::tray::refresh(app);
    }
    if before.launcher != after.launcher {
        crate::shortcut::refresh(app);
    }
    if before.show.hidden_icons != after.show.hidden_icons {
        crate::tray_icons::refresh(app);
    }
    if before.island.place != after.island.place
        || before.island.edge != after.island.edge
        || before.island.dock != after.island.dock
        || before.taskbar != after.taskbar
    {
        crate::window::schedule_place(app);
    }
    if before.look.size != after.look.size {
        crate::window::schedule_resize(app);
    }
    if before.island.hide_in_fullscreen != after.island.hide_in_fullscreen {
        crate::fullscreen::refresh(app);
    }
    if before.lyrics != after.lyrics {
        crate::lyrics::refresh(app);
    }
    if crate::look::theme_for(&before.look) != crate::look::theme_for(&after.look) {
        crate::look::refresh(app);
    }
    if before.focus != after.focus {
        crate::timer::refresh(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_raise_the_revision_and_return_the_settings_before() {
        let config = Config::new(Settings::default(), None);
        let (before, payload) = config
            .change(SettingsChange::TakeOver { on: false })
            .unwrap_or_else(|err| panic!("{err}"));
        assert!(before.taskbar.take_over);
        assert!(!payload.settings.taskbar.take_over);
        assert_eq!(payload.revision, 1);
        assert_eq!(config.settings(), payload.settings);
    }
}
