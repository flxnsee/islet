//! Quick settings: the radios, the brightness and the Wi-Fi networks.

use std::cmp::Reverse;

use serde::{Deserialize, Serialize};

use crate::status::MAX_BARS;

/// A radio the user can turn on and off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RadioKind {
    Wifi,
    Bluetooth,
}

/// What the quick settings show besides the network and the sound.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickState {
    /// Whether Wi-Fi is on. `None` without a Wi-Fi radio.
    pub wifi: Option<bool>,
    /// Whether Bluetooth is on. `None` without a Bluetooth radio.
    pub bluetooth: Option<bool>,
    /// Brightness of the built-in display, from 0 to 100. `None` without
    /// one.
    pub brightness: Option<u8>,
}

/// One change made in the quick settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum QuickCommand {
    Volume { percent: u8 },
    Mute { on: bool },
    Brightness { percent: u8 },
    Radio { kind: RadioKind, on: bool },
}

/// A Wi-Fi network in reach.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WifiNetwork {
    pub name: String,
    /// Signal strength, from 0 to [`MAX_BARS`].
    pub bars: u8,
    /// Whether it needs a password.
    pub secured: bool,
    /// Whether Windows knows how to connect to it.
    pub saved: bool,
    pub connected: bool,
}

/// Signal bars for a quality from 0 to 100.
#[must_use]
pub fn bars(quality: u32) -> u8 {
    let bars = quality.min(100).div_ceil(100 / u32::from(MAX_BARS));
    u8::try_from(bars).unwrap_or(MAX_BARS)
}

/// The networks to list: each once, hidden ones left out, the connected
/// one first, then those Windows knows, then by signal.
#[must_use]
pub fn network_list(found: Vec<WifiNetwork>) -> Vec<WifiNetwork> {
    let mut list: Vec<WifiNetwork> = Vec::new();
    for network in found {
        if network.name.trim().is_empty() {
            continue;
        }
        // Windows lists a network once for each saved profile and adapter.
        match list.iter_mut().find(|known| known.name == network.name) {
            Some(known) => {
                known.bars = known.bars.max(network.bars);
                known.secured &= network.secured;
                known.saved |= network.saved;
                known.connected |= network.connected;
            }
            None => list.push(network),
        }
    }
    list.sort_by_key(|network| Reverse((network.connected, network.saved, network.bars)));
    list
}

/// The brightness level closest to `wanted` among those the display has.
#[must_use]
pub fn nearest_level(levels: &[u8], wanted: u8) -> Option<u8> {
    levels
        .iter()
        .copied()
        .min_by_key(|&level| level.abs_diff(wanted))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network(name: &str, bars: u8, saved: bool, connected: bool) -> WifiNetwork {
        WifiNetwork {
            name: name.to_owned(),
            bars,
            secured: true,
            saved,
            connected,
        }
    }

    #[test]
    fn counts_bars() {
        assert_eq!(
            [0, 1, 20, 21, 99, 100, 500].map(bars),
            [0, 1, 1, 2, 5, 5, 5]
        );
    }

    #[test]
    fn lists_each_network_once_in_order() {
        let list = network_list(vec![
            network("Weak", 1, false, false),
            network("", 5, false, false),
            network("Home", 2, true, false),
            network("Home", 4, false, true),
            network("Cafe", 1, true, false),
            network("Strong", 5, false, false),
        ]);
        let names: Vec<&str> = list.iter().map(|network| network.name.as_str()).collect();
        assert_eq!(names, ["Home", "Cafe", "Strong", "Weak"]);
        assert_eq!(list[0], network("Home", 4, true, true));
    }

    #[test]
    fn picks_the_nearest_brightness() {
        assert_eq!(nearest_level(&[0, 25, 50, 100], 40), Some(50));
        assert_eq!(nearest_level(&[], 40), None);
    }

    #[test]
    fn reads_what_the_ui_sends() {
        let command: QuickCommand =
            serde_json::from_str(r#"{"type":"radio","kind":"wifi","on":true}"#).expect("command");
        assert_eq!(
            command,
            QuickCommand::Radio {
                kind: RadioKind::Wifi,
                on: true
            }
        );
    }
}
