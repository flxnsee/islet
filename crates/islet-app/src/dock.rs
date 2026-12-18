//! Docked mode: with `island.dock` on, the island sits in a strip along
//! the selected edge that Windows keeps free, so maximized windows
//! stop at its edge the way they stop at the taskbar. The island never
//! slides away then, since nothing can reach under it but a window
//! dragged there.
//!
//! The strip follows the island to another monitor or scale, other
//! appbars such as a taskbar at the top, and Explorer restarts, which
//! forget it. It is given back when the setting goes off, when Islet
//! exits and in a panic hook, since release builds abort on panic.
//! Windows gives it back too once the island's window is gone, and in
//! case it does not after a crash or a forced kill, `dock.json` names the
//! window that held it, and the next launch gives its strip back (see
//! `islet_core::dock`).
//!
//! A fullscreen app covers the whole monitor, strip and all, so docking
//! changes nothing for games. The island hides in front of them as
//! before, and the strip stays, as the taskbar's does, so the windows
//! behind do not change size each time a game opens or closes.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};

use islet_core::dock::{self, DockStore};
use islet_core::layout::{Edge, Rect};
use islet_core::settings::IslandSettings;
use islet_windows::dock as native;
use islet_windows::region::OwnWindow;
use tauri::{AppHandle, Manager as _};

use crate::settings::Config;

/// Name of the dock record in the app's config folder.
const DOCK_FILE: &str = "dock.json";

/// How tall the strip is, in logical pixels: down to the bottom of the
/// line (see `window.rs`), and as much room below it as above.
const THICKNESS: f64 = 64.0;

/// The strip and whether the island holds one: one global, so the panic
/// hook can reach it from any thread.
///
/// The lock is never held while talking to the shell. The shell sends the
/// island its notices while it answers, and they would wait for the lock
/// on the thread that holds it.
#[derive(Debug)]
struct Control {
    /// Where the window holding the strip is recorded, or `None` without
    /// a config folder.
    store: Option<DockStore>,
    /// The island window, once it is a registered appbar.
    window: Option<i64>,
    /// The strip the island holds.
    held: Option<(Rect, Edge)>,
    /// No strip while Windows starts the installer.
    paused: bool,
    /// Set once Islet is on its way out, so nothing docks again.
    ended: bool,
}

static CONTROL: Mutex<Control> = Mutex::new(Control {
    store: None,
    window: None,
    held: None,
    paused: false,
    ended: false,
});

/// Whether the island holds a strip, for the shell's notices, which
/// arrive while the shell is busy with a change the island asked for.
static DOCKED: AtomicBool = AtomicBool::new(false);

/// Set when Explorer restarted and forgot the strip, so it is reserved
/// again even where it was.
static FORGOTTEN: AtomicBool = AtomicBool::new(false);

fn lock() -> MutexGuard<'static, Control> {
    CONTROL.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Gives back what an earlier run left docked, and lets the island dock
/// once Explorer has registered the window as an appbar.
pub fn start(app: &AppHandle, own: OwnWindow, registered: bool) {
    let store = app
        .state::<Config>()
        .dir
        .as_deref()
        .map(|dir| DockStore::new(dir.join(DOCK_FILE)));
    if let Some(store) = &store {
        give_back_left_behind(store, own.id());
    }
    let mut control = lock();
    control.store = store;
    control.window = registered.then(|| own.id());
    drop(control);
    install_panic_hook();
}

/// Gives back what an earlier run left docked, from the record in `dir`,
/// without docking.
pub fn put_back(dir: &Path) {
    give_back_left_behind(&DockStore::new(dir.join(DOCK_FILE)), 0);
}

fn give_back_left_behind(store: &DockStore, own: i64) {
    let recorded = store.load().unwrap_or_else(|err| {
        tracing::warn!(error = %err, "the dock record is not valid");
        None
    });
    if let Some(window) = dock::left_behind(recorded, own) {
        if native::release_left_behind(window) {
            tracing::info!("gave back the strip an earlier run left docked");
        } else {
            tracing::info!("the window an earlier run docked is still there, leaving it");
        }
        clear(store);
    }
}

/// Docks the island on `monitor`, at its `scale`, or gives the strip back,
/// returning the strip the shell granted, if any.
///
/// Must be called on the main thread, which owns the island window.
pub fn follow(
    app: &AppHandle,
    own: OwnWindow,
    monitor: Rect,
    scale: f64,
    island: &IslandSettings,
) -> Option<Rect> {
    let strip = place_strip(island, own, monitor, scale);
    crate::cover::set_docked(app, DOCKED.load(Ordering::Relaxed));
    strip
}

fn place_strip(island: &IslandSettings, own: OwnWindow, monitor: Rect, scale: f64) -> Option<Rect> {
    let (held, store) = {
        let control = lock();
        if control.ended || control.paused || control.window.is_none() {
            return None;
        }
        (control.held, control.store.clone())
    };
    if !island.dock {
        release(lock());
        return None;
    }
    let edge = island.edge;
    let place = own.dock_place(dock::strip(monitor, scale, THICKNESS, edge), edge);
    let forgotten = FORGOTTEN.swap(false, Ordering::Relaxed);
    if held != Some((place, edge)) || forgotten {
        if held.is_none()
            && let Some(store) = &store
            && let Err(err) = store.save(own.id())
        {
            // Windows still gives the strip back once the window is gone.
            tracing::warn!(error = %err, "failed to record the docked window");
        }
        if !own.reserve(place, edge) {
            tracing::warn!("the shell refused to reserve the dock");
            if held.is_some() {
                release(lock());
            } else if let Some(store) = &store {
                clear(store);
            }
            return None;
        }
        tracing::info!(
            x = place.origin.x,
            y = place.origin.y,
            width = place.size.width,
            height = place.size.height,
            "docked the island"
        );
        let mut control = lock();
        control.held = Some((place, edge));
        DOCKED.store(true, Ordering::Relaxed);
        if control.ended || control.paused {
            // Islet began to exit or update meanwhile, on another thread.
            release(control);
        }
    }
    Some(place)
}

/// Checks the strip again after another appbar moved. Called inside the
/// window procedure.
pub fn others_moved(app: &AppHandle) {
    if DOCKED.load(Ordering::Relaxed)
        || app.state::<Config>().settings().island.edge == Edge::Bottom
    {
        crate::window::queue_place(app);
    }
}

/// Docks again after Explorer restarted and forgot the strip. Called
/// inside the window procedure.
pub fn registered_again(app: &AppHandle, window: i64) {
    lock().window = Some(window);
    FORGOTTEN.store(true, Ordering::Relaxed);
    crate::window::queue_place(app);
}

/// Gives the strip back for good. Safe to call more than once.
pub fn end() {
    end_with(lock());
}

/// Give back the strip until the installer takes over or fails to start.
pub fn pause() {
    let mut control = lock();
    control.paused = true;
    release(control);
}

pub fn resume(app: &AppHandle) {
    lock().paused = false;
    crate::window::schedule_place(app);
}

fn end_with(mut control: MutexGuard<'_, Control>) {
    control.ended = true;
    release(control);
}

/// Gives the strip back, if the island holds one. The lock is let go
/// first.
fn release(mut control: MutexGuard<'_, Control>) {
    let Some((held, edge)) = control.held.take() else {
        return;
    };
    DOCKED.store(false, Ordering::Relaxed);
    let window = control.window;
    let store = control.store.clone();
    drop(control);
    if let Some(window) = window {
        native::give_back(window, held, edge);
    }
    tracing::info!("gave the strip back");
    if let Some(store) = &store {
        clear(store);
    }
}

fn clear(store: &DockStore) {
    if let Err(err) = store.clear() {
        tracing::warn!(error = %err, "failed to forget the dock record");
    }
}

/// Gives the strip back before a panic ends the process.
fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        previous(info);
        // Waiting could never end on a thread that holds the lock. The
        // record then lets the next launch give the strip back.
        match CONTROL.try_lock() {
            Ok(control) => end_with(control),
            Err(TryLockError::Poisoned(poisoned)) => end_with(poisoned.into_inner()),
            Err(TryLockError::WouldBlock) => {}
        }
    }));
}
