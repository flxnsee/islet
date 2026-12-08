//! User settings, saved as `settings.json` in the app's config folder.
//!
//! Every field has a default, so a file that leaves something out, or
//! comes from an older or newer build, still reads. Unknown fields are
//! ignored.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::file;

/// Version of the settings file this build writes.
const FILE_VERSION: u32 = 1;

/// All user settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    version: u32,
    pub taskbar: TaskbarSettings,
    pub theme: ThemeSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: FILE_VERSION,
            taskbar: TaskbarSettings::default(),
            theme: ThemeSettings::default(),
        }
    }
}

/// How Islet treats the native taskbar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TaskbarSettings {
    /// Whether Islet auto-hides the native taskbar while it runs.
    pub take_over: bool,
}

impl Default for TaskbarSettings {
    fn default() -> Self {
        Self { take_over: true }
    }
}

/// How the island looks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ThemeSettings {
    /// The id of the theme to wear whatever the date, from the `themes`
    /// folder next to the settings, or `None` to let `auto` decide.
    pub id: Option<String>,
    /// Without a chosen theme, whether the island wears the theme in
    /// season. Off means the island's own look.
    pub auto: bool,
}

impl Default for ThemeSettings {
    fn default() -> Self {
        Self {
            id: None,
            auto: true,
        }
    }
}

impl Settings {
    /// The settings as the text of a settings file.
    ///
    /// # Errors
    ///
    /// Returns an error only if serialization itself is broken.
    pub fn to_json(&self) -> Result<String, SettingsError> {
        let file = Self {
            version: FILE_VERSION,
            ..self.clone()
        };
        serde_json::to_string_pretty(&file).map_err(SettingsError::Parse)
    }

    /// Reads the text of a settings file.
    ///
    /// # Errors
    ///
    /// Returns an error if the text is not a settings file.
    pub fn from_json(text: &str) -> Result<Self, SettingsError> {
        serde_json::from_str(file::strip_bom(text)).map_err(SettingsError::Parse)
    }
}

/// Errors from reading or writing settings.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("failed to read the settings file")]
    Read(#[source] io::Error),
    #[error("the settings file is not valid")]
    Parse(#[source] serde_json::Error),
    #[error("failed to write the settings file")]
    Write(#[source] io::Error),
}

/// Where settings are saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Reads the settings, or `None` if there is no settings file yet.
    ///
    /// # Errors
    ///
    /// Returns an error if the file exists but cannot be read or is not
    /// valid. The caller should use the defaults and leave the file alone,
    /// since the user may be in the middle of editing it.
    pub fn load(&self) -> Result<Option<Settings>, SettingsError> {
        file::read_optional(&self.path)
            .map_err(SettingsError::Read)?
            .map(|text| Settings::from_json(&text))
            .transpose()
    }

    /// Saves `settings`, replacing the file in one step.
    ///
    /// # Errors
    ///
    /// Returns an error if the folder or file cannot be written.
    pub fn save(&self, settings: &Settings) -> Result<(), SettingsError> {
        file::write_atomic(&self.path, &settings.to_json()?).map_err(SettingsError::Write)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// A folder of its own under the system temp folder, removed when
    /// dropped.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("islet-settings-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn takes_over_the_taskbar_by_default() {
        assert!(Settings::default().taskbar.take_over);
        assert!(Settings::from_json("{}").expect("empty").taskbar.take_over);
        assert!(
            Settings::from_json(r#"{ "taskbar": {} }"#)
                .expect("empty taskbar")
                .taskbar
                .take_over
        );
    }

    #[test]
    fn reads_the_takeover_switch() {
        let text =
            "\u{feff}{ \"version\": 1, \"taskbar\": { \"takeOver\": false }, \"future\": 2 }";
        assert!(!Settings::from_json(text).expect("parse").taskbar.take_over);
        assert!(Settings::from_json(r#"{ "taskbar": { "takeOver": "no" } }"#).is_err());
        assert!(Settings::from_json("{ broken").is_err());
    }

    #[test]
    fn reads_the_chosen_theme() {
        assert_eq!(Settings::default().theme.id, None);
        let text = r#"{ "theme": { "id": "winter" } }"#;
        let settings = Settings::from_json(text).expect("parse");
        assert_eq!(settings.theme.id.as_deref(), Some("winter"));
        assert!(settings.taskbar.take_over);
        let none = Settings::from_json(r#"{ "theme": { "id": null } }"#).expect("null");
        assert_eq!(none.theme.id, None);
    }

    #[test]
    fn follows_the_seasons_unless_turned_off() {
        assert!(Settings::default().theme.auto);
        // Files from before the setting existed follow the seasons too.
        let old = Settings::from_json(r#"{ "version": 1, "theme": { "id": null } }"#).expect("old");
        assert!(old.theme.auto);
        let off = Settings::from_json(r#"{ "theme": { "auto": false } }"#).expect("off");
        assert!(!off.theme.auto);
        assert_eq!(off.theme.id, None);
    }

    #[test]
    fn writes_every_setting() {
        let text = Settings::default().to_json().expect("json");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&text).expect("value"),
            serde_json::json!({
                "version": 1,
                "taskbar": { "takeOver": true },
                "theme": { "id": null, "auto": true }
            })
        );
    }

    #[test]
    fn store_saves_and_loads() {
        let dir = TempDir::new("store");
        let store = SettingsStore::new(dir.0.join("nested").join("settings.json"));
        assert_eq!(store.load().expect("no file yet"), None);
        let mut settings = Settings::default();
        settings.taskbar.take_over = false;
        store.save(&settings).expect("save");
        assert_eq!(store.load().expect("load"), Some(settings));
    }

    #[test]
    fn store_leaves_a_broken_file_alone() {
        let dir = TempDir::new("broken");
        fs::create_dir_all(&dir.0).expect("dir");
        let store = SettingsStore::new(dir.0.join("settings.json"));
        fs::write(store.path(), "{ broken").expect("write");
        assert!(matches!(store.load(), Err(SettingsError::Parse(_))));
        assert_eq!(
            fs::read_to_string(store.path()).expect("still there"),
            "{ broken"
        );
    }
}
