//! Saying "Updated to" once, the first time a new version starts, with a
//! way to the release notes.
//!
//! At startup, before the settings are read (which writes them on a first
//! run), Islet compares the version that ran last with its own, and keeps
//! its own for next time. The island asks `whats_new` once when it loads.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::{Mutex, PoisonError};

use islet_core::whats_new::{SEEN_FILE, to_announce};
use tauri::{AppHandle, Manager as _, State};

/// Name of the settings file, whose presence says Islet ran before.
const SETTINGS_FILE: &str = "settings.json";

/// Where the release notes of a version are.
const RELEASES: &str = "https://github.com/flxnsee/islet/releases/tag/v";

/// The version to announce, until the island takes it.
#[derive(Debug, Default)]
pub struct WhatsNew {
    pending: Mutex<Option<String>>,
}

/// Decides whether to announce this version, and keeps it as the last
/// one that ran. Must run before the settings are loaded.
pub fn start(app: &AppHandle) {
    let dir = match app.path().app_config_dir() {
        Ok(dir) => dir,
        Err(err) => {
            tracing::warn!(error = %err, "no config folder: no word of what's new");
            return;
        }
    };
    let current = env!("CARGO_PKG_VERSION");
    let pending = check(&dir, current);
    if let Some(version) = &pending {
        tracing::info!(version, "first start of a new version");
    }
    *app.state::<WhatsNew>()
        .pending
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = pending;
}

/// Reads and replaces the last version in `dir`. Returns the version to
/// announce, if any.
fn check(dir: &Path, current: &str) -> Option<String> {
    let file = dir.join(SEEN_FILE);
    let seen = fs::read_to_string(&file).ok();
    let ran_before = dir.join(SETTINGS_FILE).exists();
    let announce = to_announce(seen.as_deref(), ran_before, current);
    if seen.as_deref().map(str::trim) != Some(current) {
        let written = fs::create_dir_all(dir).and_then(|()| fs::write(&file, current));
        if let Err(err) = written {
            tracing::warn!(error = %err, "failed to keep the version that ran");
        }
    }
    announce
}

/// The version to say "Updated to" for, once. Later calls get `None`.
#[tauri::command]
pub fn whats_new(state: State<'_, WhatsNew>) -> Option<String> {
    state
        .pending
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
}

/// Opens the release notes of `version` in the browser.
#[tauri::command]
pub fn open_release_notes(version: &str) -> Result<(), String> {
    // Only a version goes into the address, nothing that could change it.
    if !version
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
    {
        return Err("not a version".to_owned());
    }
    Command::new("explorer.exe")
        .arg(format!("{RELEASES}{version}"))
        .spawn()
        .map(drop)
        .map_err(|err| {
            tracing::warn!(error = %err, "failed to open the release notes");
            err.to_string()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh folder for one test, removed afterwards.
    struct TempDir(std::path::PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("islet-whats-new-{name}-{}", std::process::id()));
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
    fn announces_once_and_keeps_the_version() {
        let dir = TempDir::new("upgrade");
        fs::create_dir_all(&dir.0).unwrap_or_else(|err| panic!("{err}"));
        fs::write(dir.0.join(SETTINGS_FILE), "{}").unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(check(&dir.0, "0.3.0"), Some("0.3.0".to_owned()));
        assert_eq!(check(&dir.0, "0.3.0"), None);
        assert_eq!(
            fs::read_to_string(dir.0.join(SEEN_FILE)).unwrap_or_default(),
            "0.3.0"
        );
    }

    #[test]
    fn says_nothing_on_a_first_install() {
        let dir = TempDir::new("first");
        assert_eq!(check(&dir.0, "0.3.0"), None);
        assert!(dir.0.join(SEEN_FILE).exists());
    }

    #[test]
    fn opens_only_versions() {
        assert!(open_release_notes("0.3.0 & calc").is_err());
        assert!(open_release_notes("../x").is_err());
    }
}
