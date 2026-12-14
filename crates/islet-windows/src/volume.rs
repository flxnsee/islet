//! Master volume of the default audio output through Core Audio.
//!
//! `IAudioEndpointVolume` is the documented API behind the Windows volume
//! flyout. It calls back whenever the volume or mute state changes, from
//! any app or the keyboard's volume keys, and `IMMNotificationClient`
//! reports when the default output device changes, for example when
//! headphones are plugged in.
//!
//! Both callbacks only post a message to one worker thread, so nothing is
//! polled and the thread sleeps between changes. Holding a volume key
//! raises a burst of events; the worker reads whatever has queued up and
//! reports only the latest level.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use islet_core::level::{Level, LevelTracker};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::{
    AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE, EDataFlow, ERole, IMMDeviceEnumerator,
    IMMNotificationClient, IMMNotificationClient_Impl, MMDeviceEnumerator, eConsole, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::core::{PCWSTR, implement};

/// Errors from starting the volume watcher.
#[derive(Debug, thiserror::Error)]
pub enum VolumeError {
    #[error("the audio device enumerator is unavailable")]
    Unavailable(#[source] windows::core::Error),
    #[error("failed to subscribe to audio device changes")]
    Subscribe(#[source] windows::core::Error),
    #[error("failed to start the volume thread")]
    Thread(#[source] std::io::Error),
    #[error("the volume thread stopped")]
    Stopped,
}

enum Message {
    /// The volume of the endpoint attached as `generation` changed.
    Volume {
        generation: u64,
        scalar: f32,
        muted: bool,
    },
    DefaultDeviceChanged,
    Set(VolumeChange),
    Shutdown,
}

/// A change to the volume.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeChange {
    /// Sets the level, from 0 to 100. Above 0 it also ends muting.
    Percent(u8),
    Mute(bool),
}

/// What the volume watcher reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeEvent {
    /// The user changed the volume or muted, so the island pops up.
    Changed(Level),
    /// The level is now this without the user changing it: at startup, or
    /// after switching to another output device. `None` when there is no
    /// output device.
    Current(Option<Level>),
}

/// Watches the master volume of the default audio output.
///
/// Dropping the watcher stops the worker thread and unsubscribes from all
/// system events.
#[derive(Debug)]
pub struct VolumeWatcher {
    tx: Sender<Message>,
}

impl VolumeWatcher {
    /// Starts watching. `on_change` runs on the worker thread with the
    /// level at startup, then whenever it changes: as
    /// [`VolumeEvent::Changed`] when the user changed the volume or muted,
    /// and as [`VolumeEvent::Current`] when it changed some other way, such
    /// as switching to another output device.
    ///
    /// # Errors
    ///
    /// Returns an error if Core Audio is unavailable or the device events
    /// cannot be subscribed to.
    pub fn start(on_change: impl Fn(VolumeEvent) + Send + 'static) -> Result<Self, VolumeError> {
        let (tx, rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let worker_tx = tx.clone();
        thread::Builder::new()
            .name("islet-volume".to_owned())
            .spawn(move || {
                let _com = match Com::init() {
                    Ok(com) => com,
                    Err(err) => {
                        let _ = ready_tx.send(Err(VolumeError::Unavailable(err)));
                        return;
                    }
                };
                match Devices::attach(&worker_tx) {
                    Ok(devices) => {
                        let _ = ready_tx.send(Ok(()));
                        run(&devices, &worker_tx, &rx, on_change);
                    }
                    Err(err) => {
                        let _ = ready_tx.send(Err(err));
                    }
                }
            })
            .map_err(VolumeError::Thread)?;
        ready_rx.recv().map_err(|_| VolumeError::Stopped)??;
        Ok(Self { tx })
    }
}

impl VolumeWatcher {
    /// Changes the volume of the default output, if there is one. The
    /// change is reported like one made anywhere else.
    pub fn set(&self, change: VolumeChange) {
        // The worker is gone only while shutting down; nothing to do then.
        let _ = self.tx.send(Message::Set(change));
    }
}

impl Drop for VolumeWatcher {
    fn drop(&mut self) {
        let _ = self.tx.send(Message::Shutdown);
    }
}

/// COM initialized for the worker thread, uninitialized when dropped.
struct Com;

impl Com {
    fn init() -> windows::core::Result<Self> {
        // SAFETY: called once on the worker thread, before any COM object is
        // created there. The multithreaded apartment lets Core Audio call
        // back on its own threads.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
        Ok(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: balances the successful `CoInitializeEx` in `init`. Every
        // COM object on this thread is declared after the guard, so it is
        // released first.
        unsafe { CoUninitialize() };
    }
}

/// The device enumerator with the default-device subscription, removed
/// when dropped.
struct Devices {
    enumerator: IMMDeviceEnumerator,
    client: IMMNotificationClient,
}

impl Devices {
    fn attach(tx: &Sender<Message>) -> Result<Self, VolumeError> {
        // SAFETY: COM is initialized on this thread by `Com::init`.
        let enumerator: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
                .map_err(VolumeError::Unavailable)?;
        let client: IMMNotificationClient = DeviceEvents { tx: tx.clone() }.into();
        // SAFETY: `client` is a live COM object; it is unregistered in `drop`.
        unsafe { enumerator.RegisterEndpointNotificationCallback(&client) }
            .map_err(VolumeError::Subscribe)?;
        Ok(Self { enumerator, client })
    }
}

impl Drop for Devices {
    fn drop(&mut self) {
        // SAFETY: `client` was registered with this enumerator in `attach`.
        let _ = unsafe {
            self.enumerator
                .UnregisterEndpointNotificationCallback(&self.client)
        };
    }
}

/// The volume control of one output device with the change subscription,
/// removed when dropped.
struct Endpoint {
    volume: IAudioEndpointVolume,
    callback: IAudioEndpointVolumeCallback,
}

impl Endpoint {
    /// Attaches to the current default output, tagging its events with
    /// `generation`.
    fn attach(
        devices: &Devices,
        tx: &Sender<Message>,
        generation: u64,
    ) -> windows::core::Result<Self> {
        // SAFETY: plain COM calls on live objects, on the thread that
        // initialized COM.
        let volume: IAudioEndpointVolume = unsafe {
            let device = devices
                .enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)?;
            device.Activate(CLSCTX_ALL, None)?
        };
        let callback: IAudioEndpointVolumeCallback = VolumeEvents {
            tx: tx.clone(),
            generation,
        }
        .into();
        // SAFETY: `callback` is a live COM object; it is unregistered in `drop`.
        unsafe { volume.RegisterControlChangeNotify(&callback)? };
        Ok(Self { volume, callback })
    }

    fn read(&self) -> windows::core::Result<Level> {
        // SAFETY: plain COM getters on a live object.
        let (scalar, muted) = unsafe {
            (
                self.volume.GetMasterVolumeLevelScalar()?,
                self.volume.GetMute()?.as_bool(),
            )
        };
        Ok(Level::volume(scalar, muted))
    }
}

impl Endpoint {
    fn set(&self, change: VolumeChange) -> windows::core::Result<()> {
        // SAFETY: plain COM setters on a live object. The event context
        // may be left out.
        unsafe {
            match change {
                VolumeChange::Percent(percent) => {
                    let scalar = f32::from(percent.min(100)) / 100.0;
                    self.volume
                        .SetMasterVolumeLevelScalar(scalar, std::ptr::null())?;
                    if percent > 0 && self.volume.GetMute()?.as_bool() {
                        self.volume.SetMute(false, std::ptr::null())?;
                    }
                    Ok(())
                }
                VolumeChange::Mute(on) => self.volume.SetMute(on, std::ptr::null()),
            }
        }
    }
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        // SAFETY: `callback` was registered with this endpoint in `attach`.
        let _ = unsafe { self.volume.UnregisterControlChangeNotify(&self.callback) };
    }
}

/// Posts volume changes of one endpoint to the worker.
#[implement(IAudioEndpointVolumeCallback)]
struct VolumeEvents {
    tx: Sender<Message>,
    generation: u64,
}

impl IAudioEndpointVolumeCallback_Impl for VolumeEvents_Impl {
    fn OnNotify(&self, data: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        // SAFETY: Core Audio passes a valid pointer, or null, that lives for
        // the duration of this call. Only plain fields are copied out.
        if let Some(data) = unsafe { data.as_ref() } {
            // The worker is gone only while shutting down; nothing to do then.
            let _ = self.tx.send(Message::Volume {
                generation: self.generation,
                scalar: data.fMasterVolume,
                muted: data.bMuted.as_bool(),
            });
        }
        Ok(())
    }
}

/// Posts default output device changes to the worker.
#[implement(IMMNotificationClient)]
struct DeviceEvents {
    tx: Sender<Message>,
}

impl IMMNotificationClient_Impl for DeviceEvents_Impl {
    fn OnDefaultDeviceChanged(
        &self,
        flow: EDataFlow,
        role: ERole,
        _id: &PCWSTR,
    ) -> windows::core::Result<()> {
        // Windows reports each role separately; the console role is the one
        // the volume keys and flyout follow.
        if flow == eRender && role == eConsole {
            let _ = self.tx.send(Message::DefaultDeviceChanged);
        }
        Ok(())
    }

    fn OnDeviceStateChanged(
        &self,
        _id: &PCWSTR,
        _state: DEVICE_STATE,
    ) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnDeviceAdded(&self, _id: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnDeviceRemoved(&self, _id: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnPropertyValueChanged(
        &self,
        _id: &PCWSTR,
        _key: &PROPERTYKEY,
    ) -> windows::core::Result<()> {
        Ok(())
    }
}

fn run(
    devices: &Devices,
    tx: &Sender<Message>,
    rx: &Receiver<Message>,
    on_change: impl Fn(VolumeEvent),
) {
    let mut tracker = LevelTracker::default();
    let mut generation = 0;
    let mut endpoint = attach(devices, tx, generation, &mut tracker, &on_change);

    while let Ok(first) = rx.recv() {
        // Take everything that queued up meanwhile and keep the latest.
        let mut device_changed = false;
        let mut latest = None;
        let mut wanted = Vec::new();
        for message in std::iter::once(first).chain(rx.try_iter()) {
            match message {
                Message::Shutdown => return,
                Message::DefaultDeviceChanged => device_changed = true,
                Message::Set(change) => queue(&mut wanted, change),
                Message::Volume {
                    generation: from,
                    scalar,
                    muted,
                } if from == generation => latest = Some(Level::volume(scalar, muted)),
                // A late event from the device used before a switch.
                Message::Volume { .. } => {}
            }
        }

        for change in wanted {
            if let Some(endpoint) = &endpoint
                && let Err(err) = endpoint.set(change)
            {
                tracing::warn!(error = %err, ?change, "the volume did not change");
            }
        }
        if device_changed {
            // Release the old subscription before taking the new one.
            drop(endpoint.take());
            generation += 1;
            endpoint = attach(devices, tx, generation, &mut tracker, &on_change);
        } else if let Some(level) = latest {
            let before = tracker.current();
            match tracker.update(level) {
                Some(change) => {
                    tracing::debug!(
                        percent = change.percent,
                        muted = change.muted,
                        "volume changed"
                    );
                    on_change(VolumeEvent::Changed(change));
                }
                // The first level after a device without one.
                None if tracker.current() != before => {
                    on_change(VolumeEvent::Current(tracker.current()));
                }
                None => {}
            }
        }
    }
}

/// Adds `change` to the ones to make. Dragging the slider asks for many
/// levels in a row, and only the last of them is made.
fn queue(wanted: &mut Vec<VolumeChange>, change: VolumeChange) {
    if let (Some(VolumeChange::Percent(last)), VolumeChange::Percent(percent)) =
        (wanted.last_mut(), change)
    {
        *last = percent;
    } else {
        wanted.push(change);
    }
}

/// Attaches to the default output and sets its level without popping up
/// the island. Returns `None` if there is no output device; the next
/// device change retries.
fn attach(
    devices: &Devices,
    tx: &Sender<Message>,
    generation: u64,
    tracker: &mut LevelTracker,
    on_change: &impl Fn(VolumeEvent),
) -> Option<Endpoint> {
    let before = tracker.current();
    let endpoint = match Endpoint::attach(devices, tx, generation) {
        Ok(endpoint) => Some(endpoint),
        Err(err) => {
            tracing::debug!(error = %err, "no default audio output");
            None
        }
    };
    let level = endpoint
        .as_ref()
        .and_then(|endpoint| match endpoint.read() {
            Ok(level) => Some(level),
            Err(err) => {
                tracing::debug!(error = %err, "failed to read the volume");
                None
            }
        });
    tracker.reset(level);
    // Startup always reports, even without a device, so the sound mark
    // knows there is none.
    if level != before || before.is_none() {
        on_change(VolumeEvent::Current(level));
    }
    endpoint
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_every_kind_of_change_that_queued_up() {
        use VolumeChange::{Mute, Percent};
        let made = |changes: &[VolumeChange]| {
            let mut wanted = Vec::new();
            for &change in changes {
                queue(&mut wanted, change);
            }
            wanted
        };
        assert_eq!(made(&[Percent(30), Mute(true)]), [Percent(30), Mute(true)]);
        assert_eq!(made(&[Mute(true), Percent(30)]), [Mute(true), Percent(30)]);
        // Only the last level of a drag.
        assert_eq!(
            made(&[Percent(10), Percent(20), Percent(30)]),
            [Percent(30)]
        );
        assert_eq!(
            made(&[Percent(10), Percent(20), Mute(false), Percent(30)]),
            [Percent(20), Mute(false), Percent(30)]
        );
    }
}
