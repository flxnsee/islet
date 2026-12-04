//! Brightness of the built-in display through power setting notifications.
//!
//! Windows reports the current brightness of the built-in panel as the
//! documented `GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS` power setting.
//! `RegisterPowerSettingNotification` with a callback delivers it without a
//! window or WMI query: once right after registering, then on every change
//! from the brightness keys, the quick settings slider or other apps.
//!
//! External monitors are not covered: their brightness lives in the monitor
//! itself. On a PC without a built-in panel the callback never runs and the
//! island never shows the brightness popup.
//!
//! The callback only posts a message to one worker thread, so nothing is
//! polled. Dragging the slider raises a burst of events; the worker reads
//! whatever has queued up and reports only the latest level.

use std::ffi::c_void;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use islet_core::level::{Level, LevelTracker};
use windows::Win32::Foundation::{ERROR_SUCCESS, HANDLE};
use windows::Win32::System::Power::{
    DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, HPOWERNOTIFY, POWERBROADCAST_SETTING,
    RegisterPowerSettingNotification, UnregisterPowerSettingNotification,
};
use windows::Win32::System::SystemServices::GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS;
use windows::Win32::UI::WindowsAndMessaging::{DEVICE_NOTIFY_CALLBACK, PBT_POWERSETTINGCHANGE};

/// Errors from starting the brightness watcher.
#[derive(Debug, thiserror::Error)]
pub enum BrightnessError {
    #[error("failed to subscribe to brightness changes")]
    Subscribe(#[source] windows::core::Error),
    #[error("failed to start the brightness thread")]
    Thread(#[source] std::io::Error),
}

enum Message {
    Brightness(u32),
    Shutdown,
}

/// Watches the brightness of the built-in display.
///
/// Dropping the watcher unsubscribes and stops the worker thread.
#[derive(Debug)]
pub struct BrightnessWatcher {
    tx: Sender<Message>,
    registration: HPOWERNOTIFY,
}

impl BrightnessWatcher {
    /// Starts watching. `on_change` runs on the worker thread whenever the
    /// brightness changes, but not for the level reported at startup.
    ///
    /// # Errors
    ///
    /// Returns an error if the worker thread cannot start or the power
    /// setting cannot be subscribed to.
    pub fn start(on_change: impl Fn(Level) + Send + 'static) -> Result<Self, BrightnessError> {
        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .name("islet-brightness".to_owned())
            .spawn(move || run(&rx, on_change))
            .map_err(BrightnessError::Thread)?;

        // Windows may still be running a callback while it unregisters, and
        // documents no point after which the context is no longer read. One
        // small sender is leaked per watcher, which is created once, so the
        // context stays valid for as long as the process.
        let context: &'static Sender<Message> = Box::leak(Box::new(tx.clone()));
        let mut params = DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
            Callback: Some(on_power_setting),
            Context: std::ptr::from_ref(context).cast_mut().cast(),
        };
        // SAFETY: with `DEVICE_NOTIFY_CALLBACK` the recipient handle points
        // at the subscribe parameters, which Windows copies during the call.
        // The callback matches the documented signature and its context is
        // valid for the rest of the process.
        let registration = unsafe {
            RegisterPowerSettingNotification(
                HANDLE(std::ptr::from_mut(&mut params).cast()),
                &GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS,
                DEVICE_NOTIFY_CALLBACK,
            )
        };
        match registration {
            Ok(registration) => Ok(Self { tx, registration }),
            Err(err) => {
                let _ = tx.send(Message::Shutdown);
                Err(BrightnessError::Subscribe(err))
            }
        }
    }
}

impl Drop for BrightnessWatcher {
    fn drop(&mut self) {
        // SAFETY: `registration` came from a successful registration and is
        // unregistered only here.
        let _ = unsafe { UnregisterPowerSettingNotification(self.registration) };
        let _ = self.tx.send(Message::Shutdown);
    }
}

/// Posts the brightness from a power setting notification to the worker.
unsafe extern "system" fn on_power_setting(
    context: *const c_void,
    kind: u32,
    setting: *const c_void,
) -> u32 {
    if kind == PBT_POWERSETTINGCHANGE {
        // SAFETY: `context` is the leaked sender passed at registration, so
        // it is valid and never freed. For `PBT_POWERSETTINGCHANGE`, Windows
        // passes a `POWERBROADCAST_SETTING` followed by `DataLength` bytes,
        // valid for the duration of this call.
        let (tx, brightness) = unsafe {
            let tx = &*context.cast::<Sender<Message>>();
            (tx, read_brightness(setting.cast()))
        };
        if let Some(percent) = brightness {
            // The worker is gone only while shutting down; nothing to do then.
            let _ = tx.send(Message::Brightness(percent));
        }
    }
    ERROR_SUCCESS.0
}

/// Reads the brightness percentage out of a power setting notification.
///
/// # Safety
///
/// `setting` must be null or point to a `POWERBROADCAST_SETTING` followed
/// by `DataLength` bytes of data.
unsafe fn read_brightness(setting: *const POWERBROADCAST_SETTING) -> Option<u32> {
    // SAFETY: guaranteed by the caller.
    let header = unsafe { setting.as_ref() }?;
    if header.PowerSetting != GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS
        || usize::try_from(header.DataLength).ok()? < size_of::<u32>()
    {
        return None;
    }
    // SAFETY: `Data` holds at least four bytes, checked above. It is not
    // aligned for a `u32`, hence the unaligned read.
    Some(unsafe {
        std::ptr::addr_of!(header.Data)
            .cast::<u32>()
            .read_unaligned()
    })
}

fn run(rx: &Receiver<Message>, on_change: impl Fn(Level)) {
    let mut tracker = LevelTracker::default();
    while let Ok(first) = rx.recv() {
        // Take everything that queued up meanwhile and keep the latest.
        let mut latest = None;
        for message in std::iter::once(first).chain(rx.try_iter()) {
            match message {
                Message::Shutdown => return,
                Message::Brightness(percent) => latest = Some(Level::brightness(percent)),
            }
        }
        // The first reading, sent right after registering, is only recorded.
        if let Some(change) = latest.and_then(|level| tracker.update(level)) {
            tracing::debug!(percent = change.percent, "brightness changed");
            on_change(change);
        }
    }
}
