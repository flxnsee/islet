//! Updating Islet in place, so nobody has to download it again for every
//! release.
//!
//! Releases since the updater was added carry `latest.json`, which names the newest
//! version and where its installer is, with a signature made with the
//! release key. The public half of that key is in `tauri.conf.json`, so
//! only an installer the release workflow signed is ever run.
//!
//! Islet looks for a newer version a minute after it starts and then every
//! few hours, unless the settings say not to, and the user can also ask in
//! the settings. It only says what it found: installing waits until the
//! user asks, since it needs an administrator and Islet quits for it. The
//! installer starts Islet again once it is done.
//!
//! A portable copy is not installed, and the installer would put a second
//! copy in Program Files. It looks for updates all the same, but getting
//! one opens the release page, where the new `.zip` is.
//!
//! A UI calls `update_state` once when it loads, and hears of every change
//! as the `update-changed` event.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime};

use islet_core::update::{self, UpdateState};
use semver::Version;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter as _, Manager as _, State};
use tauri_plugin_updater::{Update, Updater, UpdaterExt as _};

use crate::settings::Config;

/// Name of the event that carries an [`UpdatePayload`] to the UI.
pub const UPDATE_CHANGED: &str = "update-changed";

/// How long after starting Islet first looks, so it does not slow down
/// signing in.
const FIRST_CHECK: Duration = Duration::from_secs(60);

/// How long Islet waits after a look that worked before the next one.
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// How often the waiting thread wakes to see if a look is due. It goes by
/// the wall clock, which keeps counting while the PC sleeps. A look that
/// failed is made again this soon, since Islet often starts before the
/// network does.
const NAP: Duration = Duration::from_secs(10 * 60);

/// What the UI receives about updates.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePayload {
    /// Increases with every change; the UI ignores anything older than
    /// what it has.
    revision: u64,
    /// The version running now.
    current: &'static str,
    /// Whether this copy is portable, so an update is downloaded by hand.
    portable: bool,
    state: UpdateState,
}

/// Where Islet stands with updates.
#[derive(Default)]
pub struct Updates {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    revision: u64,
    state: UpdateState,
    /// The newer version the last check found, ready to install.
    found: Option<Update>,
}

impl Updates {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        // Only whole values are ever stored, so a panic elsewhere cannot
        // leave this half written.
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Inner {
    fn payload(&self) -> UpdatePayload {
        UpdatePayload {
            revision: self.revision,
            current: env!("CARGO_PKG_VERSION"),
            portable: crate::folders::portable().is_some(),
            state: self.state.clone(),
        }
    }
}

/// Moves to `state` and tells the UI, if it is new.
fn set(app: &AppHandle, state: UpdateState) {
    let updates = app.state::<Updates>();
    let payload = {
        let mut inner = updates.lock();
        if inner.state == state {
            return;
        }
        inner.state = state;
        inner.revision += 1;
        inner.payload()
    };
    tracing::debug!(state = ?payload.state, "update state changed");
    if let Err(err) = app.emit(UPDATE_CHANGED, payload) {
        tracing::warn!(error = %err, "failed to send the update state to the ui");
    }
}

/// Looks for a newer version now and then, from a thread of its own. Not
/// in a development build, which no installer can replace.
pub fn start(app: &AppHandle) {
    if tauri::is_dev() {
        return;
    }
    let app = app.clone();
    let spawned = thread::Builder::new()
        .name("update-check".to_owned())
        .spawn(move || {
            thread::sleep(FIRST_CHECK);
            let mut due = SystemTime::now();
            loop {
                if SystemTime::now() >= due
                    && app.state::<Config>().settings().updates.check
                    && tauri::async_runtime::block_on(check(&app, false))
                {
                    due = SystemTime::now() + EVERY;
                }
                thread::sleep(NAP);
            }
        });
    if let Err(err) = spawned {
        tracing::warn!(error = %err, "updates are not looked for by themselves");
    }
}

/// Looks for a newer version. `asked` says the user asked to, which shows
/// the check under way and a check that failed. Returns whether it got an
/// answer, or need not ask because an update is being looked at already.
async fn check(app: &AppHandle, asked: bool) -> bool {
    if app.state::<Updates>().lock().state.busy() {
        return true;
    }
    if asked {
        set(app, UpdateState::Checking);
    }
    let found = find_update(app).await;
    let answered = found.is_ok();
    let updates = app.state::<Updates>();
    let next = {
        let mut inner = updates.lock();
        match found {
            Ok(found) => {
                let newest = found.as_ref().map(|update| update.version.clone());
                tracing::info!(newest = newest.as_deref(), "looked for updates");
                let next = inner.state.checked(newest);
                // A download under way keeps the version it started with.
                if next.version() == found.as_ref().map(|update| update.version.as_str()) {
                    inner.found = found;
                }
                next
            }
            Err(err) => {
                tracing::warn!(error = %err, "failed to look for updates");
                inner.state.check_failed(err, asked)
            }
        }
    };
    set(app, next);
    answered
}

/// Older releases such as v0.2.0 have no update manifest. The plugin also
/// reports ReleaseNotFound for other HTTP errors, so only report success
/// after confirming the published version independently.
async fn find_update(app: &AppHandle) -> Result<Option<Update>, String> {
    match updater(app)?.check().await {
        Err(tauri_plugin_updater::Error::ReleaseNotFound) => {
            confirm_current(&app.package_info().version)
                .await
                .map_err(|err| err.to_string())?;
            Ok(None)
        }
        result => result.map_err(|err| err.to_string()),
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
}

async fn confirm_current(current: &Version) -> anyhow::Result<()> {
    let release = reqwest::Client::builder()
        .user_agent(concat!("Islet/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(10))
        .build()?
        .get("https://api.github.com/repos/flxnsee/islet/releases/latest")
        .send()
        .await?
        .error_for_status()?
        .json::<Release>()
        .await?;
    check_tag(current, &release.tag_name)
}

/// A tag alone never authorizes a download. A newer release still needs
/// the updater's signed package information before we can offer it.
fn check_tag(current: &Version, tag: &str) -> anyhow::Result<()> {
    let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag))?;
    anyhow::ensure!(
        !version.cmp_precedence(current).is_gt(),
        "Islet {version} is newer, but its update manifest is unavailable"
    );
    Ok(())
}

/// The updater, set to put the taskbar back before the installer starts.
fn updater(app: &AppHandle) -> Result<Updater, String> {
    let handle = app.clone();
    app.updater_builder()
        .on_before_exit(move || {
            // Islet quits for the installer without a `RunEvent::Exit`, so
            // undo what it changed in Windows here, as on any way out.
            tracing::info!("quitting for the installer");
            crate::taskbar::end();
            crate::tray_icons::end(&handle);
            handle.cleanup_before_exit();
        })
        .build()
        .map_err(|err| err.to_string())
}

/// Downloads the newer version and starts its installer, which quits
/// Islet. Looks for one first if no check found one yet. A portable copy
/// opens the release page instead.
async fn install(app: &AppHandle) -> Result<(), String> {
    let updates = app.state::<Updates>();
    let found = {
        let inner = updates.lock();
        if inner.state.busy() {
            return Ok(());
        }
        inner.found.clone()
    };
    let update = match found {
        Some(update) => update,
        None => {
            check(app, true).await;
            let found = updates.lock().found.clone();
            found.ok_or_else(|| "no newer version to install".to_owned())?
        }
    };

    let version = update.version.clone();
    if crate::folders::portable().is_some() {
        tracing::info!(version, "portable: opening the release page of the update");
        return crate::whats_new::open_release_notes(&version);
    }
    tracing::info!(version, "downloading the update");
    set(
        app,
        UpdateState::Downloading {
            version: version.clone(),
            percent: None,
        },
    );
    let mut done = 0_u64;
    let bytes = update
        .download(
            |chunk, total| {
                done = done.saturating_add(u64::try_from(chunk).unwrap_or(u64::MAX));
                set(
                    app,
                    UpdateState::Downloading {
                        version: version.clone(),
                        percent: update::percent(done, total),
                    },
                );
            },
            || {},
        )
        .await;
    let fail = |err: String| {
        tracing::warn!(error = %err, version, "failed to install the update");
        set(
            app,
            UpdateState::Failed {
                version: Some(version.clone()),
                error: err.clone(),
            },
        );
        err
    };
    let bytes = bytes.map_err(|err| fail(err.to_string()))?;

    set(
        app,
        UpdateState::Installing {
            version: version.clone(),
        },
    );
    // Only returns if the installer did not start: otherwise Islet quits.
    update.install(bytes).map_err(|err| fail(err.to_string()))
}

/// Returns where Islet stands with updates.
#[tauri::command]
pub fn update_state(updates: State<'_, Updates>) -> UpdatePayload {
    updates.lock().payload()
}

/// Looks for a newer version, at the user's request.
#[tauri::command]
pub async fn check_for_update(app: AppHandle) {
    check(&app, true).await;
}

/// Installs the newer version, which quits Islet and starts it again.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    install(&app).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_manifest_only_succeeds_for_a_known_current_or_older_release() {
        let current = Version::new(0, 2, 0);
        for tag in ["v0.2.0", "0.2.0", "v0.1.9", "v0.2.0-beta.1"] {
            assert!(check_tag(&current, tag).is_ok(), "{tag}");
        }
        for tag in ["v0.2.1", "v0.10.0", "latest", ""] {
            assert!(check_tag(&current, tag).is_err(), "{tag}");
        }
    }
}
