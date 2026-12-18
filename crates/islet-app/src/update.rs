//! Updating Islet in place, so nobody has to download it again for every
//! release.
//!
//! Releases since the updater was added carry `latest.json`, which names the newest
//! version and where its installer is, with a signature made with the
//! release key. The public half of that key is in `tauri.conf.json`, so
//! only an installer the release workflow signed is ever run.
//!
//! Islet looks for a newer version soon after it starts and then every few
//! minutes, so a release is found shortly after it is published, unless
//! the settings say not to. The user can also ask in the settings. Each
//! look reads one small file. It only says what it found: installing waits
//! until the user asks, since it needs an administrator and Islet quits
//! for it. The installer starts Islet again once it is done.
//!
//! A portable copy is not installed, and the installer would put a second
//! copy in Program Files. It looks for updates all the same, but getting
//! one opens the release page, where the new `.zip` is.
//!
//! A UI calls `update_state` once when it loads, and hears of every change
//! as the `update-changed` event.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use islet_core::update::{self, UpdateState};
use semver::Version;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter as _, Manager as _, State};
use tauri_plugin_updater::{Update, Updater, UpdaterExt as _};

use crate::settings::Config;

/// Name of the event that carries an [`UpdatePayload`] to the UI.
pub const UPDATE_CHANGED: &str = "update-changed";

/// How long after starting Islet first looks, so the look does not compete
/// with the island showing for the first time.
const FIRST_CHECK: Duration = Duration::from_secs(10);

/// Retry on the same schedule if the network was unavailable.
const EVERY: Duration = Duration::from_secs(5 * 60);

/// A stalled manifest request must not block later checks.
const CHECK_TIMEOUT: Duration = Duration::from_secs(15);
/// Allow slow transfers, but release the retry button if progress stops.
const READ_TIMEOUT: Duration = Duration::from_secs(30);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(15 * 60);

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
    /// Claim the download before releasing the lock to the other window.
    fn begin_download(&mut self, version: &str) -> Option<UpdatePayload> {
        if self.state.busy() {
            return None;
        }
        self.set(UpdateState::Downloading {
            version: version.to_owned(),
            percent: None,
        })
    }

    /// Record the result only if no newer check or download took over.
    fn finish_check(
        &mut self,
        revision: u64,
        result: Result<Option<Update>, String>,
        asked: bool,
    ) -> Option<UpdatePayload> {
        if self.revision != revision {
            return None;
        }
        let next = match result {
            Ok(found) => {
                let newest = found.as_ref().map(|update| update.version.clone());
                tracing::debug!(newest = newest.as_deref(), "looked for updates");
                self.found = found;
                self.state.checked(newest)
            }
            Err(err) => {
                tracing::warn!(error = %err, "failed to look for updates");
                self.state.check_failed(err, asked)
            }
        };
        self.set(next)
    }

    fn set(&mut self, state: UpdateState) -> Option<UpdatePayload> {
        if self.state == state {
            return None;
        }
        self.state = state;
        self.revision += 1;
        Some(self.payload())
    }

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
    let payload = app.state::<Updates>().lock().set(state);
    emit(app, payload);
}

fn emit(app: &AppHandle, payload: Option<UpdatePayload>) {
    let Some(payload) = payload else { return };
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
            loop {
                if app.state::<Config>().settings().updates.check {
                    tauri::async_runtime::block_on(check(&app, false));
                }
                thread::sleep(EVERY);
            }
        });
    if let Err(err) = spawned {
        tracing::warn!(error = %err, "updates are not looked for by themselves");
    }
}

/// Looks for a newer version. `asked` says the user asked to, which shows
/// the check under way and a check that failed. Does nothing while an
/// update is being downloaded or installed.
async fn check(app: &AppHandle, asked: bool) {
    let updates = app.state::<Updates>();
    let (revision, payload) = {
        let mut inner = updates.lock();
        if inner.state.busy() {
            return;
        }
        let payload = if asked {
            inner.set(UpdateState::Checking)
        } else {
            None
        };
        (inner.revision, payload)
    };
    emit(app, payload);
    let found = find_update(app).await;
    let payload = updates.lock().finish_check(revision, found, asked);
    emit(app, payload);
}

/// Older releases such as v0.2.0 have no update manifest. The plugin also
/// reports ReleaseNotFound for other HTTP errors, so only report success
/// after confirming the published version independently.
async fn find_update(app: &AppHandle) -> Result<Option<Update>, String> {
    match updater(app)?.check().await {
        Ok(Some(mut update)) => {
            // The plugin does not copy the manifest timeout to the download.
            update.timeout = Some(DOWNLOAD_TIMEOUT);
            Ok(Some(update))
        }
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

/// Windows can still refuse to launch the installer after this callback.
/// Keep the windows and their resources alive so they can show the error.
fn updater(app: &AppHandle) -> Result<Updater, String> {
    let handle = app.clone();
    app.updater_builder()
        .timeout(CHECK_TIMEOUT)
        .configure_client(|client| client.read_timeout(READ_TIMEOUT))
        .on_before_exit(move || {
            // Success exits without RunEvent::Exit. Return both shell
            // reservations while the tray host still forwards messages.
            tracing::info!("starting the installer");
            crate::taskbar::pause();
            crate::dock::pause();
            crate::tray_icons::end(&handle);
            crate::tray::hide(&handle);
        })
        .build()
        .map_err(|err| err.to_string())
}

/// Downloads the newer version and starts its installer, which quits
/// Islet. Looks for one first if no check found one yet. A portable copy
/// opens the release page instead.
async fn install(app: &AppHandle) -> Result<(), String> {
    let updates = app.state::<Updates>();
    if updates.lock().found.is_none() {
        check(app, true).await;
    }
    let (update, payload) = {
        let mut inner = updates.lock();
        let Some(update) = inner.found.clone() else {
            // A check already reported the error or that we're up to date.
            return Ok(());
        };
        if crate::folders::portable().is_some() {
            if inner.state.busy() {
                return Ok(());
            }
            drop(inner);
            tracing::info!(
                version = update.version,
                "portable: opening the release page of the update"
            );
            return crate::whats_new::open_release_notes(&update.version);
        }
        let Some(payload) = inner.begin_download(&update.version) else {
            return Ok(());
        };
        (update, payload)
    };
    emit(app, Some(payload));
    let version = update.version.clone();
    tracing::info!(version, "downloading the update");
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
    update.install(bytes).map_err(|err| {
        crate::taskbar::resume(app);
        crate::dock::resume(app);
        crate::tray_icons::refresh(app);
        crate::tray::refresh(app);
        fail(err.to_string())
    })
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
    fn only_one_window_can_start_a_download_and_failure_allows_retry() {
        let updates = Updates::default();
        let version = "0.6.0";
        updates.lock().set(UpdateState::Available {
            version: version.into(),
        });
        let start = std::sync::Barrier::new(2);
        let claim = || {
            start.wait();
            updates.lock().begin_download(version).is_some()
        };
        thread::scope(|scope| {
            let other = scope.spawn(claim);
            assert_ne!(claim(), other.join().expect("second window"));
        });
        let mut inner = updates.lock();
        assert_eq!(inner.revision, 2);
        inner.set(UpdateState::Installing {
            version: version.into(),
        });
        assert!(inner.begin_download(version).is_none());
        inner.set(UpdateState::Failed {
            version: Some(version.into()),
            error: "installer did not start".into(),
        });
        assert!(inner.begin_download(version).is_some());
    }

    #[test]
    fn background_results_cannot_replace_a_manual_check_or_download() {
        let mut inner = Inner::default();
        let revision = inner.revision;
        for state in [
            UpdateState::Checking,
            UpdateState::Downloading {
                version: "0.6.0".to_owned(),
                percent: None,
            },
        ] {
            inner.set(state.clone());
            assert!(inner.finish_check(revision, Ok(None), false).is_none());
            assert!(
                inner
                    .finish_check(revision, Err("offline".to_owned()), false)
                    .is_none()
            );
            assert_eq!(inner.state, state);
        }
    }

    #[test]
    fn repeated_checks_and_offline_retries_do_not_send_another_event() {
        let mut inner = Inner::default();
        assert!(inner.finish_check(0, Ok(None), false).is_some());
        assert!(inner.finish_check(1, Ok(None), false).is_none());
        assert!(
            inner
                .finish_check(1, Err("offline".to_owned()), false)
                .is_none()
        );
        assert_eq!(inner.revision, 1);
        assert_eq!(inner.state, UpdateState::UpToDate);
    }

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
