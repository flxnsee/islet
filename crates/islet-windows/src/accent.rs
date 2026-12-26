//! The accent color chosen in Windows' settings.
//!
//! `UISettings` is a documented WinRT API that raises an event when the
//! system's colors change, so nothing is polled.

use islet_core::accent::Rgb;
use windows::Foundation::TypedEventHandler;
use windows::UI::ViewManagement::{UIColorType, UISettings};

/// Errors from starting the accent color watcher.
#[derive(Debug, thiserror::Error)]
pub enum AccentError {
    #[error("failed to read the accent color")]
    Read(#[source] windows::core::Error),
    #[error("failed to subscribe to color changes")]
    Subscribe(#[source] windows::core::Error),
}

/// Watches the accent color until it is dropped.
#[derive(Debug)]
pub struct AccentWatcher {
    /// Kept, since the event stops when its source is gone.
    settings: UISettings,
    token: i64,
}

impl AccentWatcher {
    /// Starts watching. `on_change` runs with the color now, then on a
    /// system thread whenever Windows' colors change, which may leave the
    /// accent color as it was.
    ///
    /// # Errors
    ///
    /// Returns an error if the color cannot be read or followed.
    pub fn start(on_change: impl Fn(Rgb) + Send + Sync + 'static) -> Result<Self, AccentError> {
        let settings = UISettings::new().map_err(AccentError::Read)?;
        let now = read(&settings).map_err(AccentError::Read)?;
        on_change(now);
        let handler = TypedEventHandler::new(move |sender: windows::core::Ref<UISettings>, _| {
            on_change(read(sender.ok()?)?);
            Ok(())
        });
        let token = settings
            .ColorValuesChanged(&handler)
            .map_err(AccentError::Subscribe)?;
        Ok(Self { settings, token })
    }
}

impl Drop for AccentWatcher {
    fn drop(&mut self) {
        let _ = self.settings.RemoveColorValuesChanged(self.token);
    }
}

fn read(settings: &UISettings) -> windows::core::Result<Rgb> {
    let color = settings.GetColorValue(UIColorType::Accent)?;
    Ok(Rgb {
        r: color.R,
        g: color.G,
        b: color.B,
    })
}
