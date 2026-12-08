//! The launcher's list of installed apps.
//!
//! The Windows layer reads every entry of the shell's Apps folder, the
//! same list Start shows under "All apps", and hands them to [`catalog`].
//! It keeps what a launcher should offer: apps with a name, once each,
//! sorted by name. Help files, web links and uninstallers that many
//! installers also put in Start are left out.
//!
//! Searching the list happens in the UI, on every keystroke, so typing
//! never waits for a round trip.

use std::collections::HashSet;

use serde::Serialize;

use crate::apps::AppKey;

/// File types that installers put in Start next to their app, which are
/// documents or links rather than apps.
const NOT_APPS: &[&str] = &[
    ".chm", ".htm", ".html", ".ini", ".log", ".md", ".pdf", ".rtf", ".txt", ".url", ".xml",
];

/// Names of entries that remove an app rather than start one, as
/// lowercase prefixes.
const UNINSTALLERS: &[&str] = &["uninstall ", "uninstall:", "remove "];

/// One entry of the shell's Apps folder, as the Windows layer read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppsFolderEntry {
    /// The entry's name in the Apps folder: an AppUserModelID such as
    /// `Microsoft.WindowsCalculator_8wekyb3d8bbwe!App`, or a path for a
    /// desktop app without one. Starting `shell:AppsFolder\<id>` starts it.
    pub id: String,
    /// The name Start shows, such as "Calculator".
    pub name: String,
}

/// An installed app, as the launcher shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledApp {
    /// The key the launcher starts the app and loads its icon with.
    pub id: AppKey,
    pub name: String,
}

/// Whether the entry starts an app, rather than opening a document, a web
/// link or an uninstaller.
#[must_use]
pub fn is_app(entry: &AppsFolderEntry) -> bool {
    let id = entry.id.trim().to_lowercase();
    if id.is_empty() || id.starts_with("http:") || id.starts_with("https:") {
        return false;
    }
    if NOT_APPS.iter().any(|ext| id.ends_with(ext)) {
        return false;
    }
    let name = entry.name.trim().to_lowercase();
    !name.is_empty() && !UNINSTALLERS.iter().any(|prefix| name.starts_with(prefix))
}

/// The apps the launcher offers: entries that start an app, each once,
/// sorted by name without regard to case.
///
/// An app listed twice under the same id keeps its first name. Two apps
/// with the same name both stay, since they are different apps.
#[must_use]
pub fn catalog(entries: Vec<AppsFolderEntry>) -> Vec<(InstalledApp, AppsFolderEntry)> {
    let mut seen = HashSet::new();
    let mut apps: Vec<(InstalledApp, AppsFolderEntry)> = entries
        .into_iter()
        .filter(is_app)
        .filter_map(|entry| {
            let id = AppKey::from_aumid(&entry.id)?;
            seen.insert(id.clone()).then(|| {
                let app = InstalledApp {
                    id,
                    name: entry.name.trim().to_owned(),
                };
                (app, entry)
            })
        })
        .collect();
    apps.sort_by_cached_key(|(app, _)| (app.name.to_lowercase(), app.id.clone()));
    apps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, name: &str) -> AppsFolderEntry {
        AppsFolderEntry {
            id: id.to_owned(),
            name: name.to_owned(),
        }
    }

    fn names(entries: Vec<AppsFolderEntry>) -> Vec<String> {
        catalog(entries)
            .into_iter()
            .map(|(app, _)| app.name)
            .collect()
    }

    #[test]
    fn keeps_apps_and_drops_documents_links_and_uninstallers() {
        assert!(is_app(&entry(
            "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
            "Calculator"
        )));
        assert!(is_app(&entry(
            "{6D809377-6AF0-444B-8957-A3773F02200E}\\Editor\\editor.exe",
            "Editor"
        )));
        assert!(!is_app(&entry("C:\\Apps\\Editor\\README.TXT", "Read me")));
        assert!(!is_app(&entry("C:\\Apps\\Editor\\help.chm", "Editor Help")));
        assert!(!is_app(&entry("https://example.com/", "Editor website")));
        assert!(!is_app(&entry(
            "C:\\Apps\\Editor\\unins000.exe",
            "Uninstall Editor"
        )));
        assert!(!is_app(&entry(" ", "Blank")));
        assert!(!is_app(&entry("C:\\Apps\\a.exe", "  ")));
    }

    #[test]
    fn sorts_by_name_without_case_and_drops_repeats() {
        let list = names(vec![
            entry("C:\\Apps\\zip.exe", "zip"),
            entry("C:\\Apps\\b.exe", "Browser"),
            entry("C:\\Apps\\a.exe", "  archive  "),
            entry("c:\\apps\\B.EXE", "Browser again"),
        ]);
        assert_eq!(list, ["archive", "Browser", "zip"]);
    }

    #[test]
    fn keeps_different_apps_with_the_same_name() {
        let list = catalog(vec![
            entry("C:\\Apps\\one\\tool.exe", "Tool"),
            entry("C:\\Apps\\two\\tool.exe", "Tool"),
        ]);
        assert_eq!(list.len(), 2);
        assert_ne!(list[0].0.id, list[1].0.id);
    }

    #[test]
    fn keeps_the_entry_to_start_each_app_with() {
        let list = catalog(vec![entry(
            "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
            "Calculator",
        )]);
        let (app, entry) = &list[0];
        assert_eq!(
            Some(&app.id),
            AppKey::from_aumid("microsoft.windowscalculator_8wekyb3d8bbwe!app").as_ref()
        );
        assert_eq!(entry.id, "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App");
    }

    #[test]
    fn serializes_for_the_ui() {
        let list = catalog(vec![entry("Some.App_123!App", "Some App")]);
        assert_eq!(
            serde_json::to_value(&list[0].0).expect("serialize"),
            serde_json::json!({ "id": "aumid:some.app_123!app", "name": "Some App" })
        );
    }
}
