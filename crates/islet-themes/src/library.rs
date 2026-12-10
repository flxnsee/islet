//! The themes there are to wear, from several folders of theme packs:
//! the user's own, and the ones that come with Islet.

use std::io;
use std::path::PathBuf;

use crate::manifest::{Manifest, ThemeId};
use crate::pack::{self, ThemeError, ThemePack};

/// Folders of theme packs. When two hold a theme with the same id, the
/// one in the earlier folder is used, so the user's own copy of a theme
/// replaces the one that comes with Islet.
#[derive(Debug, Clone, Default)]
pub struct Library {
    folders: Vec<PathBuf>,
}

/// Something in a library that could not be read.
#[derive(Debug)]
pub struct Problem {
    /// The theme pack, or the folder of packs, it is about.
    pub path: PathBuf,
    pub error: ThemeError,
}

impl Library {
    /// A library of the packs in `folders`, the first of which wins.
    #[must_use]
    pub fn new(folders: Vec<PathBuf>) -> Self {
        Self { folders }
    }

    /// The manifest of every theme, each id once, and what could not be
    /// read. A theme that cannot be read does not hide one with the same
    /// id in a later folder.
    #[must_use]
    pub fn manifests(&self) -> (Vec<Manifest>, Vec<Problem>) {
        let mut manifests: Vec<Manifest> = Vec::new();
        let mut problems = Vec::new();
        for folder in &self.folders {
            let packs = match pack::read_manifests(folder) {
                Ok(packs) => packs,
                Err(source) => {
                    problems.push(Problem {
                        path: folder.clone(),
                        error: folder_error(folder.clone(), source),
                    });
                    continue;
                }
            };
            for (path, manifest) in packs {
                match manifest {
                    Ok(manifest) => {
                        if !manifests.iter().any(|known| known.id == manifest.id) {
                            manifests.push(manifest);
                        }
                    }
                    Err(error) => problems.push(Problem { path, error }),
                }
            }
        }
        (manifests, problems)
    }

    /// Loads the theme `id` from the first folder where it can be, and
    /// tells what went wrong in the ones before. Without any problem,
    /// `None` means no folder holds the theme.
    #[must_use]
    pub fn load(&self, id: &ThemeId) -> (Option<ThemePack>, Vec<Problem>) {
        let mut problems = Vec::new();
        for folder in &self.folders {
            let path = folder.join(id.as_str());
            match ThemePack::load(&path) {
                Ok(pack) => return (Some(pack), problems),
                // Most themes are in only one of the folders.
                Err(ThemeError::NoFolder(_)) => {}
                Err(error) => problems.push(Problem { path, error }),
            }
        }
        (None, problems)
    }
}

/// Why the packs in `folder` could not be listed.
fn folder_error(folder: PathBuf, source: io::Error) -> ThemeError {
    if source.kind() == io::ErrorKind::NotFound {
        ThemeError::NoFolder(folder)
    } else {
        ThemeError::Read {
            path: folder.display().to_string(),
            source,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// A user's folder and a built-in folder of themes under the system
    /// temp folder, removed when dropped.
    struct Folders {
        root: PathBuf,
    }

    impl Folders {
        fn new(test: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("islet-library-{test}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            for folder in ["user", "built-in"] {
                fs::create_dir_all(root.join(folder)).expect("dir");
            }
            Self { root }
        }

        /// Puts the theme `id` in `folder`, named `name`.
        fn theme(&self, folder: &str, id: &str, name: &str, extra: &str) -> &Self {
            self.file(
                folder,
                id,
                &format!(r#"{{ "id": "{id}", "name": "{name}", "version": "1.0.0"{extra} }}"#),
            )
        }

        fn file(&self, folder: &str, id: &str, manifest: &str) -> &Self {
            let dir = self.root.join(folder).join(id);
            fs::create_dir_all(&dir).expect("dir");
            fs::write(dir.join(pack::MANIFEST_FILE), manifest).expect("write");
            self
        }

        fn library(&self) -> Library {
            Library::new(vec![self.root.join("user"), self.root.join("built-in")])
        }
    }

    impl Drop for Folders {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn id(text: &str) -> ThemeId {
        ThemeId::parse(text).expect("id")
    }

    fn names(manifests: &[Manifest]) -> Vec<String> {
        manifests
            .iter()
            .map(|manifest| manifest.name.clone().into())
            .collect()
    }

    #[test]
    fn finds_themes_in_every_folder() {
        let folders = Folders::new("every");
        folders
            .theme("built-in", "winter", "Winter", "")
            .theme("user", "autumn", "Autumn", "");
        let library = folders.library();

        let (manifests, problems) = library.manifests();
        assert_eq!(names(&manifests), ["Autumn", "Winter"]);
        assert!(problems.is_empty());

        for theme in ["winter", "autumn"] {
            let (pack, problems) = library.load(&id(theme));
            assert_eq!(pack.expect("pack").manifest.id, id(theme));
            assert!(problems.is_empty(), "{theme}");
        }
        let (pack, problems) = library.load(&id("summer"));
        assert!(pack.is_none());
        assert!(problems.is_empty());
    }

    #[test]
    fn the_users_copy_replaces_a_built_in_theme() {
        let folders = Folders::new("replace");
        folders
            .theme(
                "built-in",
                "winter",
                "Winter",
                r#", "schedule": { "from": "12-01", "to": "01-06" }"#,
            )
            .theme("user", "winter", "My winter", "");
        let library = folders.library();

        // Its own copy has no schedule, so Winter is out of season for good.
        let (manifests, problems) = library.manifests();
        assert_eq!(names(&manifests), ["My winter"]);
        assert_eq!(manifests[0].schedule, None);
        assert!(problems.is_empty());

        let (pack, _) = library.load(&id("winter"));
        assert_eq!(names(&[pack.expect("pack").manifest]), ["My winter"]);
    }

    #[test]
    fn a_broken_copy_falls_back_to_the_built_in_theme() {
        let folders = Folders::new("broken");
        folders
            .theme("built-in", "winter", "Winter", "")
            .file("user", "winter", "{ broken");
        let library = folders.library();
        let broken = folders.root.join("user").join("winter");

        let (manifests, problems) = library.manifests();
        assert_eq!(names(&manifests), ["Winter"]);
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].path, broken);

        let (pack, problems) = library.load(&id("winter"));
        assert_eq!(names(&[pack.expect("pack").manifest]), ["Winter"]);
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].path, broken);
    }

    #[test]
    fn a_missing_folder_leaves_the_others() {
        let folders = Folders::new("missing");
        folders.theme("built-in", "winter", "Winter", "");
        let gone = folders.root.join("user");
        fs::remove_dir_all(&gone).expect("remove");
        let library = folders.library();

        let (manifests, problems) = library.manifests();
        assert_eq!(names(&manifests), ["Winter"]);
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].path, gone);
        assert!(matches!(problems[0].error, ThemeError::NoFolder(_)));

        assert!(library.load(&id("winter")).0.is_some());
        assert!(Library::default().manifests().0.is_empty());
    }
}
