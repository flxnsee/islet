//! The themes that come with Islet, in the `themes` folder of the repo.

use std::path::{Path, PathBuf};

use islet_themes::library::Library;
use islet_themes::manifest::{Activity, ParticleKind, ThemeId};
use islet_themes::pack::ThemePack;
use islet_themes::schedule::MonthDay;
use islet_themes::scheduler::{self, SeasonalTheme};

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes")
}

#[test]
fn every_theme_loads() {
    let library = Library::new(vec![folder()]);
    let (manifests, problems) = library.manifests();
    assert!(problems.is_empty(), "{problems:?}");
    assert!(!manifests.is_empty());
    for manifest in manifests {
        let (pack, problems) = library.load(&manifest.id);
        assert!(problems.is_empty(), "{}: {problems:?}", manifest.id);
        assert!(pack.is_some(), "{}", manifest.id);
    }
}

#[test]
fn the_seasons_have_their_themes() {
    let (manifests, _) = Library::new(vec![folder()]).manifests();
    let themes: Vec<_> = manifests
        .iter()
        .filter_map(SeasonalTheme::from_manifest)
        .collect();
    let on = |day: &str| {
        let day: MonthDay = day.parse().expect("day");
        scheduler::in_season(&themes, day).map(ThemeId::as_str)
    };
    for day in ["12-01", "12-25", "01-01", "01-06"] {
        assert_eq!(on(day), Some("winter"), "{day}");
    }
    for day in ["11-30", "01-07", "07-15"] {
        assert_eq!(on(day), None, "{day}");
    }
}

#[test]
fn winter_snows_and_lights_up_for_music() {
    let pack = ThemePack::load(&folder().join("winter")).expect("pack");
    let particles = pack.manifest.particles.expect("particles");
    assert_eq!(particles.kind, ParticleKind::Snow);
    let reaction = &pack.manifest.reactions[&Activity::MediaPlaying];
    // A reaction only shows if the stylesheet answers to it.
    let selector = format!("[data-reactions~=\"{}\"]", reaction.as_str());
    assert!(pack.styles.contains(&selector), "{selector}");
}
