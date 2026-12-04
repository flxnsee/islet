//! Levels: the volume and brightness popups.
//!
//! The Windows layer reads a level and hands it to [`LevelTracker`]. The
//! tracker remembers the last level of each kind and only reports a change
//! the user made, so starting the app or switching the audio device does
//! not pop up the island.

use serde::Serialize;

/// Which level changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LevelKind {
    /// Master volume of the default audio output.
    Volume,
    /// Brightness of the built-in display.
    Brightness,
}

/// One reading of a volume or brightness level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Level {
    pub kind: LevelKind,
    /// From 0 to 100.
    pub percent: u8,
    /// Whether the output is muted. Always `false` for brightness.
    pub muted: bool,
}

impl Level {
    /// A volume level from the system's `0.0..=1.0` scalar.
    #[must_use]
    pub fn volume(scalar: f32, muted: bool) -> Self {
        Self {
            kind: LevelKind::Volume,
            percent: percent_from_scalar(scalar),
            muted,
        }
    }

    /// A brightness level from the system's percentage, clamped to 100.
    #[must_use]
    pub fn brightness(percent: u32) -> Self {
        Self {
            kind: LevelKind::Brightness,
            percent: u8::try_from(percent.min(100)).unwrap_or(100),
            muted: false,
        }
    }
}

/// Converts a `0.0..=1.0` scalar to a whole percentage, the way the
/// Windows volume flyout rounds it.
#[must_use]
// The clamp keeps the value within 0..=100, so the cast cannot truncate.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn percent_from_scalar(scalar: f32) -> u8 {
    if !scalar.is_finite() {
        return 0;
    }
    (scalar.clamp(0.0, 1.0) * 100.0).round() as u8
}

/// The last known level of one kind.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LevelTracker {
    current: Option<Level>,
}

impl LevelTracker {
    /// The last known level, if any.
    #[must_use]
    pub fn current(&self) -> Option<Level> {
        self.current
    }

    /// Sets the level without reporting it, for example at startup or when
    /// the default audio device changes. `None` forgets the level, so the
    /// next [`update`](Self::update) only sets it again.
    pub fn reset(&mut self, level: Option<Level>) {
        self.current = level;
    }

    /// Records `level` and returns it if the island should pop up: the
    /// level was known before and its percentage or mute state changed.
    ///
    /// The system raises events for changes too small to show, such as a
    /// slider moving between two whole percentages; those return `None`.
    pub fn update(&mut self, level: Level) -> Option<Level> {
        let previous = self.current.replace(level);
        match previous {
            Some(previous) if previous != level => Some(level),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_scalars_to_percent() {
        assert_eq!(percent_from_scalar(0.0), 0);
        assert_eq!(percent_from_scalar(0.004), 0);
        assert_eq!(percent_from_scalar(0.005), 1);
        assert_eq!(percent_from_scalar(0.42), 42);
        assert_eq!(percent_from_scalar(1.0), 100);
    }

    #[test]
    fn clamps_odd_scalars() {
        assert_eq!(percent_from_scalar(-0.5), 0);
        assert_eq!(percent_from_scalar(1.5), 100);
        assert_eq!(percent_from_scalar(f32::NAN), 0);
        assert_eq!(percent_from_scalar(f32::INFINITY), 0);
    }

    #[test]
    fn clamps_brightness() {
        assert_eq!(Level::brightness(70).percent, 70);
        assert_eq!(Level::brightness(250).percent, 100);
    }

    #[test]
    fn first_reading_is_silent() {
        let mut tracker = LevelTracker::default();
        assert_eq!(tracker.update(Level::volume(0.3, false)), None);
        assert_eq!(tracker.current(), Some(Level::volume(0.3, false)));
    }

    #[test]
    fn reports_real_changes_only() {
        let mut tracker = LevelTracker::default();
        tracker.reset(Some(Level::volume(0.30, false)));
        assert_eq!(tracker.update(Level::volume(0.301, false)), None);
        assert_eq!(
            tracker.update(Level::volume(0.32, false)),
            Some(Level::volume(0.32, false))
        );
        assert_eq!(tracker.update(Level::volume(0.32, false)), None);
    }

    #[test]
    fn reports_mute_toggles() {
        let mut tracker = LevelTracker::default();
        tracker.reset(Some(Level::volume(0.5, false)));
        assert_eq!(
            tracker.update(Level::volume(0.5, true)),
            Some(Level::volume(0.5, true))
        );
        assert_eq!(
            tracker.update(Level::volume(0.5, false)),
            Some(Level::volume(0.5, false))
        );
    }

    #[test]
    fn reset_is_silent() {
        let mut tracker = LevelTracker::default();
        tracker.reset(Some(Level::volume(0.5, false)));
        tracker.reset(Some(Level::volume(0.9, false)));
        assert_eq!(tracker.update(Level::volume(0.9, false)), None);

        tracker.reset(None);
        assert_eq!(tracker.update(Level::volume(0.1, false)), None);
    }

    #[test]
    fn serializes_for_the_ui() {
        let json = serde_json::to_value(Level::volume(0.42, true)).expect("serialize");
        assert_eq!(
            json,
            serde_json::json!({"kind": "volume", "percent": 42, "muted": true})
        );
        let json = serde_json::to_value(Level::brightness(70)).expect("serialize");
        assert_eq!(
            json,
            serde_json::json!({"kind": "brightness", "percent": 70, "muted": false})
        );
    }
}
