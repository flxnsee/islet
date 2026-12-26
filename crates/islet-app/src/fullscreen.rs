//! Fullscreen awareness: hides the island while a fullscreen app or game is
//! in front of its monitor, and shows it again when that app leaves. The
//! setting `island.hideInFullscreen` turns this off.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use anyhow::Context as _;
use islet_core::fullscreen::{Foreground, FullscreenTracker, Visibility};
use islet_windows::fullscreen::{FullscreenEvent, FullscreenReport};
use islet_windows::region::OwnWindow;
use tauri::{AppHandle, Manager as _};

use crate::settings::Config;

/// How often to look again while the island is hidden behind a fullscreen
/// app whose closing the shell will not report.
const RECHECK: Duration = Duration::from_secs(1);

/// How often, and how many times, to look again after a fullscreen app
/// opened behind another window. Such a window, a splash screen or one that
/// is just closing, is gone within a moment.
const OPENING_RECHECK: Duration = Duration::from_millis(250);
const OPENING_RECHECKS: usize = 12;

/// Whether the island is hidden, shared by the shell's reports and the
/// recheck.
#[derive(Debug, Default)]
pub struct Fullscreen {
    tracker: Mutex<FullscreenTracker>,
    /// The number of the recheck that may run. It moves on when one starts,
    /// and when the shell sends a report or the fullscreen app has left, so
    /// any recheck before that stops.
    recheck: AtomicU64,
}

impl Fullscreen {
    fn record(&self, report: FullscreenReport) -> Option<Visibility> {
        tracing::debug!(?report, "fullscreen report");
        self.tracker
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .update(report.fullscreen, report.foreground)
    }

    /// Stops the recheck under way and returns the number of the next one.
    fn next_recheck(&self) -> u64 {
        self.recheck.fetch_add(1, Ordering::Relaxed) + 1
    }

    fn rechecking(&self, number: u64) -> bool {
        self.recheck.load(Ordering::Relaxed) == number
    }

    fn visibility(&self) -> Visibility {
        self.tracker
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .visibility()
    }

    /// Whether a fullscreen app may have opened without hiding the island,
    /// after the shell said that one did, or closed.
    fn may_have_missed(&self, opened: bool) -> bool {
        opened && self.visibility() == Visibility::Shown
    }
}

/// Starts following fullscreen apps and returns whether the island should
/// be visible right now.
///
/// Must be called on the main thread, which owns the island window.
///
/// # Errors
///
/// Returns an error if the shell's fullscreen notifications cannot be
/// subscribed to. The island then simply stays visible.
pub fn watch(app: &AppHandle, own: OwnWindow) -> anyhow::Result<(Visibility, bool)> {
    let handle = app.clone();
    let window = own.id();
    let registered = own
        .watch_fullscreen(move |event| {
            let report = match event {
                FullscreenEvent::Reported { report, .. } | FullscreenEvent::Restarted(report) => {
                    report
                }
                FullscreenEvent::AppBarsMoved => {
                    crate::dock::others_moved(&handle);
                    return;
                }
            };
            let state = handle.state::<Fullscreen>();
            state.next_recheck();
            if let Some(visibility) = state.record(report) {
                schedule(&handle, visibility);
            }
            match event {
                FullscreenEvent::Reported { opened, .. } => {
                    if state.may_have_missed(opened) {
                        recheck_every(&handle, OPENING_RECHECK, OPENING_RECHECKS);
                    }
                }
                FullscreenEvent::Restarted(_) => {
                    tracing::info!("following fullscreen apps again after explorer restarted");
                    crate::dock::registered_again(&handle, window);
                    if state.visibility() == Visibility::Hidden {
                        recheck_until_settled(&handle);
                    }
                }
                FullscreenEvent::AppBarsMoved => {}
            }
        })
        .context("failed to watch fullscreen apps")?;

    let state = app.state::<Fullscreen>();
    if !registered {
        tracing::warn!("waiting for Explorer before following fullscreen apps and docking");
        return Ok((Visibility::Shown, false));
    }
    let _ = state.record(own.fullscreen_now());
    let initial = state.visibility();
    if initial == Visibility::Hidden {
        recheck_until_settled(app);
    }
    Ok((wanted(app, initial), registered))
}

/// Shows or hides the island after the setting changed.
pub fn refresh(app: &AppHandle) {
    let visibility = app.state::<Fullscreen>().visibility();
    schedule(app, visibility);
}

/// An ordinary maximized window came to the front, so no fullscreen app is
/// there. Usually the shell has said so already. If it still takes the
/// window for a fullscreen one, this brings the island back, since the
/// shell may say nothing more until the app closes.
pub fn maximized_in_front(app: &AppHandle) {
    if app.state::<Fullscreen>().visibility() == Visibility::Shown {
        return;
    }
    let handle = app.clone();
    let scheduled = app.run_on_main_thread(move || {
        // The window may have gone fullscreen by now.
        match own_window(&handle) {
            Ok(own) if own.maximized_in_front() => {}
            Ok(_) => return,
            Err(err) => {
                tracing::warn!(error = format!("{err:#}"), "failed to recheck fullscreen");
                return;
            }
        }
        let state = handle.state::<Fullscreen>();
        let report = FullscreenReport {
            fullscreen: false,
            foreground: Foreground::App,
        };
        if let Some(visibility) = state.record(report) {
            state.next_recheck();
            apply(&handle, visibility);
        }
    });
    if let Err(err) = scheduled {
        tracing::warn!(error = %err, "failed to schedule the fullscreen recheck");
    }
}

/// Whether a fullscreen app hides the island right now.
pub fn hides_island(app: &AppHandle) -> bool {
    let visibility = app.state::<Fullscreen>().visibility();
    wanted(app, visibility) == Visibility::Hidden
}

/// What the island should do about `visibility` with the settings as they
/// are now.
fn wanted(app: &AppHandle, visibility: Visibility) -> Visibility {
    if app.state::<Config>().settings().island.hide_in_fullscreen {
        visibility
    } else {
        Visibility::Shown
    }
}

/// Shows or hides the island from the event loop. Doing it inside the
/// window procedure, where the shell's reports arrive, would re-enter it.
fn schedule(app: &AppHandle, visibility: Visibility) {
    let handle = app.clone();
    if let Err(err) = app.run_on_main_thread(move || apply(&handle, visibility)) {
        tracing::warn!(error = %err, "failed to schedule island visibility");
    }
}

/// The shell only reports a fullscreen app closing to appbars that saw it
/// open, so an island that starts hidden behind one, or was behind one when
/// Explorer restarted, would never hear about it. Look again every second
/// until the shell takes over or the app leaves. This only runs in that
/// rare case, so idle cost stays at zero.
fn recheck_until_settled(app: &AppHandle) {
    recheck_every(app, RECHECK, usize::MAX);
}

/// Looks again every `pause`, at most `times` times, until the island shows
/// or hides or the shell sends a report.
fn recheck_every(app: &AppHandle, pause: Duration, times: usize) {
    let app = app.clone();
    let number = app.state::<Fullscreen>().next_recheck();
    let spawned = thread::Builder::new()
        .name("islet-fullscreen-recheck".to_owned())
        .spawn(move || {
            for _ in 0..times {
                if !app.state::<Fullscreen>().rechecking(number) {
                    return;
                }
                thread::sleep(pause);
                let handle = app.clone();
                if app
                    .run_on_main_thread(move || recheck(&handle, number))
                    .is_err()
                {
                    // The event loop is gone, so the app is exiting.
                    return;
                }
            }
        });
    if let Err(err) = spawned {
        tracing::warn!(error = %err, "failed to start the fullscreen recheck");
    }
}

fn recheck(app: &AppHandle, number: u64) {
    let state = app.state::<Fullscreen>();
    if !state.rechecking(number) {
        return;
    }
    let own = match own_window(app) {
        Ok(own) => own,
        Err(err) => {
            tracing::warn!(error = format!("{err:#}"), "failed to recheck fullscreen");
            return;
        }
    };
    if let Some(visibility) = state.record(own.fullscreen_now()) {
        state.next_recheck();
        apply(app, visibility);
    }
}

fn apply(app: &AppHandle, visibility: Visibility) {
    let own = match own_window(app) {
        Ok(own) => own,
        Err(err) => {
            tracing::warn!(
                error = format!("{err:#}"),
                "failed to change island visibility"
            );
            return;
        }
    };
    match wanted(app, visibility) {
        Visibility::Hidden => {
            tracing::info!("fullscreen app in front, hiding the island");
            own.hide();
            crate::webview::set_seen(app, false, |_| {});
        }
        Visibility::Shown => {
            tracing::info!("showing the island");
            // The window shows once the web view knows it is seen again.
            if !crate::webview::set_seen(app, true, show_without_focus) {
                own.show_without_focus();
            }
        }
    }
    // A fullscreen app gets every key, the launcher's shortcut too.
    crate::shortcut::refresh(app);
}

fn show_without_focus(app: &AppHandle) {
    match own_window(app) {
        Ok(own) => own.show_without_focus(),
        Err(err) => tracing::warn!(error = format!("{err:#}"), "failed to show the island"),
    }
}

/// The native handle cannot cross threads, so look the window up again.
fn own_window(app: &AppHandle) -> anyhow::Result<OwnWindow> {
    crate::window::island_window(app).and_then(|window| crate::window::own_window(&window))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_again_only_if_an_opened_app_did_not_hide_the_island() {
        let state = Fullscreen::default();
        let report = |fullscreen| FullscreenReport {
            fullscreen,
            foreground: Foreground::App,
        };
        // Another window was in front as the fullscreen app opened.
        assert_eq!(state.record(report(false)), None);
        assert!(state.may_have_missed(true));
        assert!(!state.may_have_missed(false), "one closed");

        // The next look finds the app itself.
        assert_eq!(state.record(report(true)), Some(Visibility::Hidden));
        assert!(!state.may_have_missed(true));
    }
}
