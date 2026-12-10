//! Taskbar takeover: auto-hides the native taskbar while Islet runs, and
//! puts back the user's own setting when Islet exits, panics or the
//! session ends. After a crash or a forced kill, the next launch finds the
//! saved setting and starts from it (see `islet_core::taskbar`).
//!
//! The setting `taskbar.takeOver` turns this off, also while Islet runs.
//! With it off, Islet leaves the taskbar alone, and only puts back what an
//! earlier run could not.

use std::path::Path;
use std::sync::{Mutex, PoisonError, TryLockError};
use std::thread;

use islet_core::taskbar::{self, Startup, TaskbarState, TaskbarStore};
use islet_windows::taskbar::{self as native, TaskbarEvent};
use tauri::AppHandle;

use crate::settings::Config;

/// Name of the saved taskbar state in the app's config folder.
const TASKBAR_FILE: &str = "taskbar.json";

/// A takeover in progress.
#[derive(Debug)]
struct Takeover {
    /// The user's own taskbar state, put back at the end.
    original: TaskbarState,
    store: TaskbarStore,
}

/// Whether the taskbar is taken over and whether it should be: one
/// global, so the panic hook can reach it from any thread.
#[derive(Debug)]
struct Control {
    /// Where the user's own state is saved, set at startup.
    store: Option<TaskbarStore>,
    /// The `taskbar.takeOver` setting.
    take_over: bool,
    active: Option<Takeover>,
    /// Set once Islet is on its way out, so a takeover that was still
    /// starting does not begin after the taskbar was put back.
    ended: bool,
}

static CONTROL: Mutex<Control> = Mutex::new(Control {
    store: None,
    take_over: false,
    active: None,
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
        control.take_over = config.settings().taskbar.take_over;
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
    control.take_over = false;
    begin(&mut control);
}

/// Takes over the taskbar or gives it back, after the setting changed.
pub fn set_take_over(take_over: bool) {
    lock().take_over = take_over;
    spawn("taskbar-setting", follow_setting);
}

/// Brings the taskbar in line with the setting as it is now, so however
/// many changes are still waiting, the last one counts.
fn follow_setting() {
    let mut control = lock();
    if control.active.is_some() && !control.take_over {
        release(&mut control);
    } else {
        begin(&mut control);
    }
}

/// Puts back the user's own taskbar state if the taskbar is taken over.
/// Safe to call more than once.
pub fn end() {
    end_with(&mut lock());
}

fn lock() -> std::sync::MutexGuard<'static, Control> {
    CONTROL.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Makes the startup decision, unless a takeover is already in progress.
fn begin(control: &mut Control) {
    if control.active.is_some() || control.ended {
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
        Some(TaskbarState::FALLBACK)
    });
    let current = match native::state() {
        Ok(current) => current,
        Err(err) => {
            tracing::warn!(error = %err, "the taskbar cannot be read, trying again when it starts");
            return;
        }
    };

    match taskbar::startup(control.take_over, saved, current) {
        Startup::TakeOver {
            original,
            save,
            apply,
        } => {
            if save && let Err(err) = store.save(original) {
                tracing::warn!(error = %err, "the taskbar is left as it is");
                return;
            }
            if apply && let Err(err) = native::set_state(TaskbarState::TAKEN_OVER) {
                tracing::warn!(error = %err, "failed to auto-hide the taskbar");
            }
            tracing::info!(?original, "took over the taskbar");
            control.active = Some(Takeover { original, store });
        }
        Startup::Restore { to } => {
            if let Some(to) = to
                && let Err(err) = native::set_state(to)
            {
                // Keep the saved state, so the next launch tries again.
                tracing::warn!(error = %err, "failed to put the taskbar back");
                return;
            }
            tracing::info!("put back the taskbar an earlier run left auto-hidden");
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
    let Some(takeover) = control.active.take() else {
        return;
    };
    let restored =
        native::state().and_then(
            |current| match taskbar::restore_to(takeover.original, current) {
                Some(to) => native::set_state(to),
                None => Ok(()),
            },
        );
    match restored {
        Ok(()) => {
            tracing::info!("put the taskbar back");
            clear(&takeover.store);
        }
        // The saved state stays, so the next launch puts it back.
        Err(err) => tracing::warn!(error = %err, "failed to put the taskbar back"),
    }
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
        return;
    }
    // Explorer keeps the setting, but make sure after a crash of its own.
    if native::state().is_ok_and(|state| state != TaskbarState::TAKEN_OVER)
        && let Err(err) = native::set_state(TaskbarState::TAKEN_OVER)
    {
        tracing::warn!(error = %err, "failed to auto-hide the restarted taskbar");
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
