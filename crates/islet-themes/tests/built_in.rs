//! The themes that come with Islet, in the `themes` folder of the repo.

use std::path::{Path, PathBuf};

use islet_themes::library::Library;
use islet_themes::manifest::{Activity, ParticleKind};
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
        scheduler::in_season(&themes, day)
            .first()
            .map(|id| id.as_str())
    };
    for day in ["03-20", "04-12", "05-31"] {
        assert_eq!(on(day), Some("spring"), "{day}");
    }
    for day in ["09-01", "10-01", "10-23", "11-01", "11-30"] {
        assert_eq!(on(day), Some("autumn"), "{day}");
    }
    for day in ["10-24", "10-28", "10-31"] {
        assert_eq!(on(day), Some("halloween"), "{day}");
    }
    for day in ["12-01", "12-25", "01-01", "01-06"] {
        assert_eq!(on(day), Some("winter"), "{day}");
    }
    for day in ["01-07", "03-19", "06-01", "07-15", "08-31"] {
        assert_eq!(on(day), None, "{day}");
    }
}

#[test]
fn plain_has_no_season_particles_or_reactions() {
    let pack = ThemePack::load(&folder().join("plain")).expect("pack");
    assert_eq!(pack.manifest.schedule, None);
    assert!(pack.manifest.particles.is_none());
    assert!(pack.manifest.reactions.is_empty());
    assert!(!pack.styles.contains("url("));
}

#[test]
fn seasonal_themes_have_particles_and_react_to_music() {
    for (id, kind) in [
        ("spring", ParticleKind::Petals),
        ("winter", ParticleKind::Snow),
        ("halloween", ParticleKind::Embers),
        ("autumn", ParticleKind::Leaves),
    ] {
        let pack = ThemePack::load(&folder().join(id)).expect("pack");
        let particles = pack.manifest.particles.expect("particles");
        assert_eq!(particles.kind, kind, "{id}");
        assert!(particles.density.get() > 0.0, "{id}");
        let reaction = &pack.manifest.reactions[&Activity::MediaPlaying];
        // A reaction only shows if the stylesheet answers to it.
        let selector = format!("[data-reactions~=\"{}\"]", reaction.as_str());
        assert!(pack.styles.contains(&selector), "{id}: {selector}");
    }
}
