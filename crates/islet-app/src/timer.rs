//! Timers: runs the island's countdown, stopwatch or Pomodoro timer and
//! keeps the UI in step with it.
//!
//! The UI starts, pauses and stops the timer with the `timer_command`
//! command. Every change, including a countdown finishing or a Pomodoro
//! phase ending, reaches the UI as the `timer-changed` event, with an alert
//! when the island should pop up. The UI also calls `timer_state` once when
//! it loads, since events sent before it listened are lost. Every change
//! gets a higher revision, so the UI can merge the two even when they
//! arrive out of order.
//!
//! The UI counts the seconds itself; Rust only wakes when a period runs
//! out. A worker thread sleeps until the timer's next deadline, looking
//! again every few seconds because such a wait stands still while the PC
//! sleeps. It sleeps without a timeout while the timer is idle, paused or a
//! stopwatch, so an idle timer costs nothing.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use islet_core::timer::{Timer, TimerAlert, TimerChange, TimerCommand, TimerView};
use serde::Serialize;
use tauri::{AppHandle, Emitter as _, Manager as _, State};

use crate::settings::Config;

/// Name of the event that carries a [`TimerPayload`] to the UI.
pub const TIMER_CHANGED: &str = "timer-changed";

/// The longest the worker waits before it looks at the timer again. Windows
/// does not count the time the PC sleeps towards a wait, but the timer does,
/// so this is the latest a timer that ran out meanwhile is announced.
const LONGEST_WAIT: Duration = Duration::from_secs(5);

/// What the UI receives about the timer.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerPayload {
    /// Increases with every change; the UI ignores anything older than
    /// what it has.
    revision: u64,
    /// The timer as of this change, or `None` when no timer is set.
    timer: Option<TimerView>,
    /// Set when the island should pop up. Never set in `timer_state`.
    alert: Option<TimerAlert>,
}

#[derive(Debug, Default)]
struct Current {
    revision: u64,
    timer: Timer,
}

/// The timer, shared between Tauri commands and the worker thread.
#[derive(Debug, Default)]
pub struct Timers {
    current: Mutex<Current>,
    /// Wakes the worker when a command changes the timer's deadline.
    changed: Condvar,
}

impl Timers {
    fn lock(&self) -> MutexGuard<'_, Current> {
        // The timer only ever changes as a whole value, so a panic
        // elsewhere cannot leave it half written.
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Carries out `command` and returns the payload announcing the
    /// change, or `None` if nothing changed.
    fn apply(&self, command: TimerCommand) -> Result<Option<TimerPayload>, String> {
        let mut current = self.lock();
        let change = current
            .timer
            .apply(command, Instant::now())
            .map_err(|err| err.to_string())?;
        let payload = change.map(|change| record(&mut current, change));
        if payload.is_some() {
            self.changed.notify_all();
        }
        Ok(payload)
    }

    fn snapshot(&self) -> TimerPayload {
        let current = self.lock();
        TimerPayload {
            revision: current.revision,
            timer: current.timer.view(Instant::now()),
            alert: None,
        }
    }

    /// Blocks until the timer's current period runs out, moves it on and
    /// returns the payload announcing that.
    fn next_alert(&self) -> TimerPayload {
        let mut current = self.lock();
        loop {
            let now = Instant::now();
            if let Some(change) = current.timer.advance(now) {
                return record(&mut current, change);
            }
            current = match current.timer.next_deadline(now) {
                Some(wait) => {
                    self.changed
                        .wait_timeout(current, wait.min(LONGEST_WAIT))
                        .unwrap_or_else(PoisonError::into_inner)
                        .0
                }
                None => self
                    .changed
                    .wait(current)
                    .unwrap_or_else(PoisonError::into_inner),
            };
        }
    }
}

fn record(current: &mut Current, change: TimerChange) -> TimerPayload {
    current.revision += 1;
    TimerPayload {
        revision: current.revision,
        timer: change.view,
        alert: change.alert,
    }
}

fn emit(app: &AppHandle, payload: TimerPayload) {
    if let Err(err) = app.emit(TIMER_CHANGED, payload) {
        tracing::warn!(error = %err, "failed to send timer change to the ui");
    }
}

/// Starts the worker that ends countdowns and moves Pomodoro cycles on.
/// If the thread cannot start, timers still start and stop, but never run
/// out by themselves.
pub fn start(app: &AppHandle) {
    refresh(app);
    let handle = app.clone();
    let spawned = thread::Builder::new()
        .name("islet-timer".to_owned())
        .spawn(move || {
            let timers = handle.state::<Timers>();
            loop {
                let payload = timers.next_alert();
                emit(&handle, payload);
            }
        });
    if let Err(err) = spawned {
        tracing::warn!(error = %err, "timers cannot run out by themselves");
    }
}

/// Takes the lengths of the Pomodoro cycle from the settings. A cycle
/// already under way keeps the ones it started with.
pub fn refresh(app: &AppHandle) {
    let pomodoro = app.state::<Config>().settings().focus.pomodoro();
    app.state::<Timers>().lock().timer.set_pomodoro(pomodoro);
}

/// Returns the timer as it is now.
#[tauri::command]
pub fn timer_state(timers: State<'_, Timers>) -> TimerPayload {
    timers.snapshot()
}

/// Starts, pauses, resumes, skips or stops the timer.
#[tauri::command]
pub fn timer_command(
    app: AppHandle,
    timers: State<'_, Timers>,
    command: TimerCommand,
) -> Result<(), String> {
    let payload = timers.apply(command).inspect_err(|err| {
        tracing::warn!(error = %err, ?command, "rejected timer command");
    })?;
    if let Some(payload) = payload {
        emit(&app, payload);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use islet_core::timer::TimerMode;

    use super::*;

    #[test]
    fn commands_raise_the_revision_only_when_they_change_something() {
        let timers = Timers::default();
        assert_eq!(
            timers.apply(TimerCommand::Pause).map(|p| p.is_some()),
            Ok(false)
        );

        let started = timers
            .apply(TimerCommand::StartStopwatch)
            .expect("valid")
            .expect("changed");
        assert_eq!(started.revision, 1);
        assert_eq!(started.timer.map(|t| t.mode), Some(TimerMode::Stopwatch));

        let snapshot = timers.snapshot();
        assert_eq!(snapshot.revision, 1);
        assert!(snapshot.alert.is_none());
    }

    #[test]
    fn rejects_invalid_countdowns() {
        let timers = Timers::default();
        let result = timers.apply(TimerCommand::StartCountdown { seconds: 0 });
        assert!(result.is_err());
        assert_eq!(timers.snapshot().revision, 0);
    }

    #[test]
    fn worker_wakes_for_a_new_countdown_and_reports_it_finished() {
        let timers = Arc::new(Timers::default());
        let worker = {
            let timers = Arc::clone(&timers);
            thread::spawn(move || timers.next_alert())
        };
        // Give the worker time to start waiting with no deadline.
        thread::sleep(Duration::from_millis(50));
        timers
            .apply(TimerCommand::StartCountdown { seconds: 1 })
            .expect("valid");

        let payload = worker.join().expect("worker finished");
        assert_eq!(payload.alert, Some(TimerAlert::Finished));
        assert!(payload.timer.is_none());
        assert_eq!(payload.revision, 2);
    }
}
