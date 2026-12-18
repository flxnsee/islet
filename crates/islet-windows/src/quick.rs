//! Quick settings: the radios through `Windows.Devices.Radios`, and the
//! brightness of the built-in display through its driver's documented
//! control codes.
//!
//! Nothing here watches for changes: the quick settings read it all when
//! they open.

use islet_core::quick::{QuickState, RadioKind, nearest_level};
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind as NativeKind, RadioState};
use windows::Win32::Devices::Display::{
    DISPLAY_BRIGHTNESS, DISPLAYPOLICY_AC, DISPLAYPOLICY_DC, IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS,
    IOCTL_VIDEO_QUERY_SUPPORTED_BRIGHTNESS, IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS,
};
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::core::w;

/// Errors from changing a quick setting.
#[derive(Debug, thiserror::Error)]
pub enum QuickError {
    #[error("the built-in display does not take a brightness")]
    Brightness(#[source] windows::core::Error),
    #[error("the radio did not switch")]
    Radio(#[source] windows::core::Error),
    #[error("windows does not let apps switch the radio")]
    Refused,
    #[error("there is no such radio")]
    Missing,
}

/// The quick settings now. Takes a few milliseconds.
#[must_use]
pub fn state() -> QuickState {
    QuickState {
        wifi: radio_on(RadioKind::Wifi),
        bluetooth: radio_on(RadioKind::Bluetooth),
        brightness: brightness().ok(),
    }
}

fn radios(kind: RadioKind) -> windows::core::Result<Vec<Radio>> {
    let wanted = match kind {
        RadioKind::Wifi => NativeKind::WiFi,
        RadioKind::Bluetooth => NativeKind::Bluetooth,
    };
    let mut matching = Vec::new();
    for radio in Radio::GetRadiosAsync()?.join()? {
        if radio.Kind()? == wanted {
            matching.push(radio);
        }
    }
    Ok(matching)
}

fn radio_on(kind: RadioKind) -> Option<bool> {
    match radios(kind).and_then(|devices| {
        if devices.is_empty() {
            return Ok(None);
        }
        for device in devices {
            if device.State()? == RadioState::On {
                return Ok(Some(true));
            }
        }
        Ok(Some(false))
    }) {
        Ok(on) => on,
        Err(err) => {
            tracing::debug!(error = %err, ?kind, "failed to read a radio");
            None
        }
    }
}

/// Switches all available adapters of the requested kind.
///
/// # Errors
///
/// Returns an error if there is no such radio or it does not switch.
pub fn set_radio(kind: RadioKind, on: bool) -> Result<(), QuickError> {
    let devices = radios(kind).map_err(QuickError::Radio)?;
    if devices.is_empty() {
        return Err(QuickError::Missing);
    }
    let state = if on { RadioState::On } else { RadioState::Off };
    let mut failure = None;
    for device in devices {
        match device.State().map_err(QuickError::Radio)? {
            RadioState::Disabled | RadioState::Unknown => continue,
            current if current == state => continue,
            _ => {}
        }
        match device
            .SetStateAsync(state)
            .and_then(|operation| operation.join())
        {
            Ok(RadioAccessStatus::Allowed) => {}
            Ok(_) => failure = Some(QuickError::Refused),
            Err(err) => failure = Some(QuickError::Radio(err)),
        }
    }
    failure.map_or(Ok(()), Err)
}

/// The built-in display's driver, closed when dropped.
struct Display(HANDLE);

impl Display {
    fn open() -> windows::core::Result<Self> {
        // SAFETY: the name is a valid static string, the documented name
        // of the built-in display.
        unsafe {
            CreateFileW(
                w!(r"\\.\LCD"),
                (GENERIC_READ | GENERIC_WRITE).0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )
        }
        .map(Self)
    }

    fn read<const N: usize>(&self, code: u32) -> windows::core::Result<Vec<u8>> {
        let mut data = [0u8; N];
        let mut len = 0u32;
        // SAFETY: the driver writes at most the size passed into `data`.
        unsafe {
            DeviceIoControl(
                self.0,
                code,
                None,
                0,
                Some(data.as_mut_ptr().cast()),
                u32::try_from(N).unwrap_or(0),
                Some(&raw mut len),
                None,
            )?;
        }
        Ok(data.into_iter().take(len as usize).collect())
    }
}

impl Drop for Display {
    fn drop(&mut self) {
        // SAFETY: the handle came from `CreateFileW` and is closed once.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Brightness of the built-in display, from 0 to 100.
fn brightness() -> windows::core::Result<u8> {
    let data = Display::open()?.read::<3>(IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS)?;
    let mut power = SYSTEM_POWER_STATUS::default();
    // SAFETY: `power` outlives the call. If it fails, the PC counts as
    // plugged in.
    let _ = unsafe { GetSystemPowerStatus(&raw mut power) };
    // The policy, then the level plugged in and the one on battery.
    let at = if power.ACLineStatus == 0 { 2 } else { 1 };
    data.get(at)
        .map(|&level| level.min(100))
        .ok_or_else(windows::core::Error::empty)
}

/// Sets the brightness of the built-in display, from 0 to 100.
///
/// # Errors
///
/// Returns an error without such a display, or if it does not take it.
pub fn set_brightness(percent: u8) -> Result<(), QuickError> {
    let set = || -> windows::core::Result<()> {
        let display = Display::open()?;
        let levels = display.read::<256>(IOCTL_VIDEO_QUERY_SUPPORTED_BRIGHTNESS)?;
        let level = nearest_level(&levels, percent).unwrap_or(percent.min(100));
        let wanted = DISPLAY_BRIGHTNESS {
            ucDisplayPolicy: u8::try_from(DISPLAYPOLICY_AC | DISPLAYPOLICY_DC).unwrap_or(3),
            ucACBrightness: level,
            ucDCBrightness: level,
        };
        // SAFETY: the driver reads `wanted`, of the size passed.
        unsafe {
            DeviceIoControl(
                display.0,
                IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS,
                Some((&raw const wanted).cast()),
                u32::try_from(size_of::<DISPLAY_BRIGHTNESS>()).unwrap_or(0),
                None,
                0,
                None,
                None,
            )
        }
    };
    set().map_err(QuickError::Brightness)
}
