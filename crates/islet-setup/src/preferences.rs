//! Preferences belong to the person running Setup, even if someone else
//! supplies the administrator credentials for the machine-wide MSI.

use anyhow::{Context, Result};
use islet_core::{
    autostart::Autostart,
    settings::{Settings, SettingsStore},
    whats_new::SEEN_FILE,
};
use islet_windows::{autostart::StartupEntry, folder};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use windows::Win32::System::ApplicationInstallationAndServicing::{
    INSTALLSTATE_LOCAL, MsiLocateComponentW,
};
use windows::core::{HSTRING, PWSTR};

// Ask Windows for the installed component, never launch a path from the web view.
pub fn installed_exe() -> Option<PathBuf> {
    let component = HSTRING::from(option_env!("ISLET_COMPONENT")?);
    let mut buffer = [0u16; 1024];
    let mut size = buffer.len() as u32;
    // SAFETY: the GUID is null terminated and size includes space for the terminator.
    let state = unsafe {
        MsiLocateComponentW(
            &component,
            Some(PWSTR(buffer.as_mut_ptr())),
            Some(&mut size),
        )
    };
    if state != INSTALLSTATE_LOCAL {
        return None;
    }
    let path = PathBuf::from(String::from_utf16(buffer.get(..size as usize)?).ok()?);
    (path.is_absolute() && path.is_file() && path.ends_with("islet.exe")).then_some(path)
}

fn store() -> Option<SettingsStore> {
    Some(SettingsStore::new(
        folder::app_data()?
            .join(env!("APP_ID"))
            .join("settings.json"),
    ))
}

pub fn initial() -> Value {
    let saved = store()
        .and_then(|s| s.load().ok().flatten())
        .unwrap_or_default();
    let startup = StartupEntry::default().state().ok();
    let installed = installed_exe();
    let path = installed
        .as_deref()
        .and_then(Path::parent)
        .map(Path::to_owned)
        .unwrap_or_else(|| {
            PathBuf::from(
                std::env::var_os("ProgramFiles").unwrap_or_else(|| r"C:\Program Files".into()),
            )
            .join("Islet")
        });
    json!({
        "type":"init", "path":path, "bundled":cfg!(bundled), "upgrade":installed.is_some(),
        "hide":saved.taskbar.take_over, "startup":startup == Some(Autostart::On),
        "blocked":startup.is_none() || startup == Some(Autostart::Blocked)
    })
}

fn taskbar(store: &SettingsStore, hide: bool) -> Result<()> {
    use std::io::Write;

    let saved = store.load()?;
    let first = saved.is_none();
    let mut settings: Settings = saved.unwrap_or_default();
    if settings.taskbar.take_over != hide {
        settings.taskbar.take_over = hide;
        store.save(&settings)?;
        // Islet treats existing settings without a version as a legacy upgrade.
        // Seed the version only when setup just created the first settings file.
        if first
            && let Ok(mut file) = std::fs::File::create_new(store.path().with_file_name(SEEN_FILE))
        {
            file.write_all(env!("CARGO_PKG_VERSION").as_bytes())?;
        }
    }
    Ok(())
}

fn startup(exe: &Path, on: bool) -> Result<()> {
    let entry = StartupEntry::default();
    match entry.state()? {
        Autostart::Blocked => (),
        _ if on => {
            entry.turn_on(exe)?;
        }
        Autostart::On => {
            entry.turn_off()?;
        }
        _ => (),
    }
    Ok(())
}

pub fn apply(exe: Option<&Path>, hide: bool, start: bool) -> String {
    let mut note = String::new();
    if store()
        .context("no config folder")
        .and_then(|s| taskbar(&s, hide))
        .is_err()
    {
        note.push_str("Check the taskbar option in Islet Settings. ");
    }
    if let Some(exe) = exe {
        if startup(exe, start).is_err() {
            note.push_str("Check Start with Windows in Islet Settings.");
        }
    } else {
        note.push_str("Open Islet from the Start menu and check Start with Windows in Settings.");
    }
    note
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_install_does_not_trigger_an_upgrade_notice() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = SettingsStore::new(dir.path().join("settings.json"));
        taskbar(&store, false)?;
        let seen = std::fs::read_to_string(dir.path().join(SEEN_FILE))?;
        assert_eq!(
            islet_core::whats_new::to_announce(Some(&seen), true, env!("CARGO_PKG_VERSION")),
            None
        );
        Ok(())
    }

    #[test]
    fn changing_taskbar_preserves_other_settings() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = SettingsStore::new(dir.path().join("settings.json"));
        let mut settings = Settings::default();
        settings.show.media = false;
        store.save(&settings)?;
        taskbar(&store, false)?;
        assert!(!dir.path().join(SEEN_FILE).exists());
        settings.taskbar.take_over = false;
        assert_eq!(store.load()?, Some(settings));
        Ok(())
    }

    #[test]
    fn unreadable_settings_are_left_alone() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("settings.json");
        std::fs::write(&file, "{")?;
        assert!(taskbar(&SettingsStore::new(file.clone()), false).is_err());
        assert_eq!(std::fs::read_to_string(file)?, "{");
        Ok(())
    }
}
