//! The tray's icons: what apps say about the icons they put in the
//! notification area, and what a click on one tells the app.
//!
//! An app puts an icon in the tray with `Shell_NotifyIcon`, which sends the
//! taskbar a message. The Windows layer receives those messages (see
//! `islet_windows::tray_host`), [`TrayMessage::parse`] reads them, and
//! [`TrayIcons`] keeps the icons the UI shows.

use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

/// The message's first four bytes, which tell it from anything else.
const SIGNATURE: u32 = 0x3475_3423;

/// Bytes before the icon's own data: the signature and the action.
const HEADER: usize = 8;

const NIF_MESSAGE: u32 = 0x01;
const NIF_ICON: u32 = 0x02;
const NIF_TIP: u32 = 0x04;
const NIF_STATE: u32 = 0x08;
const NIF_GUID: u32 = 0x20;

const NIS_HIDDEN: u32 = 0x01;

/// Characters in a tooltip, with the closing null.
const TIP_LEN: usize = 128;

/// Windows' own icons that the island already has marks for, by the first
/// part of their id: the network, the volume, the battery and the
/// notification center.
const SYSTEM_ICONS: [u32; 4] = [0x7820_AE73, 0x7820_AE74, 0x7820_AE75, 0x7820_AE76];

/// What an app does with its icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Add,
    Modify,
    Delete,
    /// Moves the keyboard focus to the tray.
    SetFocus,
    /// Chooses how clicks are told to the app.
    SetVersion(u32),
}

/// One message from an app about its icon. What it leaves alone is `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayMessage {
    pub action: TrayAction,
    /// The app's window that hears about clicks.
    pub window: u32,
    /// The app's own number for the icon.
    pub number: u32,
    /// The icon's id, for an app that uses one instead of its window.
    pub guid: Option<[u8; 16]>,
    /// The message that tells the window about clicks.
    pub callback: Option<u32>,
    /// The icon's handle, or 0 for none.
    pub icon: Option<u32>,
    pub tip: Option<String>,
    pub hidden: Option<bool>,
}

impl TrayMessage {
    /// Reads a message, or returns `None` if it is not about an icon.
    #[must_use]
    pub fn parse(data: &[u8]) -> Option<Self> {
        if word(data, 0)? != SIGNATURE {
            return None;
        }
        let action = word(data, 4)?;
        let icon = data.get(HEADER..)?;
        let window = word(icon, 4)?;
        let number = word(icon, 8)?;
        let flags = word(icon, 12)?;
        let action = match action {
            0 => TrayAction::Add,
            1 => TrayAction::Modify,
            2 => TrayAction::Delete,
            3 => TrayAction::SetFocus,
            4 => TrayAction::SetVersion(word(icon, 800).unwrap_or(0)),
            _ => return None,
        };
        let has = |flag: u32| flags & flag != 0;
        // The state only counts where its mask says so.
        let hidden = has(NIF_STATE)
            .then(|| Some((word(icon, 280)?, word(icon, 284)?)))
            .flatten()
            .filter(|(_, mask)| mask & NIS_HIDDEN != 0)
            .map(|(state, _)| state & NIS_HIDDEN != 0);
        let guid = has(NIF_GUID)
            .then(|| icon.get(936..952)?.try_into().ok())
            .flatten()
            .filter(|guid| *guid != [0; 16]);
        Some(Self {
            action,
            window,
            number,
            guid,
            callback: has(NIF_MESSAGE).then(|| word(icon, 16)).flatten(),
            icon: has(NIF_ICON).then(|| word(icon, 20)).flatten(),
            tip: has(NIF_TIP).then(|| text(icon, 24, TIP_LEN)),
            hidden,
        })
    }
}

/// Which icon an app asks the place of, and which corner of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaceQuery {
    /// The bottom right corner, rather than the top left one.
    pub far: bool,
    pub window: u32,
    pub number: u32,
    pub guid: Option<[u8; 16]>,
}

impl PlaceQuery {
    /// Reads a query, or returns `None` if it is not one.
    #[must_use]
    pub fn parse(data: &[u8]) -> Option<Self> {
        if word(data, 0)? != SIGNATURE {
            return None;
        }
        let far = match word(data, 4)? {
            1 => false,
            2 => true,
            _ => return None,
        };
        Some(Self {
            far,
            window: word(data, 16)?,
            number: word(data, 20)?,
            guid: data
                .get(24..40)
                .and_then(|guid| guid.try_into().ok())
                .filter(|guid| *guid != [0; 16]),
        })
    }
}

fn word(data: &[u8], at: usize) -> Option<u32> {
    let bytes = data.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes(bytes.try_into().ok()?))
}

/// Up to `len` UTF-16 characters, ending at the first null.
fn text(data: &[u8], at: usize, len: usize) -> String {
    let units: Vec<u16> = data
        .get(at..)
        .unwrap_or_default()
        .as_chunks::<2>()
        .0
        .iter()
        .take(len)
        .map(|&pair| u16::from_le_bytes(pair))
        .take_while(|&unit| unit != 0)
        .collect();
    String::from_utf16_lossy(&units).trim().to_owned()
}

/// A tray icon as the UI shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayIcon {
    pub id: u64,
    /// The tooltip, which may have several lines.
    pub tip: String,
    /// The picture, as a `data:` URL.
    pub image: String,
}

/// A click on a tray icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TrayClick {
    Left,
    /// The second click of a double click.
    Double,
    Right,
    Middle,
}

/// The messages that tell an app's window about a click.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClickMessages {
    pub window: u32,
    pub message: u32,
    /// The two parameters of each message, in order.
    pub params: Vec<(u32, u32)>,
}

const WM_CONTEXTMENU: u32 = 0x007B;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONDOWN: u32 = 0x0204;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_MBUTTONDOWN: u32 = 0x0207;
const WM_MBUTTONUP: u32 = 0x0208;
const NIN_SELECT: u32 = 0x0400;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    id: u64,
    window: u32,
    number: u32,
    guid: Option<[u8; 16]>,
    callback: u32,
    version: u32,
    tip: String,
    image: Option<String>,
    hidden: bool,
}

impl Entry {
    fn is(&self, window: u32, number: u32, guid: Option<[u8; 16]>) -> bool {
        match guid {
            Some(guid) => self.guid == Some(guid),
            None => self.window == window && self.number == number,
        }
    }

    fn is_system(&self) -> bool {
        self.guid
            .and_then(|guid| word(&guid, 0))
            .is_some_and(|start| SYSTEM_ICONS.contains(&start))
    }

    fn shown(&self) -> Option<TrayIcon> {
        if self.hidden || self.is_system() {
            return None;
        }
        Some(TrayIcon {
            id: self.id,
            tip: self.tip.clone(),
            image: self.image.clone()?,
        })
    }
}

/// What became of a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    /// Whether the app is told that it worked.
    pub accepted: bool,
    /// Whether what the UI shows changed.
    pub changed: bool,
}

/// The icons in the tray, in the order they came.
#[derive(Debug, Default)]
pub struct TrayIcons {
    entries: Vec<Entry>,
}

impl TrayIcons {
    /// Takes in `message`. `image` is the picture of the icon it sets, as
    /// a `data:` URL. `known` says that Windows' own taskbar took the
    /// message, so a change to an icon that was never seen being added is
    /// a change to a real icon.
    pub fn apply(&mut self, message: &TrayMessage, image: Option<String>, known: bool) -> Outcome {
        let found = self
            .entries
            .iter()
            .position(|entry| entry.is(message.window, message.number, message.guid));
        let index = match (message.action, found) {
            (TrayAction::Delete, Some(index)) => {
                let entry = self.entries.remove(index);
                return Outcome {
                    accepted: true,
                    changed: entry.shown().is_some(),
                };
            }
            (TrayAction::SetFocus, Some(_)) => {
                return Outcome {
                    accepted: true,
                    changed: false,
                };
            }
            (TrayAction::SetVersion(version), Some(index)) => {
                self.entries[index].version = version;
                return Outcome {
                    accepted: true,
                    changed: false,
                };
            }
            (TrayAction::Add | TrayAction::Modify, Some(index)) => index,
            (TrayAction::Add, None) => self.push(message),
            (TrayAction::Modify, None) if known => self.push(message),
            (_, None) => {
                return Outcome {
                    accepted: false,
                    changed: false,
                };
            }
        };

        let entry = &mut self.entries[index];
        let before = found.and_then(|_| entry.shown());
        if message.window != 0 {
            // An icon with an id of its own can move to another window.
            entry.window = message.window;
            entry.number = message.number;
        }
        if let Some(callback) = message.callback {
            entry.callback = callback;
        }
        if message.icon.is_some() {
            entry.image = image;
        }
        if let Some(tip) = &message.tip {
            entry.tip.clone_from(tip);
        }
        if let Some(hidden) = message.hidden {
            entry.hidden = hidden;
        }
        Outcome {
            accepted: true,
            changed: entry.shown() != before,
        }
    }

    fn push(&mut self, message: &TrayMessage) -> usize {
        // A delayed click from a previous host must never address a new icon.
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        self.entries.push(Entry {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            window: message.window,
            number: message.number,
            guid: message.guid,
            callback: 0,
            version: 0,
            tip: String::new(),
            image: None,
            hidden: false,
        });
        self.entries.len() - 1
    }

    /// Drops the icons of windows that are gone, as when an app crashed.
    /// Returns whether what the UI shows changed.
    pub fn prune(&mut self, exists: impl Fn(u32) -> bool) -> bool {
        let mut changed = false;
        self.entries.retain(|entry| {
            let keep = exists(entry.window);
            changed |= !keep && entry.shown().is_some();
            keep
        });
        changed
    }

    /// The icons to show.
    #[must_use]
    pub fn shown(&self) -> Vec<TrayIcon> {
        self.entries.iter().filter_map(Entry::shown).collect()
    }

    /// The icon a place query is about.
    #[must_use]
    pub fn find(&self, query: &PlaceQuery) -> Option<u64> {
        self.entries
            .iter()
            .find(|entry| entry.is(query.window, query.number, query.guid))
            .map(|entry| entry.id)
    }

    /// What to tell the app about a click on icon `id` at `x` and `y`, in
    /// physical pixels. `None` if the icon is gone or does not listen.
    #[must_use]
    pub fn click(&self, id: u64, click: TrayClick, x: i32, y: i32) -> Option<ClickMessages> {
        let entry = self.entries.iter().find(|entry| entry.id == id)?;
        if entry.callback == 0 {
            return None;
        }
        let modern = entry.version >= 3;
        let mut events = vec![WM_MOUSEMOVE];
        match click {
            TrayClick::Left => {
                events.extend([WM_LBUTTONDOWN, WM_LBUTTONUP]);
                if modern {
                    events.push(NIN_SELECT);
                }
            }
            TrayClick::Double => events.extend([WM_LBUTTONDBLCLK, WM_LBUTTONUP]),
            TrayClick::Right => {
                events.extend([WM_RBUTTONDOWN, WM_RBUTTONUP]);
                if modern {
                    events.push(WM_CONTEXTMENU);
                }
            }
            TrayClick::Middle => events.extend([WM_MBUTTONDOWN, WM_MBUTTONUP]),
        }
        let params = events
            .into_iter()
            .map(|event| {
                if entry.version >= 4 {
                    (pack(x, y), event | (entry.number & 0xFFFF) << 16)
                } else {
                    (entry.number, event)
                }
            })
            .collect();
        Some(ClickMessages {
            window: entry.window,
            message: entry.callback,
            params,
        })
    }
}

/// A point as Windows packs one into a message parameter: two 16-bit
/// halves, x in the lower one.
#[must_use]
pub fn pack(x: i32, y: i32) -> u32 {
    (x.cast_unsigned() & 0xFFFF) | (y.cast_unsigned() & 0xFFFF) << 16
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A message as `Shell_NotifyIcon` sends it.
    fn raw(action: u32, window: u32, number: u32, flags: u32) -> Vec<u8> {
        let mut data = vec![0; HEADER + 956];
        put(&mut data, 0, SIGNATURE);
        put(&mut data, 4, action);
        put(&mut data, HEADER, 956);
        put(&mut data, HEADER + 4, window);
        put(&mut data, HEADER + 8, number);
        put(&mut data, HEADER + 12, flags);
        data
    }

    fn put(data: &mut [u8], at: usize, value: u32) {
        data[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn add(window: u32, number: u32) -> TrayMessage {
        let mut data = raw(0, window, number, NIF_MESSAGE | NIF_ICON | NIF_TIP);
        put(&mut data, HEADER + 16, 0x8001);
        put(&mut data, HEADER + 20, 77);
        for (i, unit) in "Chat".encode_utf16().enumerate() {
            let at = HEADER + 24 + i * 2;
            data[at..at + 2].copy_from_slice(&unit.to_le_bytes());
        }
        TrayMessage::parse(&data).expect("message")
    }

    fn image() -> Option<String> {
        Some("data:image/png;base64,".to_owned())
    }

    #[test]
    fn reads_messages() {
        let message = add(9, 3);
        assert_eq!(message.action, TrayAction::Add);
        assert_eq!((message.window, message.number), (9, 3));
        assert_eq!(message.callback, Some(0x8001));
        assert_eq!(message.icon, Some(77));
        assert_eq!(message.tip.as_deref(), Some("Chat"));
        assert_eq!(message.hidden, None);

        let mut version = raw(4, 9, 3, 0);
        put(&mut version, HEADER + 800, 4);
        let version = TrayMessage::parse(&version).expect("message");
        assert_eq!(version.action, TrayAction::SetVersion(4));
    }

    #[test]
    fn refuses_anything_else() {
        assert_eq!(TrayMessage::parse(&[]), None);
        assert_eq!(TrayMessage::parse(&[0; 964]), None);
        assert_eq!(TrayMessage::parse(&raw(9, 1, 1, 0)), None);
        // Cut short in the middle.
        assert_eq!(TrayMessage::parse(&raw(0, 1, 1, 0)[..20]), None);
        assert_eq!(PlaceQuery::parse(&raw(0, 1, 1, 0)), None);
    }

    #[test]
    fn icons_come_change_and_go() {
        let mut icons = TrayIcons::default();
        assert!(icons.apply(&add(9, 3), image(), false).changed);
        // The same again changes nothing.
        assert!(!icons.apply(&add(9, 3), image(), false).changed);
        let shown = icons.shown();
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].tip, "Chat");

        let mut hide = raw(1, 9, 3, NIF_STATE);
        put(&mut hide, HEADER + 280, NIS_HIDDEN);
        put(&mut hide, HEADER + 284, NIS_HIDDEN);
        let hide = TrayMessage::parse(&hide).expect("message");
        assert!(icons.apply(&hide, None, false).changed);
        assert!(icons.shown().is_empty());

        let delete = TrayMessage::parse(&raw(2, 9, 3, 0)).expect("message");
        let gone = icons.apply(&delete, None, false);
        assert!(gone.accepted && !gone.changed);
        assert!(!icons.apply(&delete, None, false).accepted);
    }

    #[test]
    fn a_change_to_an_unknown_icon_counts_if_windows_knows_it() {
        let mut icons = TrayIcons::default();
        let mut message = add(9, 3);
        message.action = TrayAction::Modify;
        assert!(!icons.apply(&message, image(), false).accepted);
        assert!(icons.apply(&message, image(), true).changed);
        assert_eq!(icons.shown().len(), 1);
    }

    #[test]
    fn an_id_beats_the_window() {
        let mut icons = TrayIcons::default();
        let mut message = add(9, 3);
        message.guid = Some([5; 16]);
        icons.apply(&message, image(), false);
        message.window = 10;
        icons.apply(&message, image(), false);
        assert_eq!(icons.shown().len(), 1);
        assert_eq!(
            icons
                .click(icons.shown()[0].id, TrayClick::Left, 0, 0)
                .map(|c| c.window),
            Some(10)
        );
    }

    #[test]
    fn windows_own_icons_stay_out() {
        let mut icons = TrayIcons::default();
        let mut message = add(9, 3);
        let mut guid = [1; 16];
        guid[..4].copy_from_slice(&SYSTEM_ICONS[0].to_le_bytes());
        message.guid = Some(guid);
        let outcome = icons.apply(&message, image(), false);
        assert!(outcome.accepted && !outcome.changed);
        assert!(icons.shown().is_empty());
    }

    #[test]
    fn icons_of_gone_windows_are_dropped() {
        let mut icons = TrayIcons::default();
        icons.apply(&add(9, 3), image(), false);
        icons.apply(&add(10, 3), image(), false);
        assert!(!icons.prune(|_| true));
        assert!(icons.prune(|window| window == 10));
        assert_eq!(icons.shown().len(), 1);
    }

    #[test]
    fn a_restarted_host_rejects_clicks_from_the_previous_host() {
        let mut first = TrayIcons::default();
        first.apply(&add(9, 3), image(), false);
        let old = first.shown()[0].id;
        let mut next = TrayIcons::default();
        next.apply(&add(10, 3), image(), false);
        assert_eq!(next.click(old, TrayClick::Left, 0, 0), None);
    }

    #[test]
    fn clicks_follow_the_version() {
        let mut icons = TrayIcons::default();
        icons.apply(&add(9, 3), image(), false);
        let id = icons.shown()[0].id;
        let old = icons.click(id, TrayClick::Right, 100, 20).expect("click");
        assert_eq!((old.window, old.message), (9, 0x8001));
        assert_eq!(
            old.params,
            [(3, WM_MOUSEMOVE), (3, WM_RBUTTONDOWN), (3, WM_RBUTTONUP)]
        );

        let mut message = add(9, 3);
        message.action = TrayAction::SetVersion(4);
        icons.apply(&message, None, false);
        let new = icons.click(id, TrayClick::Left, -100, 20).expect("click");
        let at = pack(-100, 20);
        assert_eq!(new.params.last(), Some(&(at, NIN_SELECT | 3 << 16)));
        assert_eq!(at, 0x0014_FF9C);
        assert_eq!(icons.click(id + 1, TrayClick::Left, 0, 0), None);
    }

    #[test]
    fn finds_the_icon_a_place_is_asked_of() {
        let mut icons = TrayIcons::default();
        icons.apply(&add(9, 3), image(), false);
        let mut data = vec![0; 40];
        put(&mut data, 0, SIGNATURE);
        put(&mut data, 4, 2);
        put(&mut data, 16, 9);
        put(&mut data, 20, 3);
        let query = PlaceQuery::parse(&data).expect("query");
        assert!(query.far);
        assert_eq!(icons.find(&query), Some(icons.shown()[0].id));
    }
}
