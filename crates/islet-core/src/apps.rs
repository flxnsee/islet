//! Running apps: the windows the taskbar would show, grouped by app.
//!
//! The Windows layer lists top-level windows, decides with
//! [`WindowTraits::is_listed`] which ones the taskbar would show, and hands
//! a snapshot to [`RunningApps::update`]. The model keeps the taskbar's
//! order (apps stay where they first appeared), remembers which windows
//! asked for attention and which one was active last, and only reports a
//! change when something the island shows is different.
//!
//! It also decides what a click does, in [`RunningApps::resolve`], so the
//! Windows layer only carries out plain actions on windows it listed.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

pub use crate::fullscreen::is_shell_class;

/// A top-level window, identified by its native handle value.
///
/// Window handles only use their low 32 bits, sign-extended, so the value
/// always fits in a JavaScript number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WindowId(pub i64);

/// What decides whether the taskbar shows a window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct WindowTraits {
    /// The window has the visible style.
    pub visible: bool,
    /// The window is cloaked: on another virtual desktop, or a suspended
    /// or not yet shown store app.
    pub cloaked: bool,
    /// The window has an owner window, as dialogs and palettes do.
    pub owned: bool,
    /// `WS_EX_TOOLWINDOW`: a floating toolbar or palette.
    pub tool_window: bool,
    /// `WS_EX_APPWINDOW`: listed even when owned or a tool window.
    pub app_window: bool,
    /// `WS_EX_NOACTIVATE`: a window that never takes focus, like Islet.
    pub no_activate: bool,
    /// The desktop or a taskbar (see [`is_shell_class`]), which are part
    /// of the shell rather than apps.
    pub shell: bool,
}

impl WindowTraits {
    /// Whether the taskbar would list the window, following its own rules:
    /// visible, not cloaked and not part of the shell, then listed if it
    /// asks to be with `WS_EX_APPWINDOW`, and otherwise only if it is an
    /// unowned window that can take focus and is not a tool window.
    #[must_use]
    pub fn is_listed(self) -> bool {
        if !self.visible || self.cloaked || self.shell {
            return false;
        }
        if self.app_window {
            return true;
        }
        !self.owned && !self.tool_window && !self.no_activate
    }
}

/// Identifies an app, so its windows are grouped together.
///
/// It is the app's AppUserModelID when it has one, which store apps and
/// many desktop apps do, or else the path of its executable. Both are
/// compared without case, as Windows does.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AppKey(String);

impl AppKey {
    /// The key for an app with the AppUserModelID `aumid`, or `None` if it
    /// is blank.
    #[must_use]
    pub fn from_aumid(aumid: &str) -> Option<Self> {
        let aumid = aumid.trim();
        (!aumid.is_empty()).then(|| Self(format!("aumid:{}", aumid.to_lowercase())))
    }

    /// The key for the executable at `path`, or `None` if it is blank.
    #[must_use]
    pub fn from_path(path: &str) -> Option<Self> {
        let path = path.trim();
        (!path.is_empty()).then(|| Self(format!("path:{}", path.to_lowercase())))
    }

    /// The key as text, as the UI sees it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One listed window, as the Windows layer saw it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowSnapshot {
    pub id: WindowId,
    /// The app the window belongs to.
    pub app: AppKey,
    /// The app's display name, such as "Notepad".
    pub app_name: String,
    /// The window's title. May be empty.
    pub title: String,
    pub minimized: bool,
    /// The app's process, if it is known and may be ended (see
    /// [`may_end`]).
    pub process: Option<u32>,
}

/// Executables whose windows are part of Windows itself: File Explorer,
/// which is also the desktop and the taskbar, the host all store apps
/// share, and the window manager.
const NEVER_ENDED: [&str; 3] = ["explorer.exe", "applicationframehost.exe", "dwm.exe"];

/// Whether the island may end a process running the executable at `path`.
#[must_use]
pub fn may_end(path: &str) -> bool {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    !name.is_empty()
        && !NEVER_ENDED
            .iter()
            .any(|never| name.eq_ignore_ascii_case(never))
}

/// A window of a [`RunningApp`], as the UI shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppWindow {
    pub id: WindowId,
    pub title: String,
    pub minimized: bool,
    /// The window is in front.
    pub active: bool,
    /// The window flashed to ask for attention and has not been opened
    /// since.
    pub attention: bool,
}

/// An app with at least one listed window, as the UI shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningApp {
    pub id: AppKey,
    pub name: String,
    /// One of the app's windows is in front.
    pub active: bool,
    /// One of the app's windows asks for attention.
    pub attention: bool,
    /// The app's windows, in the order they appeared.
    pub windows: Vec<AppWindow>,
    /// Whether the app can be ended (see [`RunningApps::to_end`]).
    pub can_end: bool,
    /// The names of the other listed apps that end with it, since they run
    /// in the same process, such as a browser and its web apps.
    pub also_ends: Vec<String>,
}

/// What the UI asks for.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum AppsCommand {
    /// The app's icon was clicked: bring it to the front, minimize it if it
    /// already is, or move on to its next window.
    Click { app: AppKey },
    /// Bring the window to the front, restoring it if it is minimized.
    Activate { window: WindowId },
    /// Minimize the window.
    Minimize { window: WindowId },
    /// Ask the window to close, as its close button would.
    Close { window: WindowId },
    /// Start the app: a new window of a running app, a pinned app that is
    /// not running, or an app picked in the launcher.
    Launch { app: AppKey },
    /// Pin a running app at `index` among the pins, or at the end.
    Pin {
        app: AppKey,
        #[serde(default)]
        index: Option<usize>,
    },
    /// Unpin an app.
    Unpin { app: AppKey },
    /// Move a pinned app to `index` among the pins.
    MovePin { app: AppKey, index: usize },
}

impl AppsCommand {
    /// Whether the command starts an app or changes the pins, rather than
    /// acting on a window (see [`RunningApps::resolve`]).
    #[must_use]
    pub fn is_app_command(&self) -> bool {
        matches!(
            self,
            Self::Launch { .. } | Self::Pin { .. } | Self::Unpin { .. } | Self::MovePin { .. }
        )
    }
}

/// A plain action on one window, for the Windows layer to carry out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowAction {
    Activate,
    Minimize,
    Close,
}

/// The listed windows and what the island knows about them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunningApps {
    /// In the order they first appeared.
    windows: Vec<WindowSnapshot>,
    foreground: Option<WindowId>,
    attention: HashSet<WindowId>,
    /// When each window was last in front, as a running count, so a click
    /// on an app brings back the window used last.
    last_active: HashMap<WindowId, u64>,
    activations: u64,
}

impl RunningApps {
    /// Records a new list of windows and the window in front. Returns
    /// `true` if what the island shows changed.
    ///
    /// Windows already listed keep their place; new ones are added at the
    /// end in the order given.
    pub fn update(&mut self, snapshot: Vec<WindowSnapshot>, foreground: Option<WindowId>) -> bool {
        let before = self.apps();

        let mut fresh: HashMap<WindowId, WindowSnapshot> =
            snapshot.iter().map(|w| (w.id, w.clone())).collect();
        let mut windows: Vec<WindowSnapshot> = self
            .windows
            .iter()
            .filter_map(|old| fresh.remove(&old.id))
            .collect();
        windows.extend(snapshot.into_iter().filter(|w| fresh.contains_key(&w.id)));
        self.windows = windows;

        let listed: HashSet<WindowId> = self.windows.iter().map(|w| w.id).collect();
        self.attention.retain(|id| listed.contains(id));
        self.last_active.retain(|id, _| listed.contains(id));

        self.foreground = foreground.filter(|id| listed.contains(id));
        if let Some(id) = self.foreground {
            self.attention.remove(&id);
            if self.last_active.get(&id) != Some(&self.activations) {
                self.activations += 1;
                self.last_active.insert(id, self.activations);
            }
        }

        self.apps() != before
    }

    /// Records that a window flashed to ask for attention. Returns `true`
    /// if this is new: the window is listed, not in front, and was not
    /// already asking.
    pub fn flash(&mut self, id: WindowId) -> bool {
        self.contains(id) && self.foreground != Some(id) && self.attention.insert(id)
    }

    /// Whether the window is listed.
    #[must_use]
    pub fn contains(&self, id: WindowId) -> bool {
        self.windows.iter().any(|w| w.id == id)
    }

    /// The app the window belongs to, if it is listed.
    #[must_use]
    pub fn app_of(&self, id: WindowId) -> Option<&AppKey> {
        self.windows.iter().find(|w| w.id == id).map(|w| &w.app)
    }

    /// The listed apps, in the order they first appeared.
    #[must_use]
    pub fn apps(&self) -> Vec<RunningApp> {
        let mut apps: Vec<RunningApp> = Vec::new();
        for window in &self.windows {
            let view = AppWindow {
                id: window.id,
                title: window.title.clone(),
                minimized: window.minimized,
                active: self.foreground == Some(window.id),
                attention: self.attention.contains(&window.id),
            };
            match apps.iter_mut().find(|app| app.id == window.app) {
                Some(app) => {
                    app.active |= view.active;
                    app.attention |= view.attention;
                    app.windows.push(view);
                }
                None => apps.push(RunningApp {
                    id: window.app.clone(),
                    name: window.app_name.clone(),
                    active: view.active,
                    attention: view.attention,
                    windows: vec![view],
                    can_end: false,
                    also_ends: Vec::new(),
                }),
            }
        }
        for app in &mut apps {
            app.can_end = self.to_end(&app.id).is_some();
            app.also_ends = self.sharing_process(&app.id);
        }
        apps
    }

    /// The windows whose processes to end to end `app`: all of its own.
    /// Returns `None` if the app is not listed, or if the process behind
    /// any of its windows is unknown or must keep running.
    #[must_use]
    pub fn to_end(&self, app: &AppKey) -> Option<Vec<WindowId>> {
        let windows: Vec<WindowId> = self
            .windows
            .iter()
            .filter(|w| &w.app == app)
            .map(|w| w.process.map(|_| w.id))
            .collect::<Option<_>>()?;
        (!windows.is_empty()).then_some(windows)
    }

    /// The names of the other listed apps with a window of one of `app`'s
    /// processes.
    fn sharing_process(&self, app: &AppKey) -> Vec<String> {
        let own: HashSet<u32> = self
            .windows
            .iter()
            .filter(|w| &w.app == app)
            .filter_map(|w| w.process)
            .collect();
        let mut names: Vec<String> = Vec::new();
        for window in &self.windows {
            if &window.app != app
                && window.process.is_some_and(|process| own.contains(&process))
                && !names.contains(&window.app_name)
            {
                names.push(window.app_name.clone());
            }
        }
        names
    }

    /// Whether `app` has listed windows.
    #[must_use]
    pub fn is_running(&self, app: &AppKey) -> bool {
        self.windows.iter().any(|w| &w.app == app)
    }

    /// Works out which window `command` acts on and how. Returns `None` if
    /// the app or window is not listed, so the UI can only act on windows
    /// the island shows, and for commands that do not act on a window
    /// (see [`AppsCommand::is_app_command`]).
    ///
    /// A click on an app works like a click on its taskbar button: a
    /// single window in front is minimized, a group in front moves on to
    /// its next window, and otherwise the window used last comes to the
    /// front.
    #[must_use]
    pub fn resolve(&self, command: &AppsCommand) -> Option<(WindowId, WindowAction)> {
        let listed = |id: WindowId| self.contains(id).then_some(id);
        match command {
            AppsCommand::Activate { window } => Some((listed(*window)?, WindowAction::Activate)),
            AppsCommand::Minimize { window } => Some((listed(*window)?, WindowAction::Minimize)),
            AppsCommand::Close { window } => Some((listed(*window)?, WindowAction::Close)),
            AppsCommand::Click { app } => self.click(app),
            AppsCommand::Launch { .. }
            | AppsCommand::Pin { .. }
            | AppsCommand::Unpin { .. }
            | AppsCommand::MovePin { .. } => None,
        }
    }

    fn click(&self, app: &AppKey) -> Option<(WindowId, WindowAction)> {
        let windows: Vec<WindowId> = self
            .windows
            .iter()
            .filter(|w| &w.app == app)
            .map(|w| w.id)
            .collect();
        let front = self
            .foreground
            .and_then(|id| windows.iter().position(|&w| w == id));
        match front {
            Some(_) if windows.len() == 1 => Some((windows[0], WindowAction::Minimize)),
            Some(index) => Some((windows[(index + 1) % windows.len()], WindowAction::Activate)),
            None => {
                // The first window wins a tie, so a group never used yet
                // opens on the window that appeared first.
                let recent = windows
                    .iter()
                    .copied()
                    .rev()
                    .max_by_key(|id| self.last_active.get(id).copied().unwrap_or(0))?;
                Some((recent, WindowAction::Activate))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(name: &str) -> AppKey {
        AppKey::from_path(&format!("C:\\Apps\\{name}.exe")).expect("key")
    }

    fn window(id: i64, app: &str, title: &str) -> WindowSnapshot {
        WindowSnapshot {
            id: WindowId(id),
            app: key(app),
            app_name: app.to_owned(),
            title: title.to_owned(),
            minimized: false,
            process: u32::try_from(id).ok(),
        }
    }

    fn names(apps: &RunningApps) -> Vec<(String, Vec<i64>)> {
        apps.apps()
            .into_iter()
            .map(|app| (app.name, app.windows.iter().map(|w| w.id.0).collect()))
            .collect()
    }

    fn plain() -> WindowTraits {
        WindowTraits {
            visible: true,
            ..WindowTraits::default()
        }
    }

    #[test]
    fn windows_own_processes_are_never_ended() {
        for path in [
            r"C:\Windows\explorer.exe",
            r"C:\WINDOWS\Explorer.EXE",
            r"C:\Windows\System32\ApplicationFrameHost.exe",
            r"C:\Windows\System32\dwm.exe",
            "explorer.exe",
            "",
        ] {
            assert!(!may_end(path), "{path}");
        }
        assert!(may_end(r"C:\Windows\System32\notepad.exe"));
        assert!(may_end(r"C:\explorer.exe\app.exe"));
    }

    #[test]
    fn an_app_is_ended_with_all_its_windows() {
        let mut apps = RunningApps::default();
        apps.update(
            vec![
                window(1, "a", "one"),
                window(2, "b", ""),
                window(3, "a", "two"),
            ],
            None,
        );
        assert_eq!(apps.to_end(&key("a")), Some(vec![WindowId(1), WindowId(3)]));
        assert_eq!(apps.to_end(&key("gone")), None);
        assert!(apps.apps().iter().all(|app| app.can_end));
    }

    #[test]
    fn an_app_with_a_process_to_keep_is_not_ended() {
        let mut apps = RunningApps::default();
        let kept = WindowSnapshot {
            process: None,
            ..window(2, "a", "")
        };
        apps.update(vec![window(1, "a", ""), kept, window(3, "b", "")], None);
        assert_eq!(apps.to_end(&key("a")), None);
        let can_end: Vec<bool> = apps.apps().iter().map(|app| app.can_end).collect();
        assert_eq!(can_end, [false, true]);
    }

    #[test]
    fn apps_in_the_same_process_are_named() {
        let mut apps = RunningApps::default();
        let web_app = |id| WindowSnapshot {
            process: Some(1),
            ..window(id, "web app", "")
        };
        apps.update(
            vec![
                window(1, "browser", ""),
                web_app(2),
                web_app(3),
                window(4, "other", ""),
            ],
            None,
        );
        let also: Vec<Vec<String>> = apps.apps().into_iter().map(|app| app.also_ends).collect();
        assert_eq!(also, [vec!["web app"], vec!["browser"], vec![]]);
    }

    #[test]
    fn lists_visible_unowned_app_windows() {
        assert!(plain().is_listed());
        for hidden in [
            WindowTraits {
                visible: false,
                ..plain()
            },
            WindowTraits {
                cloaked: true,
                ..plain()
            },
            WindowTraits {
                owned: true,
                ..plain()
            },
            WindowTraits {
                tool_window: true,
                ..plain()
            },
            WindowTraits {
                no_activate: true,
                ..plain()
            },
        ] {
            assert!(!hidden.is_listed(), "{hidden:?}");
        }
    }

    #[test]
    fn app_window_style_overrides_owner_and_tool_style() {
        let forced = WindowTraits {
            app_window: true,
            owned: true,
            tool_window: true,
            no_activate: true,
            ..plain()
        };
        assert!(forced.is_listed());
        assert!(
            !WindowTraits {
                cloaked: true,
                ..forced
            }
            .is_listed()
        );
        assert!(
            !WindowTraits {
                visible: false,
                ..forced
            }
            .is_listed()
        );
    }

    #[test]
    fn never_lists_the_desktop_or_taskbars() {
        assert!(
            !WindowTraits {
                shell: true,
                ..plain()
            }
            .is_listed()
        );
        assert!(
            !WindowTraits {
                shell: true,
                app_window: true,
                ..plain()
            }
            .is_listed()
        );
        assert!(is_shell_class("Progman"));
        assert!(is_shell_class("Shell_SecondaryTrayWnd"));
        assert!(!is_shell_class("CabinetWClass"));
    }

    #[test]
    fn app_keys_ignore_case_and_blanks() {
        assert_eq!(
            AppKey::from_path("C:\\Windows\\Notepad.exe"),
            AppKey::from_path("c:\\windows\\notepad.EXE")
        );
        assert_eq!(
            AppKey::from_aumid("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"),
            AppKey::from_aumid("microsoft.windowscalculator_8wekyb3d8bbwe!app")
        );
        assert_ne!(AppKey::from_aumid("a"), AppKey::from_path("a"));
        assert_eq!(AppKey::from_path("  "), None);
        assert_eq!(AppKey::from_aumid(""), None);
    }

    #[test]
    fn groups_windows_by_app_in_order_of_appearance() {
        let mut apps = RunningApps::default();
        assert!(apps.update(
            vec![
                window(1, "Editor", "a.txt"),
                window(2, "Browser", "News"),
                window(3, "Editor", "b.txt"),
            ],
            None,
        ));
        assert_eq!(
            names(&apps),
            vec![
                ("Editor".to_owned(), vec![1, 3]),
                ("Browser".to_owned(), vec![2])
            ]
        );
    }

    #[test]
    fn keeps_places_when_the_system_order_changes() {
        let mut apps = RunningApps::default();
        apps.update(vec![window(1, "A", ""), window(2, "B", "")], None);
        // Window lists come in z-order, which changes with every switch.
        assert!(!apps.update(vec![window(2, "B", ""), window(1, "A", "")], None));
        apps.update(
            vec![window(4, "C", ""), window(2, "B", ""), window(1, "A", "")],
            None,
        );
        assert_eq!(
            names(&apps),
            vec![
                ("A".to_owned(), vec![1]),
                ("B".to_owned(), vec![2]),
                ("C".to_owned(), vec![4])
            ]
        );
    }

    #[test]
    fn drops_closed_windows_and_empty_apps() {
        let mut apps = RunningApps::default();
        apps.update(vec![window(1, "A", ""), window(2, "B", "")], None);
        assert!(apps.update(vec![window(2, "B", "")], None));
        assert_eq!(names(&apps), vec![("B".to_owned(), vec![2])]);
        assert!(!apps.contains(WindowId(1)));
    }

    #[test]
    fn reports_title_and_minimize_changes() {
        let mut apps = RunningApps::default();
        apps.update(vec![window(1, "A", "one")], None);
        assert!(!apps.update(vec![window(1, "A", "one")], None));
        assert!(apps.update(vec![window(1, "A", "two")], None));
        let mut minimized = window(1, "A", "two");
        minimized.minimized = true;
        assert!(apps.update(vec![minimized], None));
        assert!(apps.apps()[0].windows[0].minimized);
    }

    #[test]
    fn marks_the_app_in_front() {
        let mut apps = RunningApps::default();
        apps.update(
            vec![window(1, "A", ""), window(2, "B", "")],
            Some(WindowId(2)),
        );
        let shown = apps.apps();
        assert!(!shown[0].active);
        assert!(shown[1].active && shown[1].windows[0].active);
        // The desktop or an unlisted window in front marks nothing.
        assert!(apps.update(
            vec![window(1, "A", ""), window(2, "B", "")],
            Some(WindowId(9))
        ));
        assert!(apps.apps().iter().all(|app| !app.active));
    }

    #[test]
    fn attention_lasts_until_the_window_is_opened() {
        let mut apps = RunningApps::default();
        let list = || vec![window(1, "A", ""), window(2, "B", "")];
        apps.update(list(), Some(WindowId(1)));
        assert!(apps.flash(WindowId(2)));
        assert!(!apps.flash(WindowId(2)), "already asking");
        assert!(apps.apps()[1].attention);
        assert!(!apps.update(list(), Some(WindowId(1))));
        assert!(apps.apps()[1].attention);
        assert!(apps.update(list(), Some(WindowId(2))));
        assert!(!apps.apps()[1].attention);
    }

    #[test]
    fn ignores_flashes_from_the_window_in_front_or_unlisted_ones() {
        let mut apps = RunningApps::default();
        apps.update(vec![window(1, "A", "")], Some(WindowId(1)));
        assert!(!apps.flash(WindowId(1)));
        assert!(!apps.flash(WindowId(7)));
    }

    #[test]
    fn closing_a_window_forgets_its_attention() {
        let mut apps = RunningApps::default();
        apps.update(vec![window(1, "A", "")], None);
        apps.flash(WindowId(1));
        apps.update(Vec::new(), None);
        apps.update(vec![window(1, "A", "")], None);
        assert!(!apps.apps()[0].attention);
    }

    #[test]
    fn clicking_an_app_in_the_background_brings_it_forward() {
        let mut apps = RunningApps::default();
        apps.update(
            vec![window(1, "A", ""), window(2, "B", "")],
            Some(WindowId(1)),
        );
        assert_eq!(
            apps.resolve(&AppsCommand::Click { app: key("B") }),
            Some((WindowId(2), WindowAction::Activate))
        );
    }

    #[test]
    fn clicking_the_app_in_front_minimizes_it() {
        let mut apps = RunningApps::default();
        apps.update(vec![window(1, "A", "")], Some(WindowId(1)));
        assert_eq!(
            apps.resolve(&AppsCommand::Click { app: key("A") }),
            Some((WindowId(1), WindowAction::Minimize))
        );
    }

    #[test]
    fn clicking_a_group_in_front_moves_to_its_next_window() {
        let mut apps = RunningApps::default();
        let list = || vec![window(1, "A", ""), window(2, "A", ""), window(3, "A", "")];
        apps.update(list(), Some(WindowId(2)));
        assert_eq!(
            apps.resolve(&AppsCommand::Click { app: key("A") }),
            Some((WindowId(3), WindowAction::Activate))
        );
        apps.update(list(), Some(WindowId(3)));
        assert_eq!(
            apps.resolve(&AppsCommand::Click { app: key("A") }),
            Some((WindowId(1), WindowAction::Activate))
        );
    }

    #[test]
    fn clicking_a_group_in_the_background_opens_the_window_used_last() {
        let mut apps = RunningApps::default();
        let list = || vec![window(1, "A", ""), window(2, "A", ""), window(3, "B", "")];
        apps.update(list(), None);
        assert_eq!(
            apps.resolve(&AppsCommand::Click { app: key("A") }),
            Some((WindowId(1), WindowAction::Activate)),
            "never used: the first window"
        );
        apps.update(list(), Some(WindowId(2)));
        apps.update(list(), Some(WindowId(1)));
        apps.update(list(), Some(WindowId(2)));
        apps.update(list(), Some(WindowId(3)));
        assert_eq!(
            apps.resolve(&AppsCommand::Click { app: key("A") }),
            Some((WindowId(2), WindowAction::Activate))
        );
    }

    #[test]
    fn acts_only_on_listed_windows_and_apps() {
        let mut apps = RunningApps::default();
        apps.update(vec![window(1, "A", "")], None);
        assert_eq!(
            apps.resolve(&AppsCommand::Close {
                window: WindowId(1)
            }),
            Some((WindowId(1), WindowAction::Close))
        );
        assert_eq!(
            apps.resolve(&AppsCommand::Minimize {
                window: WindowId(1)
            }),
            Some((WindowId(1), WindowAction::Minimize))
        );
        assert_eq!(
            apps.resolve(&AppsCommand::Close {
                window: WindowId(5)
            }),
            None
        );
        assert_eq!(
            apps.resolve(&AppsCommand::Activate {
                window: WindowId(5)
            }),
            None
        );
        assert_eq!(apps.resolve(&AppsCommand::Click { app: key("Z") }), None);
    }

    #[test]
    fn parses_commands_from_the_ui() {
        let parse = |s: &str| serde_json::from_str::<AppsCommand>(s).ok();
        assert_eq!(
            parse(r#"{"type":"click","app":"path:c:\\apps\\a.exe"}"#),
            Some(AppsCommand::Click { app: key("A") })
        );
        assert_eq!(
            parse(r#"{"type":"close","window":66052}"#),
            Some(AppsCommand::Close {
                window: WindowId(66052)
            })
        );
        assert_eq!(parse(r#"{"type":"kill","window":1}"#), None);
    }

    #[test]
    fn parses_launch_and_pin_commands() {
        let parse = |s: &str| serde_json::from_str::<AppsCommand>(s).ok();
        let app = r#""path:c:\\apps\\a.exe""#;
        assert_eq!(
            parse(&format!(r#"{{"type":"launch","app":{app}}}"#)),
            Some(AppsCommand::Launch { app: key("A") })
        );
        assert_eq!(
            parse(&format!(r#"{{"type":"pin","app":{app}}}"#)),
            Some(AppsCommand::Pin {
                app: key("A"),
                index: None
            })
        );
        assert_eq!(
            parse(&format!(r#"{{"type":"pin","app":{app},"index":2}}"#)),
            Some(AppsCommand::Pin {
                app: key("A"),
                index: Some(2)
            })
        );
        assert_eq!(
            parse(&format!(r#"{{"type":"unpin","app":{app}}}"#)),
            Some(AppsCommand::Unpin { app: key("A") })
        );
        assert_eq!(
            parse(&format!(r#"{{"type":"movePin","app":{app},"index":0}}"#)),
            Some(AppsCommand::MovePin {
                app: key("A"),
                index: 0
            })
        );
    }

    #[test]
    fn app_commands_never_resolve_to_a_window() {
        let mut apps = RunningApps::default();
        apps.update(vec![window(1, "A", "")], Some(WindowId(1)));
        assert!(apps.is_running(&key("A")));
        assert!(!apps.is_running(&key("B")));
        for command in [
            AppsCommand::Launch { app: key("A") },
            AppsCommand::Pin {
                app: key("A"),
                index: None,
            },
            AppsCommand::Unpin { app: key("A") },
            AppsCommand::MovePin {
                app: key("A"),
                index: 0,
            },
        ] {
            assert!(command.is_app_command());
            assert_eq!(apps.resolve(&command), None);
        }
        assert!(!AppsCommand::Click { app: key("A") }.is_app_command());
    }

    #[test]
    fn serializes_for_the_ui() {
        let mut apps = RunningApps::default();
        apps.update(vec![window(5, "A", "Doc")], Some(WindowId(5)));
        let json = serde_json::to_value(apps.apps()).expect("serialize");
        assert_eq!(
            json,
            serde_json::json!([{
                "id": "path:c:\\apps\\a.exe",
                "name": "A",
                "active": true,
                "attention": false,
                "windows": [{
                    "id": 5,
                    "title": "Doc",
                    "minimized": false,
                    "active": true,
                    "attention": false
                }],
                "canEnd": true,
                "alsoEnds": []
            }])
        );
    }
}
