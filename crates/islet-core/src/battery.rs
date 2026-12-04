//! Battery: the charge level the island shows and when it pops up.
//!
//! The Windows layer reads the battery and hands a [`BatteryReading`] to
//! [`BatteryState::update`]. The state only reports a [`BatteryChange`]
//! when the reading actually changed, and attaches a [`BatteryAlert`] when
//! the change is worth a popup: the charger was plugged in or out, the
//! battery finished charging, or it ran low.

use serde::Serialize;

/// At or below this level, on battery power, the island warns once.
pub const LOW_PERCENT: u8 = 20;

/// At or below this level, on battery power, the island warns again.
pub const CRITICAL_PERCENT: u8 = 10;

/// How far above a warning level the charge must climb before that warning
/// can show again. Readings hover around a level for a while, and one
/// warning per discharge is enough.
pub const REARM_MARGIN: u8 = 5;

/// One reading of the system battery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatteryReading {
    /// Remaining charge, from 0 to 100.
    pub percent: u8,
    /// Whether a charger is connected.
    pub plugged_in: bool,
    /// Whether the battery is charging right now. A connected charger does
    /// not always charge, for example when the battery is full.
    pub charging: bool,
}

impl BatteryReading {
    /// Creates a reading, clamping `percent` into `0..=100` since the system
    /// reports it as a plain integer.
    #[must_use]
    pub fn new(percent: i32, plugged_in: bool, charging: bool) -> Self {
        let percent = u8::try_from(percent.clamp(0, 100)).unwrap_or(0);
        Self {
            percent,
            plugged_in,
            charging,
        }
    }
}

/// Why the island should pop up the battery activity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BatteryAlert {
    PluggedIn,
    Unplugged,
    /// The battery reached 100% while plugged in.
    Charged,
    /// The charge fell to [`LOW_PERCENT`] on battery power.
    Low,
    /// The charge fell to [`CRITICAL_PERCENT`] on battery power.
    Critical,
}

/// What changed since the last reported reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatteryChange {
    /// The latest reading, or `None` if the system has no battery.
    pub reading: Option<BatteryReading>,
    /// Set when the change should pop up the battery activity.
    pub alert: Option<BatteryAlert>,
}

/// The battery reading the island currently knows about.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BatteryState {
    current: Option<BatteryReading>,
    low_armed: bool,
    critical_armed: bool,
}

impl BatteryState {
    /// The latest reading, if the system has a battery.
    #[must_use]
    pub fn current(&self) -> Option<BatteryReading> {
        self.current
    }

    /// Records the latest reading and returns what changed, or `None` if it
    /// is the same as before.
    ///
    /// The first reading never alerts, so starting the app does not pop up
    /// the island.
    pub fn update(&mut self, reading: Option<BatteryReading>) -> Option<BatteryChange> {
        if reading == self.current {
            return None;
        }
        let previous = self.current;
        self.current = reading;

        let Some(next) = reading else {
            return Some(BatteryChange {
                reading,
                alert: None,
            });
        };
        let alert = match previous {
            Some(previous) => self.alert(previous, next),
            None => {
                // Only warn about levels the battery falls to from now on.
                self.low_armed = next.plugged_in || next.percent > LOW_PERCENT;
                self.critical_armed = next.plugged_in || next.percent > CRITICAL_PERCENT;
                None
            }
        };
        Some(BatteryChange { reading, alert })
    }

    fn alert(&mut self, previous: BatteryReading, next: BatteryReading) -> Option<BatteryAlert> {
        if next.plugged_in || next.percent >= LOW_PERCENT + REARM_MARGIN {
            self.low_armed = true;
        }
        if next.plugged_in || next.percent >= CRITICAL_PERCENT + REARM_MARGIN {
            self.critical_armed = true;
        }

        if next.plugged_in != previous.plugged_in {
            return Some(if next.plugged_in {
                BatteryAlert::PluggedIn
            } else {
                BatteryAlert::Unplugged
            });
        }
        if next.plugged_in {
            return (next.percent == 100 && previous.percent < 100)
                .then_some(BatteryAlert::Charged);
        }
        if next.percent <= CRITICAL_PERCENT && self.critical_armed {
            // A critical warning covers the low one too.
            self.critical_armed = false;
            self.low_armed = false;
            return Some(BatteryAlert::Critical);
        }
        if next.percent <= LOW_PERCENT && self.low_armed {
            self.low_armed = false;
            return Some(BatteryAlert::Low);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on_battery(percent: i32) -> Option<BatteryReading> {
        Some(BatteryReading::new(percent, false, false))
    }

    fn charging(percent: i32) -> Option<BatteryReading> {
        Some(BatteryReading::new(percent, true, true))
    }

    /// Feeds `readings` in order and returns the alert of each change.
    fn alerts(
        state: &mut BatteryState,
        readings: &[Option<BatteryReading>],
    ) -> Vec<Option<BatteryAlert>> {
        readings
            .iter()
            .map(|r| state.update(*r).and_then(|change| change.alert))
            .collect()
    }

    #[test]
    fn clamps_percent() {
        assert_eq!(BatteryReading::new(-5, false, false).percent, 0);
        assert_eq!(BatteryReading::new(42, false, false).percent, 42);
        assert_eq!(BatteryReading::new(255, false, false).percent, 100);
    }

    #[test]
    fn first_reading_reports_without_alert() {
        let mut state = BatteryState::default();
        let change = state.update(on_battery(5));
        assert_eq!(
            change,
            Some(BatteryChange {
                reading: on_battery(5),
                alert: None,
            })
        );
        assert_eq!(state.current(), on_battery(5));
    }

    #[test]
    fn ignores_identical_readings() {
        let mut state = BatteryState::default();
        assert!(state.update(on_battery(50)).is_some());
        assert_eq!(state.update(on_battery(50)), None);
    }

    #[test]
    fn level_changes_report_quietly() {
        let mut state = BatteryState::default();
        assert_eq!(
            alerts(
                &mut state,
                &[on_battery(60), on_battery(59), charging(59), charging(60)]
            ),
            [None, None, Some(BatteryAlert::PluggedIn), None]
        );
    }

    #[test]
    fn alerts_on_plug_and_unplug() {
        let mut state = BatteryState::default();
        let plugged_not_charging = Some(BatteryReading::new(80, true, false));
        assert_eq!(
            alerts(
                &mut state,
                &[
                    on_battery(80),
                    plugged_not_charging,
                    charging(80),
                    on_battery(80)
                ]
            ),
            [
                None,
                Some(BatteryAlert::PluggedIn),
                None,
                Some(BatteryAlert::Unplugged)
            ]
        );
    }

    #[test]
    fn alerts_when_fully_charged() {
        let mut state = BatteryState::default();
        let full = Some(BatteryReading::new(100, true, false));
        assert_eq!(
            alerts(&mut state, &[charging(99), charging(100), full]),
            [None, Some(BatteryAlert::Charged), None]
        );
    }

    #[test]
    fn warns_once_when_low_then_critical() {
        let mut state = BatteryState::default();
        assert_eq!(
            alerts(
                &mut state,
                &[
                    on_battery(22),
                    on_battery(21),
                    on_battery(20),
                    on_battery(19),
                    on_battery(11),
                    on_battery(10),
                    on_battery(9)
                ]
            ),
            [
                None,
                None,
                Some(BatteryAlert::Low),
                None,
                None,
                Some(BatteryAlert::Critical),
                None
            ]
        );
    }

    #[test]
    fn hovering_around_the_threshold_warns_once() {
        let mut state = BatteryState::default();
        assert_eq!(
            alerts(
                &mut state,
                &[
                    on_battery(21),
                    on_battery(20),
                    on_battery(21),
                    on_battery(20)
                ]
            ),
            [None, Some(BatteryAlert::Low), None, None]
        );
    }

    #[test]
    fn rearms_after_charging() {
        let mut state = BatteryState::default();
        assert_eq!(
            alerts(
                &mut state,
                &[
                    on_battery(21),
                    on_battery(20),
                    charging(20),
                    on_battery(20),
                    on_battery(19)
                ]
            ),
            [
                None,
                Some(BatteryAlert::Low),
                Some(BatteryAlert::PluggedIn),
                Some(BatteryAlert::Unplugged),
                Some(BatteryAlert::Low)
            ]
        );
    }

    #[test]
    fn rearms_after_climbing_past_the_margin() {
        let mut state = BatteryState::default();
        let climb = i32::from(LOW_PERCENT + REARM_MARGIN);
        assert_eq!(
            alerts(
                &mut state,
                &[
                    on_battery(21),
                    on_battery(20),
                    on_battery(climb),
                    on_battery(20)
                ]
            ),
            [None, Some(BatteryAlert::Low), None, Some(BatteryAlert::Low)]
        );
    }

    #[test]
    fn starting_low_skips_the_low_warning() {
        let mut state = BatteryState::default();
        assert_eq!(
            alerts(
                &mut state,
                &[on_battery(15), on_battery(14), on_battery(10)]
            ),
            [None, None, Some(BatteryAlert::Critical)]
        );
    }

    #[test]
    fn critical_drop_skips_low() {
        let mut state = BatteryState::default();
        assert_eq!(
            alerts(&mut state, &[on_battery(30), on_battery(8), on_battery(18)]),
            [None, Some(BatteryAlert::Critical), None]
        );
    }

    #[test]
    fn losing_the_battery_reports_without_alert() {
        let mut state = BatteryState::default();
        state.update(on_battery(50));
        assert_eq!(
            state.update(None),
            Some(BatteryChange {
                reading: None,
                alert: None,
            })
        );
        assert_eq!(state.update(None), None);
    }

    #[test]
    fn serializes_for_the_ui() {
        let json = serde_json::to_value(BatteryReading::new(42, true, false)).expect("serialize");
        assert_eq!(
            json,
            serde_json::json!({"percent": 42, "pluggedIn": true, "charging": false})
        );
        let json = serde_json::to_value(BatteryAlert::PluggedIn).expect("serialize");
        assert_eq!(json, "pluggedIn");
    }
}
