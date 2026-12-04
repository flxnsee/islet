//! Battery level and charger state through `Windows.System.Power`.
//!
//! `PowerManager` is a documented WinRT API that reports the same charge
//! percentage as the taskbar, and raises events when the charge, the
//! battery status or the power supply changes.
//!
//! Events only post a message to one worker thread, so nothing is polled
//! and the thread sleeps between changes. Plugging in a charger raises
//! several events in a row; they are merged into one reading so the island
//! pops up once.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use islet_core::battery::{BatteryChange, BatteryReading, BatteryState};
use windows::Foundation::EventHandler;
use windows::System::Power::{BatteryStatus, PowerManager, PowerSupplyStatus};
use windows::core::IInspectable;

/// How long to wait for more events after the first one before reading.
const SETTLE: Duration = Duration::from_millis(150);

/// Errors from starting the battery watcher.
#[derive(Debug, thiserror::Error)]
pub enum BatteryError {
    #[error("failed to subscribe to power events")]
    Subscribe(#[source] windows::core::Error),
    #[error("failed to start the battery thread")]
    Thread(#[source] std::io::Error),
    #[error("the battery thread stopped")]
    Stopped,
}

enum Message {
    Changed,
    Shutdown,
}

/// Watches the system battery.
///
/// Dropping the watcher stops the worker thread and unsubscribes from all
/// system events.
#[derive(Debug)]
pub struct BatteryWatcher {
    tx: Sender<Message>,
}

impl BatteryWatcher {
    /// Starts watching. `on_change` runs on the worker thread with the
    /// current reading right away, then whenever the reading changes.
    ///
    /// # Errors
    ///
    /// Returns an error if the power events cannot be subscribed to.
    pub fn start(on_change: impl Fn(BatteryChange) + Send + 'static) -> Result<Self, BatteryError> {
        let (tx, rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let worker_tx = tx.clone();
        thread::Builder::new()
            .name("islet-battery".to_owned())
            .spawn(move || match Hooks::attach(&worker_tx) {
                Ok(hooks) => {
                    let _ = ready_tx.send(Ok(()));
                    run(&rx, on_change);
                    drop(hooks);
                }
                Err(err) => {
                    let _ = ready_tx.send(Err(BatteryError::Subscribe(err)));
                }
            })
            .map_err(BatteryError::Thread)?;
        ready_rx.recv().map_err(|_| BatteryError::Stopped)??;
        Ok(Self { tx })
    }
}

impl Drop for BatteryWatcher {
    fn drop(&mut self) {
        let _ = self.tx.send(Message::Shutdown);
    }
}

/// Subscriptions to the three `PowerManager` events, removed when dropped.
struct Hooks {
    charge: i64,
    battery: i64,
    supply: i64,
}

impl Hooks {
    fn attach(tx: &Sender<Message>) -> windows::core::Result<Self> {
        let charge = PowerManager::RemainingChargePercentChanged(&notify(tx))?;
        let battery = match PowerManager::BatteryStatusChanged(&notify(tx)) {
            Ok(token) => token,
            Err(err) => {
                let _ = PowerManager::RemoveRemainingChargePercentChanged(charge);
                return Err(err);
            }
        };
        let supply = match PowerManager::PowerSupplyStatusChanged(&notify(tx)) {
            Ok(token) => token,
            Err(err) => {
                let _ = PowerManager::RemoveRemainingChargePercentChanged(charge);
                let _ = PowerManager::RemoveBatteryStatusChanged(battery);
                return Err(err);
            }
        };
        Ok(Self {
            charge,
            battery,
            supply,
        })
    }
}

impl Drop for Hooks {
    fn drop(&mut self) {
        let _ = PowerManager::RemoveRemainingChargePercentChanged(self.charge);
        let _ = PowerManager::RemoveBatteryStatusChanged(self.battery);
        let _ = PowerManager::RemovePowerSupplyStatusChanged(self.supply);
    }
}

/// An event handler that only posts a change message to the worker.
fn notify(tx: &Sender<Message>) -> EventHandler<IInspectable> {
    let tx = tx.clone();
    EventHandler::new(move |_, _| {
        // The worker is gone only while shutting down; nothing to do then.
        let _ = tx.send(Message::Changed);
        Ok(())
    })
}

fn run(rx: &Receiver<Message>, on_change: impl Fn(BatteryChange)) {
    let mut state = BatteryState::default();
    refresh(&mut state, &on_change);

    while let Ok(message) = rx.recv() {
        if matches!(message, Message::Shutdown) {
            return;
        }
        // Wait briefly for the rest of a burst, then read once.
        let deadline = Instant::now() + SETTLE;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(left) {
                Ok(Message::Changed) => {}
                Ok(Message::Shutdown) | Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => break,
            }
        }
        refresh(&mut state, &on_change);
    }
}

fn refresh(state: &mut BatteryState, on_change: &impl Fn(BatteryChange)) {
    let reading = match read() {
        Ok(reading) => reading,
        Err(err) => {
            tracing::debug!(error = %err, "failed to read the battery");
            return;
        }
    };
    if let Some(change) = state.update(reading) {
        tracing::debug!(reading = ?change.reading, alert = ?change.alert, "battery changed");
        on_change(change);
    }
}

/// Reads the battery, or `None` if the system has none.
fn read() -> windows::core::Result<Option<BatteryReading>> {
    let status = PowerManager::BatteryStatus()?;
    if status == BatteryStatus::NotPresent {
        return Ok(None);
    }
    let percent = PowerManager::RemainingChargePercent()?;
    let plugged_in = PowerManager::PowerSupplyStatus()? != PowerSupplyStatus::NotPresent;
    let charging = status == BatteryStatus::Charging;
    Ok(Some(BatteryReading::new(percent, plugged_in, charging)))
}
