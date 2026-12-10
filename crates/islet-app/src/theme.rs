//! The theme the island wears: the one `theme.id` in `settings.json`
//! names, or else the one in season. Themes come with Islet, and from the
//! `themes` folder next to the settings.
//!
//! The UI tells which day it is, since it already follows the local
//! clock, and asks again when the date changes.

use std::collections::BTreeMap;
use std::fs;

use islet_themes::library::{Library, Problem};
use islet_themes::manifest::{Activity, Particles, ReactionName, ThemeId};
use islet_themes::pack::ThemePack;
use islet_themes::schedule::MonthDay;
use islet_themes::scheduler::{self, SeasonalTheme, ThemeMode};
use serde::Serialize;
use tauri::{AppHandle, Manager as _};

use crate::settings::Config;

/// Name of the folder of theme packs, both in the app's config folder and
/// among its resources.
const THEMES_DIR: &str = "themes";

/// Where themes are found and how one is chosen.
#[derive(Debug)]
pub struct Themes {
    library: Library,
    mode: ThemeMode,
}

impl Themes {
    /// Reads the theme settings, finds the themes that come with Islet,
    /// and makes the folder for the user's own, so it is there to put
    /// themes in.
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
        let settings = &config.settings.theme;
        let mode =
            ThemeMode::from_settings(settings.id.as_deref(), settings.auto).unwrap_or_else(|err| {
                tracing::warn!(
                    error = %err,
                    "the chosen theme is not valid, using the island's own look"
                );
                ThemeMode::Own
            });
        Self {
            library: Library::new(folders),
            mode,
        }
    }

    /// The theme to wear on `today`, if any.
    fn chosen(&self, today: MonthDay) -> Option<ThemeId> {
        match &self.mode {
            ThemeMode::Fixed(id) => Some(id.clone()),
            ThemeMode::Seasonal => self.in_season(today),
            ThemeMode::Own => None,
        }
    }

    /// The theme in season on `today`. Only manifests are read; a theme
    /// whose manifest cannot be read is logged and left out.
    fn in_season(&self, today: MonthDay) -> Option<ThemeId> {
        let (manifests, problems) = self.library.manifests();
        log(&problems);
        let themes: Vec<SeasonalTheme> = manifests
            .iter()
            .filter_map(SeasonalTheme::from_manifest)
            .collect();
        let id = scheduler::in_season(&themes, today).cloned();
        tracing::debug!(%today, themes = themes.len(), theme = ?id, "looked for the theme in season");
        id
    }

    /// Loads the theme to wear on `today`, or `None` for the island's own
    /// look. A theme that cannot be loaded is logged and skipped, so a
    /// broken theme never breaks the island.
    fn load(&self, today: MonthDay) -> Option<ThemePayload> {
        let id = self.chosen(today)?;
        let (pack, problems) = self.library.load(&id);
        log(&problems);
        let Some(pack) = pack else {
            tracing::warn!(theme = %id, "no such theme can be loaded, using the island's own look");
            return None;
        };
        tracing::info!(theme = %id, version = %pack.manifest.version, "loaded theme");
        Some(ThemePayload::from(pack))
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
    app.state::<Themes>().load(today)
}
