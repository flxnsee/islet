//! The theme the island wears: the one `theme.id` in `settings.json`
//! names, or else the one in season. Themes come with Islet, and from the
//! `themes` folder next to the settings.
//!
//! The UI tells which day it is, since it already follows the local
//! clock, and asks again when the date changes.

use std::collections::BTreeMap;
use std::fs;
use std::process::Command;

use islet_core::settings::ThemeSettings;
use islet_themes::library::{Library, Problem};
use islet_themes::manifest::{Activity, Particles, ReactionName, ThemeId};
use islet_themes::pack::ThemePack;
use islet_themes::schedule::MonthDay;
use islet_themes::scheduler::{self, SeasonalTheme, ThemeMode};
use serde::Serialize;
use tauri::{AppHandle, Manager as _, State};

use crate::settings::Config;

/// Name of the folder of theme packs, both in the app's config folder and
/// among its resources.
const THEMES_DIR: &str = "themes";

/// Where themes are found.
#[derive(Debug)]
pub struct Themes {
    library: Library,
}

impl Themes {
    /// Finds the themes that come with Islet, and makes the folder for the
    /// user's own, so it is there to put themes in.
    pub fn new(app: &AppHandle, config: &Config) -> Self {
        let mut folders = Vec::new();
        // The user's own come first, so they replace built-in ones.
        if let Some(dir) = &config.dir {
            let dir = dir.join(THEMES_DIR);
            if let Err(err) = fs::create_dir_all(&dir) {
                tracing::warn!(error = %err, path = %dir.display(), "failed to make the themes folder");
            }
            folders.push(dir);
        }
        match app.path().resource_dir() {
            Ok(dir) => folders.push(dir.join(THEMES_DIR)),
            Err(err) => tracing::warn!(error = %err, "failed to find the built-in themes"),
        }
        Self {
            library: Library::new(folders),
        }
    }

    /// The themes to wear on `today` with `settings`, the first one that
    /// can be loaded. None for the island's own look.
    fn chosen(&self, settings: &ThemeSettings, today: MonthDay) -> Vec<ThemeId> {
        let mode =
            ThemeMode::from_settings(settings.id.as_deref(), settings.auto).unwrap_or_else(|err| {
                tracing::warn!(
                    error = %err,
                    "the chosen theme is not valid, using the island's own look"
                );
                ThemeMode::Own
            });
        match mode {
            ThemeMode::Fixed(id) => vec![id],
            ThemeMode::Seasonal => self.in_season(today),
            ThemeMode::Own => Vec::new(),
        }
    }

    /// The themes in season on `today`, the one to wear first. Only
    /// manifests are read; a theme whose manifest cannot be read is logged
    /// and left out.
    fn in_season(&self, today: MonthDay) -> Vec<ThemeId> {
        let (manifests, problems) = self.library.manifests();
        log(&problems);
        let themes: Vec<SeasonalTheme> = manifests
            .iter()
            .filter_map(SeasonalTheme::from_manifest)
            .collect();
        let ids = scheduler::in_season(&themes, today);
        tracing::debug!(%today, themes = themes.len(), ?ids, "looked for the theme in season");
        ids.into_iter().cloned().collect()
    }

    /// Loads the theme to wear on `today` with `settings`, or `None` for
    /// the island's own look. A theme that cannot be loaded is logged and
    /// skipped, so a broken theme never breaks the island, nor keeps the
    /// next one in season from being worn.
    fn load(&self, settings: &ThemeSettings, today: MonthDay) -> Option<ThemePayload> {
        for id in self.chosen(settings, today) {
            let (pack, problems) = self.library.load(&id);
            log(&problems);
            if let Some(pack) = pack {
                tracing::info!(theme = %id, version = %pack.manifest.version, "loaded theme");
                return Some(ThemePayload::from(pack));
            }
            tracing::warn!(theme = %id, "no such theme can be loaded");
        }
        None
    }

    /// Every theme that can be worn, by name.
    fn list(&self) -> Vec<ThemeChoice> {
        let (manifests, problems) = self.library.manifests();
        log(&problems);
        let mut choices: Vec<ThemeChoice> = manifests
            .iter()
            .filter_map(|manifest| self.library.load(&manifest.id).0)
            .map(|pack| ThemeChoice {
                id: pack.manifest.id.into(),
                name: pack.manifest.name.into(),
                styles: pack.styles,
            })
            .collect();
        choices.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        choices
    }
}

/// Logs the themes that could not be read.
fn log(problems: &[Problem]) {
    for problem in problems {
        tracing::warn!(
            error = %error_chain(&problem.error),
            path = %problem.path.display(),
            "failed to read a theme"
        );
    }
}

/// `err` with every error that caused it, for the log.
fn error_chain(err: &dyn std::error::Error) -> String {
    let mut text = err.to_string();
    let mut source = err.source();
    while let Some(cause) = source {
        let cause_text = cause.to_string();
        // Some errors already repeat their cause in their own message.
        if !text.contains(&cause_text) {
            text.push_str(": ");
            text.push_str(&cause_text);
        }
        source = cause.source();
    }
    text
}

/// A theme as the UI applies it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemePayload {
    id: String,
    name: String,
    /// The stylesheet, with its files put in as `data:` URLs.
    styles: String,
    /// Each listed asset by its path in the pack, as a `data:` URL.
    assets: BTreeMap<String, String>,
    particles: Option<Particles>,
    reactions: BTreeMap<Activity, ReactionName>,
}

/// A theme to choose in the settings window, with the styles to draw a
/// small picture of it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeChoice {
    id: String,
    name: String,
    styles: String,
}

impl From<ThemePack> for ThemePayload {
    fn from(pack: ThemePack) -> Self {
        let manifest = pack.manifest;
        Self {
            id: manifest.id.into(),
            name: manifest.name.into(),
            styles: pack.styles,
            assets: pack
                .assets
                .into_iter()
                .map(|(path, url)| (path.into(), url))
                .collect(),
            particles: manifest.particles,
            reactions: manifest.reactions,
        }
    }
}

/// Returns the theme to wear on `today`, a local date written `MM-DD`, or
/// `null` for the island's own look. Runs off the main thread, since a
/// theme can hold a few megabytes of files.
#[tauri::command(async)]
pub fn theme_state(app: AppHandle, today: MonthDay) -> Option<ThemePayload> {
    let settings = app.state::<Config>().settings().theme;
    app.state::<Themes>().load(&settings, today)
}

/// Returns the themes to choose from. Runs off the main thread, since it
/// reads them all.
#[tauri::command(async)]
pub fn theme_list(app: AppHandle) -> Vec<ThemeChoice> {
    app.state::<Themes>().list()
}

/// Opens the folder for the user's own themes in File Explorer.
#[tauri::command(async)]
pub fn open_themes_folder(config: State<'_, Config>) -> Result<(), String> {
    let dir = config.dir.as_ref().ok_or("there is no config folder")?;
    Command::new("explorer.exe")
        .arg(dir.join(THEMES_DIR))
        .spawn()
        .map(drop)
        .map_err(|err| {
            tracing::warn!(error = %err, "failed to open the themes folder");
            err.to_string()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_theme_leaves_its_place_to_the_next_in_season() {
        let root = std::env::temp_dir().join(format!("islet-season-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let theme = |id: &str, from: &str, to: &str| {
            let dir = root.join(id);
            fs::create_dir_all(&dir).expect("dir");
            let manifest = format!(
                r#"{{ "id": "{id}", "name": "{id}", "version": "1.0.0", "styles": "style.css",
                     "schedule": {{ "from": "{from}", "to": "{to}" }} }}"#
            );
            fs::write(dir.join("theme.json"), manifest).expect("manifest");
            fs::write(dir.join("style.css"), "").expect("styles");
        };
        theme("winter", "12-01", "02-28");
        theme("christmas", "12-20", "12-26");
        let themes = Themes {
            library: Library::new(vec![root.clone()]),
        };
        let worn = |settings: &ThemeSettings| {
            let today = "12-24".parse().expect("day");
            themes.load(settings, today).map(|theme| theme.id)
        };
        let season = ThemeSettings {
            id: None,
            auto: true,
        };
        assert_eq!(worn(&season).as_deref(), Some("christmas"));

        // Its manifest is fine, but it cannot be loaded.
        fs::remove_file(root.join("christmas").join("style.css")).expect("remove");
        assert_eq!(worn(&season).as_deref(), Some("winter"));
        // One picked by hand is not replaced by another.
        let picked = ThemeSettings {
            id: Some("christmas".to_owned()),
            auto: true,
        };
        assert_eq!(worn(&picked), None);
        fs::remove_dir_all(&root).expect("clean up");
    }
}
