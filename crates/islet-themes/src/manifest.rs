//! The `theme.json` manifest at the root of every theme pack.
//!
//! ```json
//! {
//!   "id": "winter",
//!   "name": "Winter",
//!   "version": "1.0.0",
//!   "schedule": { "from": "12-01", "to": "01-06" },
//!   "styles": "style.css",
//!   "particles": { "type": "snow", "density": 0.4 },
//!   "assets": ["assets/lights.json"],
//!   "reactions": { "mediaPlaying": "lights-twinkle" }
//! }
//! ```
//!
//! Only `id`, `name` and `version` are required. Fields this build does
//! not know are ignored, but a known field with a value it cannot use is
//! an error, so a typo in a theme shows up instead of being skipped.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::schedule::Schedule;

/// Longest theme id.
const MAX_ID_LEN: usize = 32;

/// Longest theme name, in characters.
const MAX_NAME_LEN: usize = 48;

/// Longest path inside a pack.
const MAX_PATH_LEN: usize = 128;

/// Longest reaction name.
const MAX_REACTION_LEN: usize = 32;

/// Most assets a theme may list.
pub const MAX_ASSETS: usize = 32;

/// Most colours particles may have in each mode.
pub const MAX_COLORS: usize = 8;

/// A theme's id, which is also the name of its folder: lowercase letters,
/// digits and single hyphens, starting with a letter, like `winter` or
/// `cherry-blossom`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ThemeId(String);

impl ThemeId {
    /// Reads a theme id.
    ///
    /// # Errors
    ///
    /// Returns an error if `text` is not a valid id.
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        let valid = (1..=MAX_ID_LEN).contains(&text.len())
            && text.starts_with(|c: char| c.is_ascii_lowercase())
            && !text.ends_with('-')
            && !text.contains("--")
            && text
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if valid {
            Ok(Self(text.to_owned()))
        } else {
            Err(ManifestError::Id(text.to_owned()))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ThemeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for ThemeId {
    type Error = ManifestError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(&text)
    }
}

impl From<ThemeId> for String {
    fn from(id: ThemeId) -> Self {
        id.0
    }
}

/// The name a theme is shown by: not blank, at most 48 characters, on
/// one line. Spaces around it are trimmed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ThemeName(String);

impl ThemeName {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ThemeName {
    type Error = ManifestError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let name = text.trim();
        let valid = !name.is_empty()
            && name.chars().count() <= MAX_NAME_LEN
            && !name.chars().any(char::is_control);
        if valid {
            Ok(Self(name.to_owned()))
        } else {
            Err(ManifestError::Name(text))
        }
    }
}

impl From<ThemeName> for String {
    fn from(name: ThemeName) -> Self {
        name.0
    }
}

/// A theme's own version, `major.minor.patch` like `1.0.0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl TryFrom<String> for Version {
    type Error = ManifestError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let number = |part: &str| {
            let plain = !part.is_empty()
                && part.bytes().all(|b| b.is_ascii_digit())
                && (part == "0" || !part.starts_with('0'));
            plain.then(|| part.parse::<u32>().ok()).flatten()
        };
        let mut parts = text.split('.').map(number);
        match (parts.next(), parts.next(), parts.next(), parts.next()) {
            (Some(Some(major)), Some(Some(minor)), Some(Some(patch)), None) => Ok(Self {
                major,
                minor,
                patch,
            }),
            _ => Err(ManifestError::Version(text)),
        }
    }
}

impl From<Version> for String {
    fn from(version: Version) -> Self {
        version.to_string()
    }
}

/// A file inside a theme pack, relative to the pack's folder, with `/`
/// between folders, like `assets/lights.json`. Names use letters, digits,
/// `.`, `_` and `-`, and never start with a dot, so a path can never
/// leave the pack.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PackPath(String);

impl PackPath {
    /// Reads a path inside a pack.
    ///
    /// # Errors
    ///
    /// Returns an error if `text` is not a valid path inside a pack.
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        let valid_segment = |segment: &str| {
            !segment.is_empty()
                && !segment.starts_with('.')
                && segment
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        };
        if text.len() <= MAX_PATH_LEN && text.split('/').all(valid_segment) {
            Ok(Self(text.to_owned()))
        } else {
            Err(ManifestError::Path(text.to_owned()))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The folders and the file name, in order.
    pub fn segments(&self) -> impl Iterator<Item = &str> {
        self.0.split('/')
    }

    /// The file's extension in lowercase, without the dot.
    #[must_use]
    pub fn extension(&self) -> Option<String> {
        let name = self.segments().last()?;
        let (_, extension) = name.rsplit_once('.')?;
        Some(extension.to_ascii_lowercase())
    }
}

impl fmt::Display for PackPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for PackPath {
    type Error = ManifestError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(&text)
    }
}

impl From<PackPath> for String {
    fn from(path: PackPath) -> Self {
        path.0
    }
}

/// The kinds of particles the island can draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ParticleKind {
    Snow,
    Confetti,
    Petals,
    Leaves,
    Embers,
}

/// How many particles to draw, from 0 (none) to 1 (as many as the island
/// draws).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "f64", into = "f64")]
pub struct Density(f64);

impl Density {
    #[must_use]
    pub fn get(self) -> f64 {
        self.0
    }
}

impl TryFrom<f64> for Density {
    type Error = ManifestError;

    fn try_from(value: f64) -> Result<Self, Self::Error> {
        if (0.0..=1.0).contains(&value) {
            Ok(Self(value))
        } else {
            Err(ManifestError::Density(value))
        }
    }
}

impl From<Density> for f64 {
    fn from(density: Density) -> Self {
        density.0
    }
}

/// A colour written `#rrggbb`, like `#ffd700`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Color(String);

impl Color {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Color {
    type Error = ManifestError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let valid = text.strip_prefix('#').is_some_and(|digits| {
            digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit())
        });
        if valid {
            Ok(Self(text))
        } else {
            Err(ManifestError::Color(text))
        }
    }
}

impl From<Color> for String {
    fn from(color: Color) -> Self {
        color.0
    }
}

/// The colours of a theme's particles on a light and on a dark line.
///
/// A particle keeps its place in the list when the mode changes, so there
/// are as many dark colours as light ones.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParticleColors {
    pub light: Vec<Color>,
    pub dark: Vec<Color>,
}

impl ParticleColors {
    fn check(&self) -> Result<(), ManifestError> {
        let (light, dark) = (self.light.len(), self.dark.len());
        for count in [light, dark] {
            if !(1..=MAX_COLORS).contains(&count) {
                return Err(ManifestError::ColorCount(count));
            }
        }
        if light != dark {
            return Err(ManifestError::UnevenColors { light, dark });
        }
        Ok(())
    }
}

/// The particles a theme draws over the island.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Particles {
    #[serde(rename = "type")]
    pub kind: ParticleKind,
    pub density: Density,
    /// Colours to use instead of the kind's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colors: Option<ParticleColors>,
}

/// What is happening on the island that a theme can react to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Activity {
    /// Media is playing.
    MediaPlaying,
    /// A timer is counting, not paused.
    TimerRunning,
    /// The battery is charging.
    Charging,
}

/// The name a theme's stylesheet uses for a reaction: lowercase letters,
/// digits and hyphens, starting with a letter, like `lights-twinkle`.
/// While its activity goes on, the page's root element lists it in its
/// `data-reactions` attribute.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ReactionName(String);

impl ReactionName {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ReactionName {
    type Error = ManifestError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let valid = (1..=MAX_REACTION_LEN).contains(&text.len())
            && text.starts_with(|c: char| c.is_ascii_lowercase())
            && text
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if valid {
            Ok(Self(text))
        } else {
            Err(ManifestError::Reaction(text))
        }
    }
}

impl From<ReactionName> for String {
    fn from(name: ReactionName) -> Self {
        name.0
    }
}

/// A theme's `theme.json`, checked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub id: ThemeId,
    pub name: ThemeName,
    pub version: Version,
    /// When the theme is in season. A theme without one is only used
    /// when picked by hand.
    #[serde(default)]
    pub schedule: Option<Schedule>,
    /// The theme's stylesheet, applied over the island's own.
    #[serde(default)]
    pub styles: Option<PackPath>,
    #[serde(default)]
    pub particles: Option<Particles>,
    /// Files the theme uses besides the stylesheet, such as animations.
    /// Images the stylesheet points to need not be listed.
    #[serde(default)]
    pub assets: Vec<PackPath>,
    #[serde(default)]
    pub reactions: BTreeMap<Activity, ReactionName>,
}

impl Manifest {
    /// Reads and checks the text of a `theme.json`.
    ///
    /// # Errors
    ///
    /// Returns an error if the text is not JSON, a field is missing or
    /// has a value that cannot be used, the stylesheet is not a `.css`
    /// file, the assets are listed twice or are too many, or the particles
    /// have too few, too many or uneven colours.
    pub fn from_json(text: &str) -> Result<Self, ManifestError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let manifest: Self = serde_json::from_str(text).map_err(ManifestError::Parse)?;
        manifest.check()?;
        Ok(manifest)
    }

    fn check(&self) -> Result<(), ManifestError> {
        if let Some(styles) = &self.styles
            && styles.extension().as_deref() != Some("css")
        {
            return Err(ManifestError::Styles(styles.clone()));
        }
        if let Some(colors) = self.particles.as_ref().and_then(|p| p.colors.as_ref()) {
            colors.check()?;
        }
        if self.assets.len() > MAX_ASSETS {
            return Err(ManifestError::TooManyAssets(self.assets.len()));
        }
        let mut seen = BTreeSet::new();
        for asset in &self.assets {
            if !seen.insert(asset) {
                return Err(ManifestError::DuplicateAsset(asset.clone()));
            }
        }
        Ok(())
    }
}

/// What is wrong with a `theme.json`.
#[derive(Debug, thiserror::Error)]
pub enum ManifestError {
    #[error("`theme.json` is not valid: {0}")]
    Parse(#[source] serde_json::Error),
    #[error(
        "`{0}` is not a theme id: use lowercase letters, digits and single hyphens, \
         starting with a letter, at most {MAX_ID_LEN} characters"
    )]
    Id(String),
    #[error(
        "`{0}` is not a theme name: it must not be blank or longer than {MAX_NAME_LEN} characters"
    )]
    Name(String),
    #[error("`{0}` is not a version: write it as major.minor.patch, like 1.0.0")]
    Version(String),
    #[error(
        "`{0}` is not a path inside the theme: use names of letters, digits, `.`, `_` and `-`, \
         joined by `/`"
    )]
    Path(String),
    #[error("particle density {0} is not between 0 and 1")]
    Density(f64),
    #[error("`{0}` is not a colour: write it as #rrggbb, like #ffd700")]
    Color(String),
    #[error("particles have {0} colours in one mode, but need 1 to {MAX_COLORS}")]
    ColorCount(usize),
    #[error("particles have {light} light colours but {dark} dark ones: list as many of each")]
    UnevenColors { light: usize, dark: usize },
    #[error(
        "`{0}` is not a reaction name: use lowercase letters, digits and hyphens, \
         starting with a letter, at most {MAX_REACTION_LEN} characters"
    )]
    Reaction(String),
    #[error("the styles `{0}` are not a `.css` file")]
    Styles(PackPath),
    #[error("{0} assets are listed, but a theme may list at most {MAX_ASSETS}")]
    TooManyAssets(usize),
    #[error("the asset `{0}` is listed twice")]
    DuplicateAsset(PackPath),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schedule::MonthDay;

    const WINTER: &str = r#"{
        "id": "winter",
        "name": "Winter",
        "version": "1.0.0",
        "schedule": { "from": "12-01", "to": "01-06" },
        "styles": "style.css",
        "particles": { "type": "snow", "density": 0.4 },
        "assets": ["assets/lights.json"],
        "reactions": { "mediaPlaying": "lights-twinkle" }
    }"#;

    /// The error from reading the winter manifest with `field` set to
    /// `value`.
    fn error_with(field: &str, value: serde_json::Value) -> ManifestError {
        let mut json: serde_json::Value = serde_json::from_str(WINTER).expect("json");
        json[field] = value;
        Manifest::from_json(&json.to_string()).expect_err("should not read")
    }

    #[test]
    fn reads_a_full_manifest() {
        let manifest = Manifest::from_json(WINTER).expect("manifest");
        assert_eq!(manifest.id.as_str(), "winter");
        assert_eq!(manifest.name.as_str(), "Winter");
        assert_eq!(manifest.version.to_string(), "1.0.0");
        let schedule = manifest.schedule.expect("schedule");
        assert_eq!(schedule.from, MonthDay::new(12, 1).expect("day"));
        assert_eq!(schedule.to, MonthDay::new(1, 6).expect("day"));
        assert_eq!(
            manifest.styles.as_ref().map(PackPath::as_str),
            Some("style.css")
        );
        let particles = manifest.particles.expect("particles");
        assert_eq!(particles.kind, ParticleKind::Snow);
        assert!((particles.density.get() - 0.4).abs() < f64::EPSILON);
        assert_eq!(manifest.assets[0].as_str(), "assets/lights.json");
        assert_eq!(
            manifest.reactions[&Activity::MediaPlaying].as_str(),
            "lights-twinkle"
        );
    }

    #[test]
    fn needs_only_an_id_a_name_and_a_version() {
        let manifest =
            Manifest::from_json("\u{feff}{ \"id\": \"plain\", \"name\": \" Plain \", \"version\": \"0.1.0\", \"future\": true }")
                .expect("manifest");
        assert_eq!(manifest.name.as_str(), "Plain");
        assert_eq!(manifest.schedule, None);
        assert_eq!(manifest.styles, None);
        assert_eq!(manifest.particles, None);
        assert!(manifest.assets.is_empty());
        assert!(manifest.reactions.is_empty());
        for missing in ["id", "name", "version"] {
            let mut json: serde_json::Value = serde_json::from_str(WINTER).expect("json");
            json.as_object_mut().expect("object").remove(missing);
            assert!(Manifest::from_json(&json.to_string()).is_err(), "{missing}");
        }
        assert!(matches!(
            Manifest::from_json("{ broken"),
            Err(ManifestError::Parse(_))
        ));
    }

    #[test]
    fn checks_the_id() {
        for good in ["a", "winter", "cherry-blossom", "y2k", &"a".repeat(32)] {
            assert!(ThemeId::parse(good).is_ok(), "{good:?}");
        }
        for bad in [
            "",
            "Winter",
            "2k",
            "-winter",
            "winter-",
            "cherry--blossom",
            "cherry_blossom",
            "../evil",
            "a b",
            "é",
            &"a".repeat(33),
        ] {
            assert!(ThemeId::parse(bad).is_err(), "{bad:?}");
        }
        assert!(matches!(
            error_with("id", "Winter".into()),
            ManifestError::Parse(_)
        ));
    }

    #[test]
    fn checks_the_name_and_version() {
        error_with("name", "   ".into());
        error_with("name", "a\nb".into());
        error_with("name", "x".repeat(49).into());
        assert!(Manifest::from_json(&WINTER.replace("\"Winter\"", "\"Hiver ❄ Noël\"")).is_ok());
        for bad in [
            "1.0",
            "1.0.0.0",
            "1.0.x",
            "01.0.0",
            "1.0.0-beta",
            "",
            "v1.0.0",
        ] {
            error_with("version", bad.into());
        }
        assert!(Manifest::from_json(&WINTER.replace("1.0.0", "10.20.300")).is_ok());
    }

    #[test]
    fn checks_paths_stay_inside_the_pack() {
        for good in [
            "style.css",
            "css/style.css",
            "assets/lights-2_x.json",
            "a/b/c.png",
        ] {
            assert!(PackPath::parse(good).is_ok(), "{good:?}");
        }
        for bad in [
            "",
            "/style.css",
            "style.css/",
            "../style.css",
            "a/../b.css",
            "./style.css",
            ".hidden",
            "a//b.css",
            "a\\b.css",
            "C:/style.css",
            "c:style.css",
            "a b.css",
            "%2e%2e/x.css",
            &"a".repeat(129),
        ] {
            assert!(PackPath::parse(bad).is_err(), "{bad:?}");
        }
        assert_eq!(
            PackPath::parse("assets/Lights.JSON")
                .expect("path")
                .extension()
                .as_deref(),
            Some("json")
        );
        assert_eq!(
            PackPath::parse("assets/README").expect("path").extension(),
            None
        );
    }

    #[test]
    fn checks_the_styles_and_assets() {
        assert!(matches!(
            error_with("styles", "style.scss".into()),
            ManifestError::Styles(_)
        ));
        assert!(matches!(
            error_with("styles", "../style.css".into()),
            ManifestError::Parse(_)
        ));
        assert!(matches!(
            error_with("assets", serde_json::json!(["a.png", "b.png", "a.png"])),
            ManifestError::DuplicateAsset(_)
        ));
        let many: Vec<String> = (0..=MAX_ASSETS).map(|n| format!("a{n}.png")).collect();
        assert!(matches!(
            error_with("assets", serde_json::json!(many)),
            ManifestError::TooManyAssets(33)
        ));
    }

    #[test]
    fn checks_particles_and_reactions() {
        for kind in ["snow", "confetti", "petals", "leaves", "embers"] {
            let json = serde_json::json!({ "type": kind, "density": 1.0 });
            assert!(serde_json::from_value::<Particles>(json).is_ok(), "{kind}");
        }
        error_with(
            "particles",
            serde_json::json!({ "type": "rain", "density": 0.5 }),
        );
        error_with(
            "particles",
            serde_json::json!({ "type": "snow", "density": 1.5 }),
        );
        error_with(
            "particles",
            serde_json::json!({ "type": "snow", "density": -0.1 }),
        );
        error_with("particles", serde_json::json!({ "type": "snow" }));
        error_with("reactions", serde_json::json!({ "mediaPlaying": "Lights" }));
        error_with("reactions", serde_json::json!({ "mediaPlaying": "a b" }));
        error_with("reactions", serde_json::json!({ "raining": "drops" }));
        let reactions = serde_json::json!({
            "mediaPlaying": "twinkle",
            "timerRunning": "tick",
            "charging": "glow"
        });
        let mut json: serde_json::Value = serde_json::from_str(WINTER).expect("json");
        json["reactions"] = reactions;
        let manifest = Manifest::from_json(&json.to_string()).expect("manifest");
        assert_eq!(manifest.reactions.len(), 3);
    }

    /// Particles with these colours.
    fn colored(light: &[&str], dark: &[&str]) -> serde_json::Value {
        serde_json::json!({
            "type": "confetti",
            "density": 0.4,
            "colors": { "light": light, "dark": dark }
        })
    }

    #[test]
    fn reads_particle_colors() {
        let mut json: serde_json::Value = serde_json::from_str(WINTER).expect("json");
        json["particles"] = colored(&["#0057b7", "#FFD700"], &["#4d9bff", "#ffe14d"]);
        let manifest = Manifest::from_json(&json.to_string()).expect("manifest");
        let again =
            Manifest::from_json(&serde_json::to_string(&manifest).expect("json")).expect("again");
        assert_eq!(manifest, again);
        let colors = manifest
            .particles
            .and_then(|particles| particles.colors)
            .expect("colors");
        let texts = |list: &[Color]| {
            list.iter()
                .map(|c| c.as_str().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(texts(&colors.light), ["#0057b7", "#FFD700"]);
        assert_eq!(texts(&colors.dark), ["#4d9bff", "#ffe14d"]);

        json["particles"] = colored(&["#0057b7"; MAX_COLORS], &["#4d9bff"; MAX_COLORS]);
        assert!(Manifest::from_json(&json.to_string()).is_ok());
    }

    #[test]
    fn leaves_out_particle_colors_a_theme_does_not_set() {
        let manifest = Manifest::from_json(WINTER).expect("manifest");
        let particles = manifest.particles.expect("particles");
        assert_eq!(particles.colors, None);
        let json = serde_json::to_value(&particles).expect("json");
        assert_eq!(json, serde_json::json!({ "type": "snow", "density": 0.4 }));
    }

    #[test]
    fn checks_particle_colors() {
        for bad in [
            "",
            "#",
            "0057b7",
            "#05b",
            "#0057b",
            "#0057b7ff",
            "#0057bg",
            "#é57b7",
            " #0057b7",
            "blue",
            "rgb(0, 87, 183)",
        ] {
            let error = error_with("particles", colored(&["#0057b7", bad], &["#4d9bff"; 2]));
            assert!(
                error.to_string().contains("is not a colour"),
                "{bad:?}: {error}"
            );
        }
        assert!(matches!(
            error_with("particles", colored(&[], &[])),
            ManifestError::ColorCount(0)
        ));
        assert!(matches!(
            error_with("particles", colored(&["#0057b7"; 9], &["#4d9bff"; 9])),
            ManifestError::ColorCount(9)
        ));
        assert!(matches!(
            error_with("particles", colored(&["#0057b7"; 2], &["#4d9bff"])),
            ManifestError::UnevenColors { light: 2, dark: 1 }
        ));
        for colors in [
            serde_json::json!({ "light": ["#0057b7"] }),
            serde_json::json!(["#0057b7"]),
            serde_json::json!({ "light": "#0057b7", "dark": "#4d9bff" }),
        ] {
            let particles =
                serde_json::json!({ "type": "confetti", "density": 0.4, "colors": colors });
            assert!(matches!(
                error_with("particles", particles),
                ManifestError::Parse(_)
            ));
        }
    }

    #[test]
    fn writes_what_it_reads() {
        let manifest = Manifest::from_json(WINTER).expect("manifest");
        let again =
            Manifest::from_json(&serde_json::to_string(&manifest).expect("json")).expect("again");
        assert_eq!(manifest, again);
    }
}
