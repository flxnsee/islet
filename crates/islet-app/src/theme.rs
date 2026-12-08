//! The theme the island wears: the one `theme.id` in `settings.json`
//! names, or else the one in season, read from the `themes` folder next
//! to the settings.
//!
//! The UI tells which day it is, since it already follows the local
//! clock, and asks again when the date changes.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use islet_themes::manifest::{Activity, Particles, ReactionName, ThemeId};
use islet_themes::pack::{self, ThemePack};
use islet_themes::schedule::MonthDay;
use islet_themes::scheduler::{self, SeasonalTheme, ThemeMode};
use serde::Serialize;
use tauri::{AppHandle, Manager as _};

use crate::settings::Config;

/// Name of the folder of theme packs in the app's config folder.
const THEMES_DIR: &str = "themes";

/// Where themes are found and how one is chosen.
#[derive(Debug)]
pub struct Themes {
    /// The folder of theme packs, or `None` without a config folder.
    dir: Option<PathBuf>,
    mode: ThemeMode,
}

impl Themes {
    /// Reads the theme settings and makes the themes folder, so it is
    /// there to put themes in.
    pub fn new(config: &Config) -> Self {
        let dir = config.dir.as_ref().map(|dir| dir.join(THEMES_DIR));
        if let Some(dir) = &dir
            && let Err(err) = fs::create_dir_all(dir)
        {
            tracing::warn!(error = %err, path = %dir.display(), "failed to make the themes folder");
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
        Self { dir, mode }
    }

    /// The theme to wear on `today`, if any.
    fn chosen(&self, today: MonthDay) -> Option<ThemeId> {
        match &self.mode {
            ThemeMode::Fixed(id) => Some(id.clone()),
            ThemeMode::Seasonal => self.in_season(today),
            ThemeMode::Own => None,
        }
    }

    /// The installed theme in season on `today`. Only manifests are read;
    /// a theme whose manifest cannot be read is logged and left out.
    fn in_season(&self, today: MonthDay) -> Option<ThemeId> {
        let dir = self.dir.as_ref()?;
        let manifests = match pack::read_manifests(dir) {
            Ok(manifests) => manifests,
            Err(err) => {
                tracing::warn!(error = %err, path = %dir.display(), "failed to list the themes");
                return None;
            }
        };
        let themes: Vec<SeasonalTheme> = manifests
            .into_iter()
            .filter_map(|(path, manifest)| match manifest {
                Ok(manifest) => SeasonalTheme::from_manifest(&manifest),
                Err(err) => {
                    tracing::warn!(
                        error = %error_chain(&err),
                        path = %path.display(),
                        "skipping a theme that cannot be read"
                    );
                    None
                }
            })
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
        let dir = self.dir.as_ref()?.join(id.as_str());
        match ThemePack::load(&dir) {
            Ok(pack) => {
                tracing::info!(theme = %id, version = %pack.manifest.version, "loaded theme");
                Some(ThemePayload::from(pack))
            }
            Err(err) => {
                tracing::warn!(
                    error = %error_chain(&err),
                    path = %dir.display(),
                    "failed to load the theme, using the island's own look"
                );
                None
            }
        }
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
