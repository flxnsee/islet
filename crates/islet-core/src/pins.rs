//! Pinned apps: the apps the island keeps in its row whether they run or
//! not, in the order the user chose.
//!
//! A pin remembers how to start its app (its AppUserModelID or executable
//! path) and gets the same [`AppKey`] as the app's windows, so a pinned app
//! that is running shows as one icon. Pins are saved as a small JSON file
//! by [`PinStore`].

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::apps::AppKey;

/// The most apps that can be pinned, so the row stays usable.
pub const MAX_PINS: usize = 32;

/// Version of the pins file this build writes.
const FILE_VERSION: u32 = 1;

/// A pinned app and how to start it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pin {
    /// The app's display name, such as "Notepad".
    pub name: String,
    /// The app's AppUserModelID, for store apps and apps that set one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aumid: Option<String>,
    /// The path of the app's executable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl Pin {
    /// The app the pin stands for: the key its windows get, from the
    /// AppUserModelID if it has one, or else the path. `None` if it has
    /// neither.
    #[must_use]
    pub fn key(&self) -> Option<AppKey> {
        self.aumid
            .as_deref()
            .and_then(AppKey::from_aumid)
            .or_else(|| self.path.as_deref().and_then(AppKey::from_path))
    }
}

/// A pinned app, as the UI shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PinnedApp {
    pub id: AppKey,
    pub name: String,
}

/// The pinned apps, in the order the user chose.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pins {
    pins: Vec<(AppKey, Pin)>,
}

impl Pins {
    /// Pins `list` in order, skipping pins without a key, repeats and
    /// anything past [`MAX_PINS`].
    #[must_use]
    pub fn from_list(list: Vec<Pin>) -> Self {
        let mut pins = Self::default();
        for pin in list {
            pins.pin(pin, None);
        }
        pins
    }

    /// The pinned apps, as the UI shows them.
    #[must_use]
    pub fn list(&self) -> Vec<PinnedApp> {
        self.pins
            .iter()
            .map(|(id, pin)| PinnedApp {
                id: id.clone(),
                name: pin.name.clone(),
            })
            .collect()
    }

    /// The pin for `app`, if it is pinned.
    #[must_use]
    pub fn get(&self, app: &AppKey) -> Option<&Pin> {
        self.pins
            .iter()
            .find(|(id, _)| id == app)
            .map(|(_, pin)| pin)
    }

    /// Whether `app` is pinned.
    #[must_use]
    pub fn contains(&self, app: &AppKey) -> bool {
        self.get(app).is_some()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.pins.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pins.is_empty()
    }

    /// Pins an app at `index` among the pins, or at the end. Returns
    /// `false` if the pin has no key, the app is already pinned, or
    /// [`MAX_PINS`] apps are.
    pub fn pin(&mut self, pin: Pin, index: Option<usize>) -> bool {
        let Some(key) = pin.key() else {
            return false;
        };
        if self.contains(&key) || self.pins.len() >= MAX_PINS {
            return false;
        }
        let index = index.map_or(self.pins.len(), |i| i.min(self.pins.len()));
        self.pins.insert(index, (key, pin));
        true
    }

    /// Unpins `app`. Returns `false` if it was not pinned.
    pub fn unpin(&mut self, app: &AppKey) -> bool {
        let before = self.pins.len();
        self.pins.retain(|(id, _)| id != app);
        self.pins.len() != before
    }

    /// Moves `app` to `index` among the pins, or to the end if `index` is
    /// past it. Returns `false` if it is not pinned or already there.
    pub fn move_to(&mut self, app: &AppKey, index: usize) -> bool {
        let Some(from) = self.pins.iter().position(|(id, _)| id == app) else {
            return false;
        };
        let to = index.min(self.pins.len() - 1);
        if from == to {
            return false;
        }
        let pin = self.pins.remove(from);
        self.pins.insert(to, pin);
        true
    }

    /// The pins as the text of a pins file.
    ///
    /// # Errors
    ///
    /// Returns an error if the pins cannot be written as JSON, which only
    /// happens if serialization itself is broken.
    pub fn to_json(&self) -> Result<String, PinsError> {
        let file = PinsFile {
            version: FILE_VERSION,
            pins: self.pins.iter().map(|(_, pin)| pin.clone()).collect(),
        };
        serde_json::to_string_pretty(&file).map_err(PinsError::Parse)
    }

    /// Reads the text of a pins file.
    ///
    /// # Errors
    ///
    /// Returns an error if the text is not a pins file.
    pub fn from_json(text: &str) -> Result<Self, PinsError> {
        // Editors on Windows often save UTF-8 with a byte order mark,
        // which JSON parsers reject.
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let file: PinsFile = serde_json::from_str(text).map_err(PinsError::Parse)?;
        Ok(Self::from_list(file.pins))
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct PinsFile {
    version: u32,
    pins: Vec<Pin>,
}

/// Errors from reading or writing pins.
#[derive(Debug, thiserror::Error)]
pub enum PinsError {
    #[error("failed to read the pins file")]
    Read(#[source] io::Error),
    #[error("the pins file is not valid")]
    Parse(#[source] serde_json::Error),
    #[error("failed to write the pins file")]
    Write(#[source] io::Error),
}

/// Where pins are saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinStore {
    path: PathBuf,
}

impl PinStore {
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Reads the saved pins. No file yet means no pins.
    ///
    /// A file that does not hold pins is moved aside to a `.bak` file next
    /// to it, so the next call finds no file and no pins.
    ///
    /// # Errors
    ///
    /// Returns an error if the file exists but cannot be read or is not
    /// valid. The caller should go on without pins, and not save any until
    /// this succeeds, since saving would destroy what the file holds.
    pub fn load(&self) -> Result<Pins, PinsError> {
        let pins = match fs::read_to_string(&self.path) {
            Ok(text) => Pins::from_json(&text),
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Pins::default()),
            // Not text at all.
            Err(err) if err.kind() == io::ErrorKind::InvalidData => Err(PinsError::Read(err)),
            // Such as while another program holds the file: it may be fine.
            Err(err) => return Err(PinsError::Read(err)),
        };
        pins.inspect_err(|_| {
            // Best effort: if this fails, so does the next call.
            let _ = fs::rename(&self.path, self.path.with_extension("json.bak"));
        })
    }

    /// Saves `pins`, replacing the file in one step so a crash never
    /// leaves half a file.
    ///
    /// # Errors
    ///
    /// Returns an error if the folder or file cannot be written.
    pub fn save(&self, pins: &Pins) -> Result<(), PinsError> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir).map_err(PinsError::Write)?;
        }
        let temp = self.path.with_extension("json.tmp");
        fs::write(&temp, pins.to_json()?).map_err(PinsError::Write)?;
        fs::rename(&temp, &self.path).map_err(PinsError::Write)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pin(name: &str) -> Pin {
        Pin {
            name: name.to_owned(),
            aumid: None,
            path: Some(format!("C:\\Apps\\{name}.exe")),
        }
    }

    fn key(name: &str) -> AppKey {
        pin(name).key().expect("key")
    }

    fn names(pins: &Pins) -> Vec<String> {
        pins.list().into_iter().map(|p| p.name).collect()
    }

    /// A folder of its own under the system temp folder, removed when
    /// dropped.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("islet-pins-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn keys_match_the_apps_windows() {
        assert_eq!(
            pin("Notepad").key(),
            AppKey::from_path("c:\\apps\\notepad.exe")
        );
        let store_app = Pin {
            name: "Calculator".to_owned(),
            aumid: Some("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".to_owned()),
            path: Some("C:\\Program Files\\WindowsApps\\calc.exe".to_owned()),
        };
        assert_eq!(
            store_app.key(),
            AppKey::from_aumid("microsoft.windowscalculator_8wekyb3d8bbwe!app")
        );
        let nothing = Pin {
            name: "Nothing".to_owned(),
            aumid: Some(" ".to_owned()),
            path: None,
        };
        assert_eq!(nothing.key(), None);
    }

    #[test]
    fn pins_in_order_without_repeats() {
        let mut pins = Pins::default();
        assert!(pins.pin(pin("A"), None));
        assert!(pins.pin(pin("B"), None));
        assert!(pins.pin(pin("C"), Some(0)));
        assert!(pins.pin(pin("D"), Some(99)));
        assert!(!pins.pin(pin("A"), None), "already pinned");
        assert_eq!(names(&pins), ["C", "A", "B", "D"]);
        assert!(pins.contains(&key("B")));
    }

    #[test]
    fn refuses_pins_without_a_key_or_past_the_limit() {
        let mut pins = Pins::default();
        assert!(!pins.pin(
            Pin {
                name: "X".to_owned(),
                aumid: None,
                path: None
            },
            None
        ));
        for i in 0..MAX_PINS {
            assert!(pins.pin(pin(&format!("App{i}")), None));
        }
        assert!(!pins.pin(pin("OneTooMany"), None));
        assert_eq!(pins.len(), MAX_PINS);
    }

    #[test]
    fn unpins() {
        let mut pins = Pins::from_list(vec![pin("A"), pin("B")]);
        assert!(pins.unpin(&key("A")));
        assert!(!pins.unpin(&key("A")));
        assert_eq!(names(&pins), ["B"]);
    }

    #[test]
    fn moves_pins() {
        let mut pins = Pins::from_list(vec![pin("A"), pin("B"), pin("C")]);
        assert!(pins.move_to(&key("A"), 2));
        assert_eq!(names(&pins), ["B", "C", "A"]);
        assert!(pins.move_to(&key("A"), 0));
        assert_eq!(names(&pins), ["A", "B", "C"]);
        assert!(pins.move_to(&key("B"), 50), "past the end moves to the end");
        assert_eq!(names(&pins), ["A", "C", "B"]);
        assert!(!pins.move_to(&key("B"), 2), "already there");
        assert!(!pins.move_to(&key("Z"), 0), "not pinned");
    }

    #[test]
    fn round_trips_through_json() {
        let mut pins = Pins::from_list(vec![pin("A"), pin("B")]);
        pins.pin(
            Pin {
                name: "Calculator".to_owned(),
                aumid: Some("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".to_owned()),
                path: None,
            },
            Some(1),
        );
        let text = pins.to_json().expect("json");
        assert!(text.contains("\"version\": 1"));
        assert_eq!(Pins::from_json(&text).expect("parse"), pins);
    }

    #[test]
    fn reading_skips_bad_entries_and_ignores_unknown_fields() {
        let text = r#"{
            "version": 1,
            "future": true,
            "pins": [
                { "name": "A", "path": "C:\\Apps\\A.exe", "args": "--new" },
                { "name": "No target" },
                { "name": "A again", "path": "c:\\apps\\a.exe" }
            ]
        }"#;
        assert_eq!(names(&Pins::from_json(text).expect("parse")), ["A"]);
        assert_eq!(
            names(&Pins::from_json(&format!("\u{feff}{text}")).expect("byte order mark")),
            ["A"]
        );
        assert!(Pins::from_json("{ not json").is_err());
        assert!(Pins::from_json(r#"{"version":1}"#).is_err());
    }

    #[test]
    fn serializes_for_the_ui() {
        let pins = Pins::from_list(vec![pin("A")]);
        assert_eq!(
            serde_json::to_value(pins.list()).expect("serialize"),
            serde_json::json!([{ "id": "path:c:\\apps\\a.exe", "name": "A" }])
        );
    }

    #[test]
    fn store_saves_and_loads() {
        let dir = TempDir::new("save");
        let store = PinStore::new(dir.0.join("nested").join("pins.json"));
        assert!(store.load().expect("no file yet").is_empty());
        let pins = Pins::from_list(vec![pin("A"), pin("B")]);
        store.save(&pins).expect("save");
        assert_eq!(store.load().expect("load"), pins);
        let fewer = Pins::from_list(vec![pin("B")]);
        store.save(&fewer).expect("save again");
        assert_eq!(store.load().expect("load again"), fewer);
        assert!(!store.path().with_extension("json.tmp").exists());
    }

    #[test]
    fn store_moves_a_broken_file_aside() {
        let dir = TempDir::new("broken");
        fs::create_dir_all(&dir.0).expect("dir");
        let store = PinStore::new(dir.0.join("pins.json"));
        fs::write(store.path(), "{ broken").expect("write");
        assert!(matches!(store.load(), Err(PinsError::Parse(_))));
        assert!(!store.path().exists());
        let backup = store.path().with_extension("json.bak");
        assert_eq!(fs::read_to_string(backup).expect("backup"), "{ broken");
        assert!(store.load().expect("no file any more").is_empty());
    }

    #[test]
    fn store_moves_a_file_that_is_not_text_aside() {
        let dir = TempDir::new("bytes");
        fs::create_dir_all(&dir.0).expect("dir");
        let store = PinStore::new(dir.0.join("pins.json"));
        fs::write(store.path(), [0xFF, 0xFE, 0x7B, 0x00]).expect("write");
        assert!(matches!(store.load(), Err(PinsError::Read(_))));
        assert!(!store.path().exists());
        let backup = store.path().with_extension("json.bak");
        assert_eq!(fs::read(backup).expect("backup"), [0xFF, 0xFE, 0x7B, 0x00]);
    }
}
