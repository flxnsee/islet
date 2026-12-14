//! Which theme the island wears on a given day: one picked by hand, the
//! one in season, or none.

use crate::manifest::{Manifest, ManifestError, ThemeId};
use crate::schedule::{MonthDay, Schedule};

/// How the theme is chosen, from the user's settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThemeMode {
    /// Always this theme, whatever the date: the manual override.
    Fixed(ThemeId),
    /// The theme in season, or none if no installed theme is.
    Seasonal,
    /// The island's own look.
    Own,
}

impl ThemeMode {
    /// The mode for the `theme.id` and `theme.auto` settings: a chosen
    /// theme wins, otherwise themes follow the seasons while `auto` is on.
    ///
    /// # Errors
    ///
    /// Returns an error if the chosen id is not a valid theme id.
    pub fn from_settings(id: Option<&str>, auto: bool) -> Result<Self, ManifestError> {
        match id {
            Some(id) => ThemeId::parse(id).map(Self::Fixed),
            None if auto => Ok(Self::Seasonal),
            None => Ok(Self::Own),
        }
    }
}

/// A theme that can come into season: its id and its dates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeasonalTheme {
    pub id: ThemeId,
    pub schedule: Schedule,
}

impl SeasonalTheme {
    /// The theme's id and dates, or `None` for a theme without a
    /// schedule, which is only worn when picked by hand.
    #[must_use]
    pub fn from_manifest(manifest: &Manifest) -> Option<Self> {
        Some(Self {
            id: manifest.id.clone(),
            schedule: manifest.schedule?,
        })
    }
}

/// The themes in season on `today`, the one to wear first. The others are
/// for when that one turns out to be broken.
///
/// The one with the fewest days wins, so a theme for Christmas week takes
/// over from one for the whole winter and then gives it back. Themes with
/// as many days go by id, so the pick never depends on the order the
/// themes were found in.
#[must_use]
pub fn in_season(themes: &[SeasonalTheme], today: MonthDay) -> Vec<&ThemeId> {
    let mut found: Vec<&SeasonalTheme> = themes
        .iter()
        .filter(|theme| theme.schedule.contains(today))
        .collect();
    found.sort_by_key(|theme| (theme.schedule.days(), theme.id.as_str()));
    found.into_iter().map(|theme| &theme.id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(text: &str) -> MonthDay {
        text.parse().expect("day")
    }

    fn theme(id: &str, from: &str, to: &str) -> SeasonalTheme {
        SeasonalTheme {
            id: ThemeId::parse(id).expect("id"),
            schedule: Schedule {
                from: day(from),
                to: day(to),
            },
        }
    }

    fn pick<'a>(themes: &'a [SeasonalTheme], today: &str) -> Option<&'a str> {
        let found = in_season(themes, day(today));
        found.first().map(|id| id.as_str())
    }

    #[test]
    fn reads_the_mode_from_the_settings() {
        let winter = ThemeId::parse("winter").expect("id");
        let mode = |id, auto| ThemeMode::from_settings(id, auto).expect("mode");
        assert_eq!(mode(Some("winter"), true), ThemeMode::Fixed(winter.clone()));
        assert_eq!(mode(Some("winter"), false), ThemeMode::Fixed(winter));
        assert_eq!(mode(None, true), ThemeMode::Seasonal);
        assert_eq!(mode(None, false), ThemeMode::Own);
        assert!(ThemeMode::from_settings(Some("Not An Id"), true).is_err());
    }

    #[test]
    fn picks_the_theme_in_season() {
        let themes = [
            theme("winter", "12-01", "01-06"),
            theme("spring", "03-20", "05-31"),
            theme("halloween", "10-24", "10-31"),
        ];
        assert_eq!(pick(&themes, "12-24"), Some("winter"));
        assert_eq!(pick(&themes, "01-06"), Some("winter"));
        assert_eq!(pick(&themes, "04-01"), Some("spring"));
        assert_eq!(pick(&themes, "10-31"), Some("halloween"));
        assert_eq!(pick(&themes, "01-07"), None);
        assert_eq!(pick(&themes, "08-15"), None);
        assert_eq!(pick(&[], "12-24"), None);
    }

    #[test]
    fn the_shorter_season_wins() {
        let themes = [
            theme("winter", "12-01", "02-28"),
            theme("christmas", "12-20", "12-26"),
            theme("new-year", "12-31", "01-01"),
        ];
        assert_eq!(pick(&themes, "12-19"), Some("winter"));
        assert_eq!(pick(&themes, "12-24"), Some("christmas"));
        assert_eq!(pick(&themes, "12-27"), Some("winter"));
        assert_eq!(pick(&themes, "01-01"), Some("new-year"));
        assert_eq!(pick(&themes, "01-02"), Some("winter"));
    }

    #[test]
    fn the_other_themes_in_season_follow() {
        let themes = [
            theme("winter", "12-01", "02-28"),
            theme("spring", "03-20", "05-31"),
            theme("christmas", "12-20", "12-26"),
        ];
        let ids: Vec<&str> = in_season(&themes, day("12-24"))
            .into_iter()
            .map(ThemeId::as_str)
            .collect();
        assert_eq!(ids, ["christmas", "winter"]);
    }

    #[test]
    fn ties_go_by_id_whatever_the_order() {
        let a = theme("aurora", "12-01", "12-31");
        let b = theme("blizzard", "12-01", "12-31");
        assert_eq!(pick(&[a.clone(), b.clone()], "12-10"), Some("aurora"));
        assert_eq!(pick(&[b, a], "12-10"), Some("aurora"));
    }

    #[test]
    fn a_theme_without_dates_is_never_in_season() {
        let manifest =
            Manifest::from_json(r#"{ "id": "plain", "name": "Plain", "version": "1.0.0" }"#)
                .expect("manifest");
        assert_eq!(SeasonalTheme::from_manifest(&manifest), None);
        let dated = Manifest::from_json(
            r#"{ "id": "spring", "name": "Spring", "version": "1.0.0",
                 "schedule": { "from": "03-20", "to": "05-31" } }"#,
        )
        .expect("manifest");
        assert_eq!(
            SeasonalTheme::from_manifest(&dated),
            Some(theme("spring", "03-20", "05-31"))
        );
    }
}
