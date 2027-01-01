//! What the launcher remembers: the apps pinned to its top, as Start's
//! pinned apps are, and how often and how lately each app was started from
//! it, so the apps used most come first.
//!
//! Each start counts one, and a count loses half its weight in
//! [`HALF_LIFE_DAYS`], so an app used a lot long ago gives way to one used
//! this week. Both are saved as a small JSON file by
//! [`LauncherMemoryStore`].

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::apps::AppKey;
use crate::file;

/// The most apps that can be pinned to the launcher.
pub const MAX_LAUNCHER_PINS: usize = 24;

/// The most apps whose use is remembered. Past it, the least used go.
const MAX_USES: usize = 200;

/// Days in which a start loses half its weight.
pub const HALF_LIFE_DAYS: f64 = 30.0;

/// Version of the file this build writes.
const FILE_VERSION: u32 = 1;

/// How much an app was started from the launcher.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppUse {
    app: AppKey,
    /// Starts so far.
    count: u32,
    /// Weight on last_day. Older files only have the total count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    score: Option<f64>,
    /// The day of the latest start, in days since 1970.
    last_day: u32,
}

impl AppUse {
    /// The starts so far, each worth less the longer ago the app was last
    /// started.
    fn weight(&self, today: u32) -> f64 {
        let age = f64::from(today.saturating_sub(self.last_day));
        self.score.unwrap_or_else(|| f64::from(self.count)) * 0.5_f64.powf(age / HALF_LIFE_DAYS)
    }
}

/// A change to what the launcher remembers, as the UI sends it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum LauncherMemoryCommand {
    SetHidden {
        apps: Vec<AppKey>,
        hidden: bool,
    },
    /// The app was started from the launcher.
    Launched {
        app: AppKey,
    },
    /// Pins the app at `index`, or last.
    Pin {
        app: AppKey,
        #[serde(default)]
        index: Option<usize>,
    },
    Unpin {
        app: AppKey,
    },
    /// Moves a pinned app to `index`.
    MovePin {
        app: AppKey,
        index: usize,
    },
}

/// What the launcher remembers, as the UI reads it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherMemoryPayload {
    /// Hidden only in the launcher. Pin order and usage survive restoration.
    pub hidden: BTreeSet<AppKey>,
    /// The pinned apps, in the order the user chose.
    pub pins: Vec<AppKey>,
    /// The apps started from the launcher, the most used first.
    pub used: Vec<AppKey>,
}

/// The launcher's pinned apps and how much each app was used.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LauncherMemory {
    hidden: BTreeSet<AppKey>,
    pins: Vec<AppKey>,
    uses: Vec<AppUse>,
}

impl LauncherMemory {
    /// Applies `command` on `today`, in days since 1970. Returns whether
    /// anything changed.
    pub fn apply(&mut self, command: LauncherMemoryCommand, today: u32) -> bool {
        match command {
            LauncherMemoryCommand::SetHidden { apps, hidden } => {
                let before = self.hidden.len();
                if hidden {
                    self.hidden.extend(apps);
                } else {
                    for app in apps {
                        self.hidden.remove(&app);
                    }
                }
                before != self.hidden.len()
            }
            LauncherMemoryCommand::Launched { app } => {
                self.record_launch(app, today);
                true
            }
            LauncherMemoryCommand::Pin { app, index } => self.pin(app, index),
            LauncherMemoryCommand::Unpin { app } => self.unpin(&app),
            LauncherMemoryCommand::MovePin { app, index } => self.move_pin(&app, index),
        }
    }

    /// Pins `app` at `index`, or last. Returns `false` if it was pinned
    /// already or there is no room.
    pub fn pin(&mut self, app: AppKey, index: Option<usize>) -> bool {
        if self.pins.contains(&app) || self.pins.len() >= MAX_LAUNCHER_PINS {
            return false;
        }
        let index = index.unwrap_or(self.pins.len()).min(self.pins.len());
        self.pins.insert(index, app);
        true
    }

    /// Returns `false` if `app` was not pinned.
    pub fn unpin(&mut self, app: &AppKey) -> bool {
        let before = self.pins.len();
        self.pins.retain(|pinned| pinned != app);
        self.pins.len() != before
    }

    /// Moves a pinned app to `index`. Returns `false` if it is not pinned
    /// or already there.
    pub fn move_pin(&mut self, app: &AppKey, index: usize) -> bool {
        let Some(from) = self.pins.iter().position(|pinned| pinned == app) else {
            return false;
        };
        let to = index.min(self.pins.len() - 1);
        if from == to {
            return false;
        }
        let moved = self.pins.remove(from);
        self.pins.insert(to, moved);
        true
    }

    /// Counts a start of `app` on `today`.
    pub fn record_launch(&mut self, app: AppKey, today: u32) {
        if let Some(entry) = self.uses.iter_mut().find(|entry| entry.app == app) {
            entry.score = Some(entry.weight(today) + 1.0);
            entry.count = entry.count.saturating_add(1);
            entry.last_day = entry.last_day.max(today);
        } else {
            self.uses.push(AppUse {
                app,
                count: 1,
                score: None,
                last_day: today,
            });
        }
        if self.uses.len() > MAX_USES {
            self.sort_uses(today);
            self.uses.truncate(MAX_USES);
        }
    }

    /// The most used first, and of equal use the latest started.
    fn sort_uses(&mut self, today: u32) {
        self.uses.sort_by(|a, b| {
            b.weight(today)
                .total_cmp(&a.weight(today))
                .then(b.last_day.cmp(&a.last_day))
                .then_with(|| a.app.cmp(&b.app))
        });
    }

    /// What the UI reads, with the apps ranked by their use on `today`.
    #[must_use]
    pub fn payload(&self, today: u32) -> LauncherMemoryPayload {
        let mut ranked = self.clone();
        ranked.sort_uses(today);
        LauncherMemoryPayload {
            hidden: ranked.hidden,
            pins: ranked.pins,
            used: ranked.uses.into_iter().map(|entry| entry.app).collect(),
        }
    }

    /// The memory as the text of its file.
    ///
    /// # Errors
    ///
    /// Returns an error only if serialization itself is broken.
    pub fn to_json(&self) -> Result<String, LauncherMemoryError> {
        let file = MemoryFile {
            version: FILE_VERSION,
            hidden: self.hidden.clone(),
            pins: self.pins.clone(),
            uses: self.uses.clone(),
        };
        serde_json::to_string_pretty(&file).map_err(LauncherMemoryError::Parse)
    }

    /// Reads the text of the file, skipping repeats and anything past the
    /// limits.
    ///
    /// # Errors
    ///
    /// Returns an error if the text is not such a file.
    pub fn from_json(text: &str) -> Result<Self, LauncherMemoryError> {
        let file: MemoryFile =
            serde_json::from_str(file::strip_bom(text)).map_err(LauncherMemoryError::Parse)?;
        let mut memory = Self {
            hidden: file.hidden,
            ..Self::default()
        };
        for app in file.pins {
            memory.pin(app, None);
        }
        for entry in file.uses {
            if entry.count > 0 && !memory.uses.iter().any(|known| known.app == entry.app) {
                memory.uses.push(entry);
            }
        }
        memory.uses.truncate(MAX_USES);
        Ok(memory)
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct MemoryFile {
    version: u32,
    #[serde(default)]
    hidden: BTreeSet<AppKey>,
    #[serde(default)]
    pins: Vec<AppKey>,
    #[serde(default)]
    uses: Vec<AppUse>,
}

/// Errors from reading or writing what the launcher remembers.
#[derive(Debug, thiserror::Error)]
pub enum LauncherMemoryError {
    #[error("failed to read the launcher's file")]
    Read(#[source] std::io::Error),
    #[error("the launcher's file is not valid")]
    Parse(#[source] serde_json::Error),
    #[error("failed to write the launcher's file")]
    Write(#[source] std::io::Error),
}

/// Where what the launcher remembers is saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LauncherMemoryStore {
    path: PathBuf,
}

impl LauncherMemoryStore {
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Reads the file. No file yet means nothing remembered.
    ///
    /// A file that is not valid is moved aside to a `.bak` file next to
    /// it, so the next call starts afresh.
    ///
    /// # Errors
    ///
    /// Returns an error if the file exists but cannot be read or is not
    /// valid. The caller should not save until this succeeds, since saving
    /// would destroy what the file holds.
    pub fn load(&self) -> Result<LauncherMemory, LauncherMemoryError> {
        let memory = match file::read_optional(&self.path) {
            Ok(Some(text)) => LauncherMemory::from_json(&text),
            Ok(None) => return Ok(LauncherMemory::default()),
            Err(err) if file::is_not_text(&err) => Err(LauncherMemoryError::Read(err)),
            Err(err) => return Err(LauncherMemoryError::Read(err)),
        };
        memory.inspect_err(|_| {
            // Best effort: if this fails, so does the next call.
            let _ = std::fs::rename(&self.path, self.path.with_extension("json.bak"));
        })
    }

    /// Saves `memory`, replacing the file in one step.
    ///
    /// # Errors
    ///
    /// Returns an error if the folder or file cannot be written.
    pub fn save(&self, memory: &LauncherMemory) -> Result<(), LauncherMemoryError> {
        file::write_atomic(&self.path, &memory.to_json()?).map_err(LauncherMemoryError::Write)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(name: &str) -> AppKey {
        AppKey::from_path(&format!("C:\\Apps\\{name}.exe")).unwrap()
    }

    fn keys(names: &[&str]) -> Vec<AppKey> {
        names.iter().map(|name| key(name)).collect()
    }

    #[test]
    fn hiding_survives_restart_without_changing_pins_or_usage() {
        let mut memory = LauncherMemory::from_json(r#"{"version":1}"#).unwrap();
        assert!(memory.payload(0).hidden.is_empty());
        memory.pin(key("a"), None);
        memory.record_launch(key("b"), 0);
        let hide = LauncherMemoryCommand::SetHidden {
            apps: keys(&["a", "b", "a"]),
            hidden: true,
        };
        assert!(memory.apply(hide.clone(), 0));
        assert!(!memory.apply(hide, 0));
        let mut loaded = LauncherMemory::from_json(&memory.to_json().unwrap()).unwrap();
        assert_eq!(loaded.payload(0).hidden.len(), 2);
        assert!(loaded.apply(
            LauncherMemoryCommand::SetHidden {
                apps: keys(&["b"]),
                hidden: false
            },
            0
        ));
        let snapshot = loaded.payload(0);
        assert_eq!(snapshot.hidden, BTreeSet::from([key("a")]));
        assert_eq!(snapshot.pins, keys(&["a"]));
        assert_eq!(snapshot.used, keys(&["b"]));
    }

    #[test]
    fn a_new_launch_does_not_restore_year_old_weight() {
        let legacy = r#"{"version":1,"uses":[{"app":"path:a","count":100,"lastDay":0}]}"#;
        let mut memory = LauncherMemory::from_json(legacy).expect("old file");
        let app = memory.uses[0].app.clone();
        memory.record_launch(app.clone(), 300);
        let mut saved =
            LauncherMemory::from_json(&memory.to_json().expect("save")).expect("reload");
        assert_eq!(saved.uses[0].weight(300), 1.0 + 100.0 / 1024.0);
        saved.record_launch(app, 330);
        assert_eq!(saved.uses[0].weight(330), 1.5 + 100.0 / 2048.0);
    }

    #[test]
    fn ranks_the_most_started_first() {
        let mut memory = LauncherMemory::default();
        memory.record_launch(key("a"), 100);
        for _ in 0..3 {
            memory.record_launch(key("b"), 100);
        }
        memory.record_launch(key("c"), 100);
        memory.record_launch(key("c"), 100);
        assert_eq!(memory.payload(100).used, keys(&["b", "c", "a"]));
    }

    #[test]
    fn old_use_gives_way_to_recent_use() {
        let mut memory = LauncherMemory::default();
        for _ in 0..4 {
            memory.record_launch(key("old"), 0);
        }
        memory.record_launch(key("new"), 90);
        memory.record_launch(key("new"), 90);
        // Three half-lives on, four starts weigh one half.
        assert_eq!(memory.payload(90).used, keys(&["new", "old"]));
        assert_eq!(memory.payload(0).used, keys(&["old", "new"]));
    }

    #[test]
    fn a_start_today_outweighs_one_long_ago() {
        let mut memory = LauncherMemory::default();
        memory.record_launch(key("a"), 0);
        memory.record_launch(key("b"), 10);
        assert_eq!(memory.payload(10).used, keys(&["b", "a"]));
    }

    #[test]
    fn forgets_the_least_used_past_the_limit() {
        let mut memory = LauncherMemory::default();
        memory.record_launch(key("kept"), 5);
        memory.record_launch(key("kept"), 5);
        for i in 0..MAX_USES {
            memory.record_launch(key(&format!("app{i}")), 5);
        }
        let used = memory.payload(5).used;
        assert_eq!(used.len(), MAX_USES);
        assert_eq!(used[0], key("kept"));
    }

    #[test]
    fn pins_unpins_and_moves() {
        let mut memory = LauncherMemory::default();
        assert!(memory.pin(key("a"), None));
        assert!(memory.pin(key("b"), None));
        assert!(memory.pin(key("c"), Some(0)));
        assert!(!memory.pin(key("a"), None));
        assert_eq!(memory.payload(0).pins, keys(&["c", "a", "b"]));
        assert!(memory.move_pin(&key("c"), 9));
        assert_eq!(memory.payload(0).pins, keys(&["a", "b", "c"]));
        assert!(!memory.move_pin(&key("c"), 2));
        assert!(!memory.move_pin(&key("z"), 0));
        assert!(memory.unpin(&key("b")));
        assert!(!memory.unpin(&key("b")));
        assert_eq!(memory.payload(0).pins, keys(&["a", "c"]));
    }

    #[test]
    fn pins_stop_at_the_limit() {
        let mut memory = LauncherMemory::default();
        for i in 0..MAX_LAUNCHER_PINS {
            assert!(memory.pin(key(&format!("app{i}")), None));
        }
        assert!(!memory.pin(key("one more"), None));
    }

    #[test]
    fn reads_commands_from_the_ui() {
        let command: LauncherMemoryCommand =
            serde_json::from_str(r#"{"type":"movePin","app":"aumid:x","index":2}"#).unwrap();
        assert_eq!(
            command,
            LauncherMemoryCommand::MovePin {
                app: AppKey::from_aumid("x").unwrap(),
                index: 2
            }
        );
        let command: LauncherMemoryCommand =
            serde_json::from_str(r#"{"type":"pin","app":"aumid:x"}"#).unwrap();
        assert_eq!(
            command,
            LauncherMemoryCommand::Pin {
                app: AppKey::from_aumid("x").unwrap(),
                index: None
            }
        );
    }

    #[test]
    fn round_trips_through_its_file() {
        let mut memory = LauncherMemory::default();
        memory.pin(key("a"), None);
        memory.record_launch(key("b"), 7);
        let text = memory.to_json().unwrap();
        assert_eq!(LauncherMemory::from_json(&text).unwrap(), memory);
        assert_eq!(
            LauncherMemory::from_json(&format!("\u{feff}{text}")).unwrap(),
            memory
        );
    }

    #[test]
    fn reading_skips_repeats() {
        let text = r#"{"version":1,"pins":["path:a","path:a"],
            "uses":[{"app":"path:b","count":2,"lastDay":3},{"app":"path:b","count":9,"lastDay":3},
                    {"app":"path:c","count":0,"lastDay":3}]}"#;
        let memory = LauncherMemory::from_json(text).unwrap();
        let payload = memory.payload(3);
        assert_eq!(payload.pins.len(), 1);
        assert_eq!(payload.used.len(), 1);
    }

    #[test]
    fn a_broken_file_is_moved_aside() {
        let dir = std::env::temp_dir().join(format!("islet-launcher-{}", std::process::id()));
        let store = LauncherMemoryStore::new(dir.join("launcher.json"));
        assert_eq!(store.load().unwrap(), LauncherMemory::default());
        let mut memory = LauncherMemory::default();
        memory.pin(key("a"), None);
        store.save(&memory).unwrap();
        assert_eq!(store.load().unwrap(), memory);
        std::fs::write(store.path(), "not json").unwrap();
        assert!(store.load().is_err());
        assert_eq!(store.load().unwrap(), LauncherMemory::default());
        // Not text at all, such as a file left half written.
        std::fs::write(store.path(), b"\xff\xfe{\0").unwrap();
        assert!(store.load().is_err());
        assert_eq!(store.load().unwrap(), LauncherMemory::default());
        let _ = std::fs::remove_dir_all(dir);
    }
}
