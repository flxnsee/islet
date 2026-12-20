//! Taskbar takeover: auto-hides the native taskbar while Islet runs, and
//! puts back the user's own setting when Islet exits, panics or the
//! session ends. After a crash or a forced kill, the next launch finds the
//! saved setting and starts from it (see `islet_core::taskbar`).
//!
//! The setting `taskbar.takeOver` turns this off, also while Islet runs.
//! With it off, Islet leaves the taskbar alone, and only puts back what an
//! earlier run could not.
//!
//! With `taskbar.hideCompletely` on as well, the taskbar's windows are
//! hidden, so it does not slide in from its edge either (see
//! `islet_windows::taskbar_hide`). The saved state says so before they
//! are, since only Islet shows them again.
//!
//! Other Islets in the session, such as a second build with a config
//! folder of its own, share the takeover (see
//! `islet_windows::taskbar_share`): a later one keeps the state the first
//! one found, and only the last one to let go puts the taskbar back.

use std::path::Path;
use std::sync::{Mutex, PoisonError, TryLockError};
use std::thread;

use islet_core::settings::TaskbarSettings;
use islet_core::taskbar::{
    self, SavedTaskbar, Startup, TaskbarState, TaskbarStore, TaskbarStoreError,
};
use islet_windows::taskbar::{self as native, TaskbarEvent};
use islet_windows::taskbar_hide::{TaskbarHider, show_taskbars};
use islet_windows::taskbar_share::{TakeoverHold, TakeoverLock};
use tauri::{AppHandle, Manager as _};

use crate::settings::Config;

/// Name of the saved taskbar state in the app's config folder.
const TASKBAR_FILE: &str = "taskbar.json";

/// A takeover in progress.
#[derive(Debug)]
struct Takeover {
    /// The user's own taskbar state, put back at the end.
    original: TaskbarState,
    store: TaskbarStore,
    /// Tells other Islets that this one holds the taskbar, or `None` if
    /// the takeover could not be shared.
    hold: Option<TakeoverHold>,
    /// Keeps the taskbar from sliding in, while that is turned on.
    hider: Option<TaskbarHider>,
}

impl Takeover {
    /// Hides the taskbar completely, or lets it slide in again.
    fn set_hidden(&mut self, hidden: bool) {
        if hidden == self.hider.is_some() {
            return;
        }
        if !hidden {
            self.hider = None;
            if let Err(err) = self.record(false) {
                tracing::warn!(error = %err, "failed to save that the taskbar is back");
            }
            tracing::info!("the taskbar slides in again");
            return;
        }
        // Saved first: after a crash, only the next launch shows it again.
        // If that run crashed too, the taskbar may be hidden already, so
        // it is shown if this fails.
        if let Err(err) = self.record(true) {
            tracing::warn!(error = %err, "the taskbar still slides in");
            show_taskbars();
            return;
        }
        match TaskbarHider::start() {
            Ok(hider) => {
                self.hider = Some(hider);
                tracing::info!("hid the taskbar completely");
            }
            Err(err) => {
                tracing::warn!(error = %err, "the taskbar still slides in");
                show_taskbars();
            }
        }
    }

    fn record(&self, hidden: bool) -> Result<(), TaskbarStoreError> {
        self.store.save(SavedTaskbar {
            original: self.original,
            hidden,
        })
    }
}

/// Whether the taskbar is taken over and whether it should be: one
/// global, so the panic hook can reach it from any thread.
#[derive(Debug)]
struct Control {
    /// Where the user's own state is saved, set at startup.
    store: Option<TaskbarStore>,
    /// The `taskbar` settings.
    wanted: TaskbarSettings,
    active: Option<Takeover>,
    /// The installer may still fail to start. A real exit always wins.
    paused: bool,
    /// Set once Islet is on its way out, so a takeover that was still
    /// starting does not begin after the taskbar was put back.
    ended: bool,
}

/// The settings that leave the taskbar to Windows.
const LEFT_ALONE: TaskbarSettings = TaskbarSettings {
    take_over: false,
    hide_completely: false,
};

static CONTROL: Mutex<Control> = Mutex::new(Control {
    store: None,
    wanted: LEFT_ALONE,
    active: None,
    paused: false,
    ended: false,
});

/// Takes over the taskbar if the settings say so, puts back what an
/// earlier run could not, and follows Explorer restarts and the end of the
/// session. If anything fails, the taskbar is left as it is.
///
/// Must be called on the main thread, which owns the island window. The
/// taskbar itself changes on a thread of its own.
pub fn start(app: &AppHandle, config: &Config) {
    let Some(dir) = &config.dir else {
        // Without a place to save the user's setting, it could not be put
        // back after a crash.
        tracing::warn!("no config folder: the taskbar is left as it is");
        return;
    };
    {
        let mut control = lock();
        control.store = Some(TaskbarStore::new(dir.join(TASKBAR_FILE)));
        control.wanted = config.settings().taskbar;
    }
    install_panic_hook();
    watch(app);
    // Explorer takes a moment to apply the change, which the island does
    // not have to wait for.
    spawn("taskbar-takeover", follow_setting);
}

/// Puts back what an earlier run could not, from the state saved in
/// `dir`, without taking over the taskbar.
pub fn put_back(dir: &Path) {
    let mut control = lock();
    control.store = Some(TaskbarStore::new(dir.join(TASKBAR_FILE)));
    control.wanted = LEFT_ALONE;
    begin(&mut control);
}

/// Takes over the taskbar or gives it back, after the setting changed.
pub fn refresh(app: &AppHandle) {
    note_setting(&CONTROL, || app.state::<Config>().settings().taskbar);
    spawn("taskbar-setting", follow_setting);
}

/// Remembers the setting. It is read only once it is this call's turn, so
/// that of two quick changes the one that ends last does not bring back
/// the older setting.
fn note_setting(control: &Mutex<Control>, read: impl FnOnce() -> TaskbarSettings) {
    let mut control = control.lock().unwrap_or_else(PoisonError::into_inner);
    control.wanted = read();
}

/// Brings the taskbar in line with the setting as it is now, so however
/// many changes are still waiting, the last one counts.
fn follow_setting() {
    let mut control = lock();
    if control.active.is_some() && !control.wanted.take_over {
        release(&mut control);
    } else {
        begin(&mut control);
        follow_hidden(&mut control);
    }
}

/// Hides a taskbar that is taken over, or lets it slide in, as the
/// setting says.
fn follow_hidden(control: &mut Control) {
    let hidden = control.wanted.hides_completely();
    if let Some(takeover) = &mut control.active {
        takeover.set_hidden(hidden);
    }
}

/// Puts back the user's own taskbar state if the taskbar is taken over.
/// Safe to call more than once.
pub fn end() {
    end_with(&mut lock());
}

/// Give the taskbar back while Windows starts the installer.
pub fn pause() {
    let mut control = lock();
    control.paused = true;
    release(&mut control);
}

/// Follow the latest setting again if the installer could not start.
pub fn resume(app: &AppHandle) {
    lock().paused = false;
    refresh(app);
}

fn lock() -> std::sync::MutexGuard<'static, Control> {
    CONTROL.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Makes the startup decision, unless a takeover is already in progress.
fn begin(control: &mut Control) {
    if control.active.is_some() || control.ended || control.paused {
        return;
    }
    let Some(store) = control.store.clone() else {
        return;
    };
    let saved = store.load().unwrap_or_else(|err| {
        tracing::warn!(
            error = %err,
            "the saved taskbar state is not valid, assuming a visible taskbar"
        );
        Some(SavedTaskbar::FALLBACK)
    });
    // Held until the decision is carried out, so another Islet cannot
    // decide from a state that is about to change.
    let session = lock_session();
    let current = match native::state() {
        Ok(current) => current,
        Err(err) => {
            tracing::warn!(error = %err, "the taskbar cannot be read, trying again when it starts");
            return;
        }
    };
    let holder = session.as_ref().and_then(TakeoverLock::holder);
    if let Some(holder) = holder {
        tracing::info!(original = ?holder, "another islet holds the taskbar");
    }

    if saved.is_some_and(|saved| saved.hidden) && !control.wanted.hides_completely() {
        show_taskbars();
        tracing::info!("showed the taskbar an earlier run left hidden");
    }
    let saved = saved.map(|saved| saved.original);
    match taskbar::startup(control.wanted.take_over, saved, current, holder) {
        Startup::TakeOver {
            original,
            save,
            apply,
        } => {
            let record = SavedTaskbar {
                original,
                hidden: false,
            };
            if save && let Err(err) = store.save(record) {
                tracing::warn!(error = %err, "the taskbar is left as it is");
                return;
            }
            let hold = session.as_ref().and_then(|session| {
                session
                    .hold(original)
                    .inspect_err(|err| tracing::warn!(error = %err, "the takeover is not shared"))
                    .ok()
            });
            if apply && let Err(err) = native::set_state(TaskbarState::TAKEN_OVER) {
                tracing::warn!(error = %err, "failed to auto-hide the taskbar");
            }
            tracing::info!(?original, "took over the taskbar");
            control.active = Some(Takeover {
                original,
                store,
                hold,
                hider: None,
            });
        }
        Startup::Restore { to } => {
            if let Some(to) = to
                && let Err(err) = native::set_state(to)
            {
                // Keep the saved state, so the next launch tries again.
                tracing::warn!(error = %err, "failed to put the taskbar back");
                return;
            }
            if holder.is_some() {
                tracing::info!("left the taskbar to the islet that holds it");
            } else {
                tracing::info!("put back the taskbar an earlier run left auto-hidden");
            }
            clear(&store);
        }
        Startup::Leave => tracing::info!("taskbar takeover is turned off"),
    }
}

fn end_with(control: &mut Control) {
    control.ended = true;
    release(control);
}

/// Ends the takeover, if there is one.
fn release(control: &mut Control) {
    let Some(Takeover {
        original,
        store,
        hold,
        hider,
    }) = control.active.take()
    else {
        return;
    };
    // Shown first, so Explorer makes room for it as it always does.
    drop(hider);
    // Held until the taskbar is back, so an Islet that starts meanwhile
    // does not take the auto-hide for the user's own setting.
    let session = lock_session();
    drop(hold);
    let others_hold = session
        .as_ref()
        .is_some_and(|session| session.holder().is_some());
    let restored = native::state().and_then(|current| {
        match taskbar::release_to(original, current, others_hold) {
            Some(to) => native::set_state(to),
            None => Ok(()),
        }
    });
    match restored {
        Ok(()) if others_hold => {
            tracing::info!("another islet still holds the taskbar and puts it back");
            clear(&store);
        }
        Ok(()) => {
            tracing::info!("put the taskbar back");
            clear(&store);
        }
        // The saved state stays, so the next launch puts it back.
        Err(err) => tracing::warn!(error = %err, "failed to put the taskbar back"),
    }
}

/// Waits for other Islets that are deciding about the taskbar. Without
/// the lock, Islet decides alone, as if no other one ran.
fn lock_session() -> Option<TakeoverLock> {
    TakeoverLock::acquire()
        .inspect_err(|err| tracing::warn!(error = %err, "deciding without the other islets"))
        .ok()
}

fn clear(store: &TaskbarStore) {
    if let Err(err) = store.clear() {
        tracing::warn!(error = %err, "failed to forget the saved taskbar state");
    }
}

/// Follows Explorer restarts, to take over a taskbar that was not running
/// at startup, and the end of the session, which comes with no other
/// notice than a window message.
fn watch(app: &AppHandle) {
    let own = match crate::window::island_window(app).and_then(|w| crate::window::own_window(&w)) {
        Ok(own) => own,
        Err(err) => {
            tracing::warn!(
                error = format!("{err:#}"),
                "explorer restarts are not followed"
            );
            return;
        }
    };
    let result = own.watch_taskbar(|event| match event {
        TaskbarEvent::Created => {
            // This runs inside the window procedure. Talking to the new
            // taskbar can wait for it, so do that elsewhere.
            spawn("taskbar-created", on_taskbar_created);
        }
        // The process is closed once this returns, so put the taskbar back
        // right here.
        TaskbarEvent::SessionEnding => try_end(),
    });
    if let Err(err) = result {
        tracing::warn!(error = %err, "explorer restarts are not followed");
    }
}

fn spawn(name: &str, work: fn()) {
    if let Err(err) = thread::Builder::new().name(name.to_owned()).spawn(work) {
        tracing::warn!(error = %err, thread = name, "failed to start a taskbar thread");
    }
}

fn on_taskbar_created() {
    // Held while the taskbar changes, so the takeover cannot end halfway.
    let mut control = lock();
    if control.ended {
        return;
    }
    if control.active.is_none() {
        begin(&mut control);
        follow_hidden(&mut control);
        return;
    }
    // Explorer keeps the setting, but make sure after a crash of its own.
    if native::state().is_ok_and(|state| state != TaskbarState::TAKEN_OVER)
        && let Err(err) = native::set_state(TaskbarState::TAKEN_OVER)
    {
        tracing::warn!(error = %err, "failed to auto-hide the restarted taskbar");
    }
    // The new taskbar is visible, whatever the old one was.
    if let Some(hider) = control
        .active
        .as_ref()
        .and_then(|active| active.hider.as_ref())
    {
        hider.refresh();
    }
}

/// Puts the taskbar back before a panic ends the process. Release builds
/// abort on panic, which skips destructors and exit events, but still runs
/// the hook.
fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        previous(info);
        try_end();
    }));
}

/// Like [`end`], but gives up if the lock is held. A panic, or a message
/// handled while the taskbar is being changed, can happen on the thread
/// that holds it, where waiting would never end. The saved state then
/// lets the next launch put the taskbar back.
fn try_end() {
    match CONTROL.try_lock() {
        Ok(mut control) => end_with(&mut control),
        Err(TryLockError::Poisoned(poisoned)) => end_with(&mut poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => {
            tracing::warn!("the taskbar is busy, the next launch puts it back");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use super::*;

    #[test]
    fn the_newest_setting_counts_however_long_a_change_waits() {
        let control = Mutex::new(Control {
            store: None,
            wanted: LEFT_ALONE,
            active: None,
            paused: false,
            ended: false,
        });
        let setting = AtomicBool::new(true);
        thread::scope(|scope| {
            let busy = control.lock().expect("lock");
            scope.spawn(|| {
                note_setting(&control, || TaskbarSettings {
                    take_over: setting.load(Ordering::SeqCst),
                    ..LEFT_ALONE
                });
            });
            // Changed again while the first change waits for its turn.
            thread::sleep(Duration::from_millis(50));
            setting.store(false, Ordering::SeqCst);
            drop(busy);
        });
        assert!(!control.lock().expect("lock").wanted.take_over);
    }
}
