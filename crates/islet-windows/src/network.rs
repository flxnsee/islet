//! The network connection through `Windows.Networking.Connectivity`.
//!
//! `NetworkInformation` is the documented WinRT API behind the taskbar's
//! network icon. It raises `NetworkStatusChanged` whenever a connection
//! comes or goes or its internet access changes, and tells whether a
//! connection is Wi-Fi or cellular and how strong its signal is.
//!
//! Events only post a message to one worker thread, which sleeps between
//! changes. Windows raises no event when the signal strength changes, so
//! while the connection is wireless the worker also reads it once every
//! [`SIGNAL_REFRESH`].

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use islet_core::status::{Connection, NetworkReading};
use windows::Networking::Connectivity::{
    ConnectionProfile, NetworkConnectivityLevel, NetworkInformation,
    NetworkStatusChangedEventHandler,
};

/// How long to wait for more events after the first one before reading.
/// Connecting raises a handful of events over a moment.
const SETTLE: Duration = Duration::from_millis(400);

/// How often the signal of a wireless connection is read again.
pub const SIGNAL_REFRESH: Duration = Duration::from_secs(30);

/// `IanaInterfaceType` of an Ethernet adapter.
const IF_TYPE_ETHERNET: u32 = 6;

/// `IanaInterfaceType` of a Wi-Fi adapter.
const IF_TYPE_WIFI: u32 = 71;

/// Errors from starting the network watcher.
#[derive(Debug, thiserror::Error)]
pub enum NetworkError {
    #[error("failed to subscribe to network changes")]
    Subscribe(#[source] windows::core::Error),
    #[error("failed to start the network thread")]
    Thread(#[source] std::io::Error),
    #[error("the network thread stopped")]
    Stopped,
}

enum Message {
    Changed,
    Shutdown,
}

/// Watches the network connection.
///
/// Dropping the watcher stops the worker thread and unsubscribes from the
/// system event.
#[derive(Debug)]
pub struct NetworkWatcher {
    tx: Sender<Message>,
}

impl NetworkWatcher {
    /// Starts watching. `on_change` runs on the worker thread with the
    /// current reading right away, then whenever the reading changes.
    ///
    /// # Errors
    ///
    /// Returns an error if the network event cannot be subscribed to.
    pub fn start(
        on_change: impl Fn(NetworkReading) + Send + 'static,
    ) -> Result<Self, NetworkError> {
        let (tx, rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let worker_tx = tx.clone();
        thread::Builder::new()
            .name("islet-network".to_owned())
            .spawn(move || match Hook::attach(&worker_tx) {
                Ok(hook) => {
                    let _ = ready_tx.send(Ok(()));
                    run(&rx, on_change);
                    drop(hook);
                }
                Err(err) => {
                    let _ = ready_tx.send(Err(NetworkError::Subscribe(err)));
                }
            })
            .map_err(NetworkError::Thread)?;
        ready_rx.recv().map_err(|_| NetworkError::Stopped)??;
        Ok(Self { tx })
    }
}

impl Drop for NetworkWatcher {
    fn drop(&mut self) {
        let _ = self.tx.send(Message::Shutdown);
    }
}

/// The `NetworkStatusChanged` subscription, removed when dropped.
struct Hook(i64);

impl Hook {
    fn attach(tx: &Sender<Message>) -> windows::core::Result<Self> {
        let tx = tx.clone();
        let handler = NetworkStatusChangedEventHandler::new(move |_| {
            // The worker is gone only while shutting down; nothing to do then.
            let _ = tx.send(Message::Changed);
            Ok(())
        });
        NetworkInformation::NetworkStatusChanged(&handler).map(Self)
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        let _ = NetworkInformation::RemoveNetworkStatusChanged(self.0);
    }
}

fn run(rx: &Receiver<Message>, on_change: impl Fn(NetworkReading)) {
    let mut current = None;
    refresh(&mut current, &on_change);

    loop {
        let wireless = current.as_ref().is_some_and(NetworkReading::has_signal);
        let message = if wireless {
            match rx.recv_timeout(SIGNAL_REFRESH) {
                Ok(message) => message,
                Err(RecvTimeoutError::Timeout) => {
                    refresh(&mut current, &on_change);
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        } else {
            match rx.recv() {
                Ok(message) => message,
                Err(_) => return,
            }
        };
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
        refresh(&mut current, &on_change);
    }
}

fn refresh(current: &mut Option<NetworkReading>, on_change: &impl Fn(NetworkReading)) {
    let reading = read();
    if current.as_ref() != Some(&reading) {
        tracing::debug!(
            connection = ?reading.connection,
            internet = reading.internet,
            bars = ?reading.bars,
            "network changed"
        );
        *current = Some(reading.clone());
        on_change(reading);
    }
}

/// Reads the connection the taskbar would show: the one that reaches the
/// internet, or else any that reaches the local network.
fn read() -> NetworkReading {
    // Windows hands back no profile, as an error, when nothing reaches
    // the internet.
    if let Ok(profile) = NetworkInformation::GetInternetConnectionProfile()
        && let Some(reading) = reading(&profile)
    {
        return reading;
    }
    let Ok(profiles) = NetworkInformation::GetConnectionProfiles() else {
        return NetworkReading::offline();
    };
    let count = profiles.Size().unwrap_or(0);
    (0..count)
        .filter_map(|i| profiles.GetAt(i).ok())
        .find_map(|profile| reading(&profile))
        .unwrap_or_else(NetworkReading::offline)
}

/// The reading of one profile, or `None` if it reaches nothing.
fn reading(profile: &ConnectionProfile) -> Option<NetworkReading> {
    let level = profile.GetNetworkConnectivityLevel().ok()?;
    if level == NetworkConnectivityLevel::None {
        return None;
    }
    let internet = level == NetworkConnectivityLevel::InternetAccess;
    let connection = connection(profile);
    let bars = matches!(connection, Connection::Wifi | Connection::Cellular)
        .then(|| profile.GetSignalBars().ok()?.Value().ok())
        .flatten();
    let name = profile
        .ProfileName()
        .ok()
        .map(|name| name.to_string_lossy());
    Some(NetworkReading::new(connection, internet, bars, name))
}

fn connection(profile: &ConnectionProfile) -> Connection {
    if profile.IsWlanConnectionProfile().unwrap_or(false) {
        return Connection::Wifi;
    }
    if profile.IsWwanConnectionProfile().unwrap_or(false) {
        return Connection::Cellular;
    }
    match profile
        .NetworkAdapter()
        .and_then(|adapter| adapter.IanaInterfaceType())
    {
        Ok(IF_TYPE_ETHERNET) => Connection::Ethernet,
        Ok(IF_TYPE_WIFI) => Connection::Wifi,
        _ => Connection::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_network() {
        // A build machine may be online or not; only check the shape.
        let reading = read();
        if reading.connection == Connection::Offline {
            assert!(!reading.internet);
        }
        assert!(reading.bars.is_none_or(|bars| bars <= 5));
    }
}
