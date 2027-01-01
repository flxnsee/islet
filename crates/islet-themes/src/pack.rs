//! Loading a theme pack from its folder: the manifest, the stylesheet
//! with the files it points to, and the listed assets.
//!
//! Everything a theme uses ends up in memory as text, with every file as
//! a `data:` URL, so the island never reads from the theme's folder
//! itself and a theme can never reach a file outside it.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use crate::css;
use crate::manifest::{Manifest, ManifestError, PackPath};

/// Name of the manifest at the root of a pack.
pub const MANIFEST_FILE: &str = "theme.json";

/// Largest manifest.
pub const MAX_MANIFEST_BYTES: u64 = 64 * 1024;

/// Largest stylesheet, before the files it points to are put in.
pub const MAX_STYLES_BYTES: u64 = 256 * 1024;

/// Largest image, font or other asset.
pub const MAX_ASSET_BYTES: u64 = 2 * 1024 * 1024;

/// Most bytes all of a theme's files may add up to.
pub const MAX_TOTAL_BYTES: u64 = 8 * 1024 * 1024;

/// Most characters the files put into a stylesheet may add up to. A file
/// counts each time the stylesheet points to it, since each time puts in
/// a copy. All the files a theme may have fit in once.
pub const MAX_EMBEDDED_BYTES: usize = 16 * 1024 * 1024;

/// The media type for a file a theme may use, by its extension, or
/// `None` for any other kind of file.
#[must_use]
pub fn media_type(path: &PackPath) -> Option<&'static str> {
    Some(match path.extension()?.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "svg" => "image/svg+xml",
        "json" => "application/json",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        _ => return None,
    })
}

/// A theme read from its folder, ready to apply.
#[derive(Debug, Clone, PartialEq)]
pub struct ThemePack {
    pub manifest: Manifest,
    /// The stylesheet, with each file it points to put in as a `data:`
    /// URL; empty if the theme has none.
    pub styles: String,
    /// Each listed asset as a `data:` URL.
    pub assets: BTreeMap<PackPath, String>,
}

impl ThemePack {
    /// Reads the theme pack in `dir`, whose name must be the theme's id.
    ///
    /// # Errors
    ///
    /// Returns an error if a file is missing, cannot be read, is too
    /// large or of a kind a theme cannot use, if the manifest is not
    /// valid or names another theme, or if the stylesheet points outside
    /// the pack.
    pub fn load(dir: &Path) -> Result<Self, ThemeError> {
        let (mut reader, manifest) = open(dir)?;

        let styles = match &manifest.styles {
            Some(path) => {
                let css = read_text(path, reader.read(path, MAX_STYLES_BYTES)?)?;
                let mut embedded = 0;
                css::rewrite_urls(&css, |address| {
                    let Some(file) = resolve(path, address)? else {
                        return Ok(None);
                    };
                    let url = reader.data_url(&file)?;
                    embedded += url.len();
                    if embedded > MAX_EMBEDDED_BYTES {
                        return Err(ThemeError::TooManyCopies(file));
                    }
                    Ok(Some(url))
                })?
            }
            None => String::new(),
        };

        let assets = manifest
            .assets
            .iter()
            .map(|path| Ok((path.clone(), reader.data_url(path)?)))
            .collect::<Result<_, ThemeError>>()?;

        Ok(Self {
            manifest,
            styles,
            assets,
        })
    }
}

/// Reads only the manifest of the theme pack in `dir`, whose name must be
/// the theme's id, without the files it lists.
///
/// # Errors
///
/// Returns an error if the manifest is missing, cannot be read, is too
/// large or not valid, or names another theme.
pub fn read_manifest(dir: &Path) -> Result<Manifest, ThemeError> {
    open(dir).map(|(_, manifest)| manifest)
}

/// Every folder in `themes` that holds a theme, with its manifest or why
/// it cannot be read, sorted by folder name. Files and folders whose
/// name starts with a dot are skipped.
///
/// # Errors
///
/// Returns an error if `themes` itself cannot be listed.
pub fn read_manifests(themes: &Path) -> io::Result<Vec<(PathBuf, Result<Manifest, ThemeError>)>> {
    let mut dirs = Vec::new();
    for entry in fs::read_dir(themes)? {
        let entry = entry?;
        let hidden = entry.file_name().to_string_lossy().starts_with('.');
        if !hidden && entry.file_type()?.is_dir() {
            dirs.push(entry.path());
        }
    }
    dirs.sort();
    Ok(dirs
        .into_iter()
        .map(|dir| {
            let manifest = read_manifest(&dir);
            (dir, manifest)
        })
        .collect())
}

/// Opens the pack in `dir` and reads its manifest, checking that the
/// folder is named after the theme.
fn open(dir: &Path) -> Result<(Reader, Manifest), ThemeError> {
    let mut reader = Reader::new(dir)?;
    let manifest_path = pack_path(MANIFEST_FILE)?;
    let text = read_text(
        &manifest_path,
        reader.read(&manifest_path, MAX_MANIFEST_BYTES)?,
    )?;
    let manifest = Manifest::from_json(&text)?;

    let folder = dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned());
    if folder.as_deref() != Some(manifest.id.as_str()) {
        return Err(ThemeError::Folder {
            folder: folder.unwrap_or_default(),
            id: manifest.id.to_string(),
        });
    }
    Ok((reader, manifest))
}

/// Reads files from inside one pack, keeping count of the bytes read.
struct Reader {
    /// The pack's folder, with links resolved.
    root: PathBuf,
    total: u64,
    /// Files already turned into `data:` URLs.
    urls: BTreeMap<PackPath, String>,
}

impl Reader {
    fn new(dir: &Path) -> Result<Self, ThemeError> {
        let root = dir.canonicalize().map_err(|source| {
            if source.kind() == io::ErrorKind::NotFound {
                ThemeError::NoFolder(dir.to_owned())
            } else {
                ThemeError::Read {
                    path: dir.display().to_string(),
                    source,
                }
            }
        })?;
        Ok(Self {
            root,
            total: 0,
            urls: BTreeMap::new(),
        })
    }

    /// Reads the file at `path`, if it is no larger than `limit`.
    fn read(&mut self, path: &PackPath, limit: u64) -> Result<Vec<u8>, ThemeError> {
        let read_error = |source| ThemeError::Read {
            path: path.to_string(),
            source,
        };
        let full = path
            .segments()
            .fold(self.root.clone(), |full, segment| full.join(segment));
        let full = full.canonicalize().map_err(|source| {
            if source.kind() == io::ErrorKind::NotFound {
                ThemeError::Missing(path.clone())
            } else {
                read_error(source)
            }
        })?;
        // A link inside the pack could still lead out of it.
        if !full.starts_with(&self.root) {
            return Err(ThemeError::Outside(path.to_string()));
        }
        let size = fs::metadata(&full).map_err(read_error)?.len();
        if size > limit {
            return Err(ThemeError::TooLarge {
                path: path.clone(),
                limit,
            });
        }
        self.total += size;
        if self.total > MAX_TOTAL_BYTES {
            return Err(ThemeError::TooLargeTotal);
        }
        fs::read(&full).map_err(read_error)
    }

    /// The file at `path` as a `data:` URL, read once however often it
    /// is asked for.
    fn data_url(&mut self, path: &PackPath) -> Result<String, ThemeError> {
        if let Some(url) = self.urls.get(path) {
            return Ok(url.clone());
        }
        let media_type = media_type(path).ok_or_else(|| ThemeError::Unsupported(path.clone()))?;
        let bytes = self.read(path, MAX_ASSET_BYTES)?;
        let url = format!("data:{media_type};base64,{}", STANDARD.encode(bytes));
        self.urls.insert(path.clone(), url.clone());
        Ok(url)
    }
}

/// The file a stylesheet at `styles` means by `address`, or `None` if
/// the address is not a relative path into the pack, like a `data:` URL,
/// a `#fragment` or a path from the root of the island's own files.
fn resolve(styles: &PackPath, address: &str) -> Result<Option<PackPath>, ThemeError> {
    if address.contains(':') || address.starts_with(['#', '/']) {
        return Ok(None);
    }
    let path = address.split(['?', '#']).next().unwrap_or_default();
    let mut segments: Vec<&str> = styles.segments().collect();
    segments.pop();
    for part in path.split('/') {
        match part {
            "." => {}
            ".." => {
                if segments.pop().is_none() {
                    return Err(ThemeError::Outside(address.to_owned()));
                }
            }
            _ => segments.push(part),
        }
    }
    pack_path(&segments.join("/")).map(Some)
}

fn pack_path(text: &str) -> Result<PackPath, ThemeError> {
    PackPath::parse(text).map_err(ThemeError::Manifest)
}

fn read_text(path: &PackPath, bytes: Vec<u8>) -> Result<String, ThemeError> {
    let text = String::from_utf8(bytes).map_err(|_| ThemeError::NotText(path.clone()))?;
    Ok(match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_owned(),
        None => text,
    })
}

/// Why a theme pack could not be loaded.
#[derive(Debug, thiserror::Error)]
pub enum ThemeError {
    #[error("there is no theme folder at `{}`", .0.display())]
    NoFolder(PathBuf),
    #[error("the theme has no file `{0}`")]
    Missing(PackPath),
    #[error("failed to read `{path}`")]
    Read {
        path: String,
        #[source]
        source: io::Error,
    },
    #[error(transparent)]
    Manifest(#[from] ManifestError),
    #[error("the folder `{folder}` holds the theme `{id}`: name the folder after the theme's id")]
    Folder { folder: String, id: String },
    #[error("`{path}` is larger than {limit} bytes")]
    TooLarge { path: PackPath, limit: u64 },
    #[error("the theme's files add up to more than {MAX_TOTAL_BYTES} bytes")]
    TooLargeTotal,
    #[error(
        "the stylesheet points to large files such as `{0}` too often: \
         use each in one rule, or in a custom property"
    )]
    TooManyCopies(PackPath),
    #[error("`{0}` leads outside the theme's folder")]
    Outside(String),
    #[error("`{0}` is not a kind of file a theme can use")]
    Unsupported(PackPath),
    #[error("`{0}` is not UTF-8 text")]
    NotText(PackPath),
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A theme folder of its own under the system temp folder, removed
    /// when dropped.
    struct Pack {
        parent: PathBuf,
        dir: PathBuf,
    }

    impl Pack {
        fn new(test: &str, id: &str) -> Self {
            let parent =
                std::env::temp_dir().join(format!("islet-themes-{test}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&parent);
            let dir = parent.join(id);
            fs::create_dir_all(&dir).expect("dir");
            Self { parent, dir }
        }

        fn file(&self, path: &str, contents: impl AsRef<[u8]>) -> &Self {
            let full = self.dir.join(path);
            fs::create_dir_all(full.parent().expect("parent")).expect("dir");
            fs::write(full, contents).expect("write");
            self
        }

        fn manifest(&self, extra: &str) -> &Self {
            let id = self.dir.file_name().expect("name").to_string_lossy();
            self.file(
                MANIFEST_FILE,
                format!(r#"{{ "id": "{id}", "name": "Test", "version": "1.0.0"{extra} }}"#),
            )
        }

        fn load(&self) -> Result<ThemePack, ThemeError> {
            ThemePack::load(&self.dir)
        }
    }

    impl Drop for Pack {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.parent);
        }
    }

    fn path(text: &str) -> PackPath {
        PackPath::parse(text).expect("path")
    }

    #[test]
    fn loads_a_manifest_alone() {
        let pack = Pack::new("alone", "plain");
        pack.manifest("");
        let theme = pack.load().expect("theme");
        assert_eq!(theme.manifest.id.as_str(), "plain");
        assert_eq!(theme.styles, "");
        assert!(theme.assets.is_empty());
    }

    #[test]
    fn loads_styles_with_the_files_they_point_to() {
        let pack = Pack::new("styles", "frost");
        pack.manifest(r#", "styles": "css/style.css", "assets": ["assets/lights.json"]"#)
            .file(
                "css/style.css",
                "\u{feff}.line { background: url(../img/snow.png) }\n\
                 .drop { background: url('../img/snow.png?v=2#x'), url(#mask), url(data:,x) }\n\
                 @font-face { src: url(\"./fonts/frost.woff2\") }\n\
                 .tip { background: url(/icon.png) }",
            )
            .file("img/snow.png", [137, 80, 78, 71])
            .file("css/fonts/frost.woff2", "w")
            .file("assets/lights.json", "{}");
        let theme = pack.load().expect("theme");
        assert_eq!(
            theme.styles,
            ".line { background: url(\"data:image/png;base64,iVBORw==\") }\n\
             .drop { background: url(\"data:image/png;base64,iVBORw==\"), url(#mask), url(data:,x) }\n\
             @font-face { src: url(\"data:font/woff2;base64,dw==\") }\n\
             .tip { background: url(/icon.png) }"
        );
        assert_eq!(
            theme.assets[&path("assets/lights.json")],
            "data:application/json;base64,e30="
        );
    }

    #[test]
    fn reads_every_manifest_in_the_themes_folder() {
        let winter = Pack::new("manifests", "winter");
        winter
            .manifest(r#", "schedule": { "from": "12-01", "to": "01-06" }, "styles": "gone.css""#);
        let themes = &winter.parent;
        fs::create_dir_all(themes.join("autumn")).expect("dir");
        fs::write(
            themes.join("autumn").join(MANIFEST_FILE),
            r#"{ "id": "autumn", "name": "Autumn", "version": "1.0.0" }"#,
        )
        .expect("write");
        fs::create_dir_all(themes.join("broken")).expect("dir");
        fs::create_dir_all(themes.join(".cache")).expect("dir");
        fs::write(themes.join("notes.txt"), "not a theme").expect("write");

        let list = read_manifests(themes).expect("list");
        let names: Vec<_> = list
            .iter()
            .map(|(dir, _)| {
                dir.file_name()
                    .expect("name")
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert_eq!(names, ["autumn", "broken", "winter"]);
        assert_eq!(
            list[0].1.as_ref().expect("autumn").schedule,
            None,
            "a theme without a schedule still reads"
        );
        assert!(matches!(list[1].1, Err(ThemeError::Missing(_))));
        // Only the manifest is read, so a missing stylesheet does not matter.
        let winter = list[2].1.as_ref().expect("winter");
        assert!(winter.schedule.is_some());
        assert!(read_manifests(&themes.join("nowhere")).is_err());
    }

    #[test]
    fn needs_the_folder_named_after_the_theme() {
        let pack = Pack::new("folder", "winter");
        pack.file(
            MANIFEST_FILE,
            r#"{ "id": "summer", "name": "Summer", "version": "1.0.0" }"#,
        );
        assert!(matches!(pack.load(), Err(ThemeError::Folder { .. })));
        assert!(matches!(
            ThemePack::load(&pack.parent.join("nowhere")),
            Err(ThemeError::NoFolder(_))
        ));
    }

    #[test]
    fn reports_missing_and_broken_files() {
        let pack = Pack::new("missing", "broken");
        assert!(matches!(pack.load(), Err(ThemeError::Missing(_))));
        pack.file(MANIFEST_FILE, "{ broken");
        assert!(matches!(pack.load(), Err(ThemeError::Manifest(_))));
        pack.manifest(r#", "styles": "style.css""#);
        assert!(matches!(pack.load(), Err(ThemeError::Missing(_))));
        pack.file("style.css", [0xff, 0xfe, 0x00]);
        assert!(matches!(pack.load(), Err(ThemeError::NotText(_))));
        pack.file("style.css", "a { b: url(gone.png) }");
        assert!(matches!(pack.load(), Err(ThemeError::Missing(_))));
        pack.file("style.css", "a { b: url(notes.txt) }")
            .file("notes.txt", "hi");
        assert!(matches!(pack.load(), Err(ThemeError::Unsupported(_))));
        pack.manifest(r#", "assets": ["script.js"]"#)
            .file("script.js", "alert(1)");
        assert!(matches!(pack.load(), Err(ThemeError::Unsupported(_))));
    }

    #[test]
    fn never_leaves_the_pack() {
        let pack = Pack::new("outside", "escape");
        pack.manifest(r#", "styles": "style.css""#)
            .file("../secret.png", "secret");
        for css in [
            "a { b: url(../secret.png) }",
            "a { b: url(x/../../secret.png) }",
        ] {
            pack.file("style.css", css);
            assert!(matches!(pack.load(), Err(ThemeError::Outside(_))), "{css}");
        }
        for css in [
            "a { b: url(.hidden.png) }",
            "a { b: url(a//b.png) }",
            "a { b: url(%2e%2e/secret.png) }",
        ] {
            pack.file("style.css", css);
            assert!(matches!(pack.load(), Err(ThemeError::Manifest(_))), "{css}");
        }
    }

    #[test]
    fn limits_the_size_of_files() {
        let pack = Pack::new("size", "large");
        pack.manifest(r#", "assets": ["big.png"]"#);
        let size = usize::try_from(MAX_ASSET_BYTES).expect("size");
        pack.file("big.png", vec![0; size + 1]);
        assert!(matches!(pack.load(), Err(ThemeError::TooLarge { .. })));
        pack.file("big.png", vec![0; size]);
        assert!(pack.load().is_ok());

        let names: Vec<String> = (0..5).map(|n| format!("\"{n}.png\"")).collect();
        pack.manifest(&format!(r#", "assets": [{}]"#, names.join(",")));
        for n in 0..5 {
            pack.file(&format!("{n}.png"), vec![0; size]);
        }
        assert!(matches!(pack.load(), Err(ThemeError::TooLargeTotal)));
    }

    #[test]
    fn limits_how_often_a_stylesheet_repeats_a_file() {
        let pack = Pack::new("copies", "copies");
        let size = usize::try_from(MAX_ASSET_BYTES).expect("size");
        let rule = ".line { background: url(big.png) }\n";
        pack.manifest(r#", "styles": "style.css""#)
            .file("big.png", vec![0; size])
            .file("style.css", rule.repeat(5));
        assert!(pack.load().is_ok());

        // A few hundred bytes of rules, but gigabytes of copies.
        pack.file("style.css", rule.repeat(1_000));
        assert!(matches!(pack.load(), Err(ThemeError::TooManyCopies(_))));
    }

    #[test]
    fn knows_the_kinds_of_files_a_theme_can_use() {
        assert_eq!(media_type(&path("a/b.PNG")), Some("image/png"));
        assert_eq!(media_type(&path("b.jpeg")), Some("image/jpeg"));
        assert_eq!(media_type(&path("b.svg")), Some("image/svg+xml"));
        assert_eq!(media_type(&path("b.json")), Some("application/json"));
        assert_eq!(media_type(&path("b.css")), None);
        assert_eq!(media_type(&path("b.html")), None);
        assert_eq!(media_type(&path("b")), None);
    }
}
