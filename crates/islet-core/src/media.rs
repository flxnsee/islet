//! Now-playing media: what the island shows and which updates it needs.
//!
//! The Windows layer reads the system's current media session and hands a
//! [`MediaSession`] snapshot to [`MediaState::update`]. The state decides
//! whether the island should show it at all, and only reports a
//! [`MediaChange`] when something visible actually changed, so bursts of
//! identical system events never reach the UI.

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};

/// How far a reported position may differ from where the last one says
/// playback should be before it counts as a change, such as a seek. Apps
/// report the position on their own schedule, so small drift is ignored.
pub const TIMELINE_TOLERANCE_MS: u64 = 750;

/// Largest album art accepted, in bytes. Thumbnails are normally a few
/// dozen kilobytes; anything far bigger is not worth sending to the UI.
pub const MAX_ARTWORK_BYTES: usize = 2 * 1024 * 1024;

/// The shorter side of album art as the UI gets it, in pixels. The largest
/// place art is shown is 40 logical pixels, so this stays sharp up to a
/// display scale of 320%. Apps often hand over art of 1000 pixels or more,
/// which the UI would otherwise keep decoded at full size.
pub const ARTWORK_SIDE: u32 = 128;

/// The size to scale album art of `width` by `height` pixels down to, so
/// its shorter side is [`ARTWORK_SIDE`] and its shape is kept. `None` if
/// it is small enough already, or has no pixels.
///
/// The shorter side is what counts because the UI fills a square with the
/// art and crops the rest.
#[must_use]
pub fn scaled_artwork_size(width: u32, height: u32) -> Option<(u32, u32)> {
    let shorter = width.min(height);
    if shorter <= ARTWORK_SIDE {
        return None;
    }
    let scale = |side: u32| {
        let scaled = u64::from(side) * u64::from(ARTWORK_SIDE) / u64::from(shorter);
        // At most `side`, since `ARTWORK_SIDE < shorter`, so it fits a `u32`.
        u32::try_from(scaled).unwrap_or(side).max(1)
    };
    Some((scale(width), scale(height)))
}

/// Whether the media is playing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PlaybackStatus {
    Playing,
    Paused,
    /// Stopped, closed, or not started yet. The island hides the session.
    Stopped,
}

/// Which transport controls the media app currently allows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools)]
pub struct MediaControls {
    pub play: bool,
    pub pause: bool,
    pub next: bool,
    pub previous: bool,
    /// Whether the app lets others move playback within the track.
    pub seek: bool,
}

/// Text describing the current track. Empty strings mean unknown.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album: String,
}

/// Album art as an image file in memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artwork {
    mime: &'static str,
    bytes: Arc<[u8]>,
}

impl Artwork {
    /// Accepts `bytes` if they are a PNG, JPEG, GIF, BMP or WebP image of at
    /// most [`MAX_ARTWORK_BYTES`].
    ///
    /// The type is read from the file signature rather than trusted from
    /// the media app, so only real image data ever reaches the UI.
    #[must_use]
    pub fn from_bytes(bytes: Vec<u8>) -> Option<Self> {
        if bytes.len() > MAX_ARTWORK_BYTES {
            return None;
        }
        let mime = sniff_image(&bytes)?;
        Some(Self {
            mime,
            bytes: bytes.into(),
        })
    }

    /// The image's MIME type, such as `image/png`.
    #[must_use]
    pub fn mime(&self) -> &'static str {
        self.mime
    }

    /// The image as a `data:` URL the UI can use as an `<img>` source.
    #[must_use]
    pub fn data_url(&self) -> String {
        format!("data:{};base64,{}", self.mime, STANDARD.encode(&self.bytes))
    }
}

fn sniff_image(bytes: &[u8]) -> Option<&'static str> {
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
    match bytes {
        b if b.starts_with(PNG) => Some("image/png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("image/jpeg"),
        b if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") => Some("image/gif"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("image/webp"),
        // A BMP header alone is 14 bytes; shorter input is not an image.
        [b'B', b'M', rest @ ..] if rest.len() >= 12 => Some("image/bmp"),
        _ => None,
    }
}

/// Where playback is in the track, as the media app last reported it.
///
/// Apps report the position now and then, not continuously, so the UI
/// works out the current position from `position_ms` and the time since
/// `updated_at_ms` while playing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Timeline {
    /// Where playback was at `updated_at_ms`, in milliseconds from the start.
    pub position_ms: u64,
    /// How long the track is, in milliseconds.
    pub duration_ms: u64,
    /// When the app reported `position_ms`, in Unix milliseconds.
    pub updated_at_ms: i64,
    /// Playback speed in thousandths, so 1.5x is 1500.
    pub rate_milli: u32,
}

impl Timeline {
    /// Where playback is at `now_ms` (Unix milliseconds): moving on from
    /// the reported position while `playing`, and never past the end.
    #[must_use]
    pub fn position_at(&self, now_ms: i64, playing: bool) -> u64 {
        let elapsed = if playing {
            u64::try_from(now_ms.saturating_sub(self.updated_at_ms)).unwrap_or(0)
        } else {
            0
        };
        self.position_ms
            .saturating_add(elapsed.saturating_mul(u64::from(self.rate_milli)) / 1000)
            .min(self.duration_ms)
    }

    /// Whether `self` only repeats what `earlier` already says: the same
    /// track length and, at the time `self` was reported, a position within
    /// [`TIMELINE_TOLERANCE_MS`] of where `earlier` puts playback.
    #[must_use]
    pub fn agrees_with(&self, earlier: &Self, playing: bool) -> bool {
        self.rate_milli == earlier.rate_milli
            && self.duration_ms == earlier.duration_ms
            && self
                .position_ms
                .abs_diff(earlier.position_at(self.updated_at_ms, playing))
                <= TIMELINE_TOLERANCE_MS
    }
}

/// A snapshot of the system's current media session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaSession {
    pub track: Track,
    pub status: PlaybackStatus,
    pub controls: MediaControls,
    pub artwork: Option<Artwork>,
    /// Where playback is, or `None` if the app does not say.
    pub timeline: Option<Timeline>,
}

impl MediaSession {
    /// Whether the island should show this session: it has a title and is
    /// playing or paused.
    #[must_use]
    pub fn is_showable(&self) -> bool {
        self.status != PlaybackStatus::Stopped && !self.track.title.trim().is_empty()
    }
}

/// A transport command for the current media session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MediaCommand {
    Play,
    Pause,
    TogglePlayPause,
    Next,
    Previous,
    /// Moves playback to `position_ms` into the track.
    #[serde(rename_all = "camelCase")]
    Seek {
        position_ms: u64,
    },
}

/// What changed since the last reported state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaChange {
    /// The session to show, or `None` to hide the media activity.
    pub session: Option<MediaSession>,
    /// Whether the artwork differs from the last report. The UI keeps the
    /// previous image otherwise, so the image is only sent when needed.
    pub artwork_changed: bool,
}

/// The media session the island currently shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MediaState {
    current: Option<MediaSession>,
}

impl MediaState {
    /// The session currently shown, if any.
    #[must_use]
    pub fn current(&self) -> Option<&MediaSession> {
        self.current.as_ref()
    }

    /// Records the latest snapshot and returns what changed, or `None` if
    /// the island would look the same as before.
    ///
    /// Sessions that should not be shown (see [`MediaSession::is_showable`])
    /// count as no session. A timeline that only confirms the one already
    /// shown (see [`Timeline::agrees_with`]) is not a change, so apps that
    /// report the position every second do not wake the UI every second.
    pub fn update(&mut self, snapshot: Option<MediaSession>) -> Option<MediaChange> {
        let mut next = snapshot.filter(MediaSession::is_showable);
        if let (Some(next), Some(current)) = (next.as_mut(), self.current.as_ref()) {
            let playing = current.status == PlaybackStatus::Playing;
            if next.status == current.status
                && next.track == current.track
                && let (Some(new), Some(old)) = (next.timeline, current.timeline)
                && new.agrees_with(&old, playing)
            {
                next.timeline = Some(old);
            }
        }
        if next == self.current {
            return None;
        }
        let artwork_changed = artwork(next.as_ref()) != artwork(self.current.as_ref());
        self.current.clone_from(&next);
        Some(MediaChange {
            session: next,
            artwork_changed,
        })
    }
}

fn artwork(session: Option<&MediaSession>) -> Option<&Artwork> {
    session.and_then(|s| s.artwork.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG_1X1: &[u8] = &[
        0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n', 0, 0, 0, 13, b'I', b'H', b'D', b'R',
    ];

    fn session(title: &str, status: PlaybackStatus) -> MediaSession {
        MediaSession {
            track: Track {
                title: title.to_owned(),
                artist: "Artist".to_owned(),
                album: "Album".to_owned(),
            },
            status,
            controls: MediaControls {
                play: false,
                pause: true,
                next: true,
                previous: true,
                seek: true,
            },
            artwork: None,
            timeline: None,
        }
    }

    fn at(mut session: MediaSession, position_ms: u64, updated_at_ms: i64) -> MediaSession {
        session.timeline = Some(Timeline {
            position_ms,
            duration_ms: 200_000,
            updated_at_ms,
            rate_milli: 1000,
        });
        session
    }

    fn with_art(mut session: MediaSession, bytes: &[u8]) -> MediaSession {
        session.artwork = Artwork::from_bytes(bytes.to_vec());
        session
    }

    #[test]
    fn sniffs_supported_images() {
        let mime = |bytes: &[u8]| Artwork::from_bytes(bytes.to_vec()).map(|a| a.mime());
        assert_eq!(mime(PNG_1X1), Some("image/png"));
        assert_eq!(mime(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0x10]), Some("image/jpeg"));
        assert_eq!(mime(b"GIF89a\x01\x00"), Some("image/gif"));
        assert_eq!(mime(b"RIFF\x24\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(mime(b"BM\x3a\0\0\0\0\0\0\0\x36\0\0\0"), Some("image/bmp"));
    }

    #[test]
    fn rejects_non_images() {
        assert_eq!(Artwork::from_bytes(Vec::new()), None);
        assert_eq!(Artwork::from_bytes(b"<svg></svg>".to_vec()), None);
        assert_eq!(Artwork::from_bytes(b"BM".to_vec()), None);
        assert_eq!(Artwork::from_bytes(b"RIFF\0\0\0\0WAVE".to_vec()), None);
    }

    #[test]
    fn keeps_small_artwork_as_it_is() {
        assert_eq!(scaled_artwork_size(0, 0), None);
        assert_eq!(scaled_artwork_size(64, 64), None);
        assert_eq!(scaled_artwork_size(ARTWORK_SIDE, ARTWORK_SIDE), None);
        // The shorter side is small enough, however long the other is.
        assert_eq!(scaled_artwork_size(1000, ARTWORK_SIDE), None);
    }

    #[test]
    fn scales_large_artwork_down_to_its_shorter_side() {
        assert_eq!(scaled_artwork_size(1200, 1200), Some((128, 128)));
        assert_eq!(scaled_artwork_size(129, 129), Some((128, 128)));
        // A wide 16:9 cover keeps its shape.
        assert_eq!(scaled_artwork_size(1920, 1080), Some((227, 128)));
        assert_eq!(scaled_artwork_size(300, 600), Some((128, 256)));
        assert_eq!(
            scaled_artwork_size(u32::MAX, 200),
            Some((2_748_779_068, 128))
        );
    }

    #[test]
    fn rejects_oversized_artwork() {
        let mut bytes = vec![0; MAX_ARTWORK_BYTES + 1];
        bytes[..3].copy_from_slice(&[0xFF, 0xD8, 0xFF]);
        assert_eq!(Artwork::from_bytes(bytes), None);
    }

    #[test]
    fn encodes_data_url() {
        let art = Artwork::from_bytes(vec![0xFF, 0xD8, 0xFF]).expect("jpeg");
        assert_eq!(art.data_url(), "data:image/jpeg;base64,/9j/");
    }

    #[test]
    fn hides_stopped_or_untitled_sessions() {
        assert!(session("Song", PlaybackStatus::Playing).is_showable());
        assert!(session("Song", PlaybackStatus::Paused).is_showable());
        assert!(!session("Song", PlaybackStatus::Stopped).is_showable());
        assert!(!session("  ", PlaybackStatus::Playing).is_showable());
    }

    #[test]
    fn reports_first_session_with_artwork() {
        let mut state = MediaState::default();
        let playing = with_art(session("Song", PlaybackStatus::Playing), PNG_1X1);
        let change = state.update(Some(playing.clone()));
        assert_eq!(
            change,
            Some(MediaChange {
                session: Some(playing.clone()),
                artwork_changed: true,
            })
        );
        assert_eq!(state.current(), Some(&playing));
    }

    #[test]
    fn ignores_identical_snapshots() {
        let mut state = MediaState::default();
        let playing = session("Song", PlaybackStatus::Playing);
        assert!(state.update(Some(playing.clone())).is_some());
        assert_eq!(state.update(Some(playing)), None);
        let hidden = state.update(None).expect("session ended");
        assert_eq!(hidden.session, None);
        assert_eq!(state.update(None), None);
    }

    #[test]
    fn pausing_keeps_artwork() {
        let mut state = MediaState::default();
        let playing = with_art(session("Song", PlaybackStatus::Playing), PNG_1X1);
        let paused = with_art(session("Song", PlaybackStatus::Paused), PNG_1X1);
        state.update(Some(playing));
        let change = state.update(Some(paused)).expect("status changed");
        assert!(!change.artwork_changed);
        assert_eq!(
            change.session.map(|s| s.status),
            Some(PlaybackStatus::Paused)
        );
    }

    #[test]
    fn new_track_without_art_clears_artwork() {
        let mut state = MediaState::default();
        state.update(Some(with_art(
            session("One", PlaybackStatus::Playing),
            PNG_1X1,
        )));
        let change = state
            .update(Some(session("Two", PlaybackStatus::Playing)))
            .expect("track changed");
        assert!(change.artwork_changed);
    }

    #[test]
    fn stopping_hides_and_clears_artwork() {
        let mut state = MediaState::default();
        state.update(Some(with_art(
            session("Song", PlaybackStatus::Playing),
            PNG_1X1,
        )));
        let change = state.update(Some(with_art(
            session("Song", PlaybackStatus::Stopped),
            PNG_1X1,
        )));
        assert_eq!(
            change,
            Some(MediaChange {
                session: None,
                artwork_changed: true,
            })
        );
        assert_eq!(state.current(), None);
    }

    #[test]
    fn works_out_the_position() {
        let timeline = Timeline {
            position_ms: 10_000,
            duration_ms: 200_000,
            updated_at_ms: 1_000_000,
            rate_milli: 1000,
        };
        assert_eq!(timeline.position_at(1_002_500, true), 12_500);
        assert_eq!(timeline.position_at(1_002_500, false), 10_000);
        // A clock behind the report never moves playback back.
        assert_eq!(timeline.position_at(999_000, true), 10_000);
        assert_eq!(timeline.position_at(2_000_000, true), 200_000);
    }

    #[test]
    fn playback_rate_changes_the_prediction_and_is_never_coalesced() {
        let fast = Timeline {
            position_ms: 1000,
            duration_ms: 60000,
            updated_at_ms: 0,
            rate_milli: 1500,
        };
        assert_eq!(fast.position_at(10000, true), 16000);
        assert_eq!(fast.position_at(10000, false), 1000);
        let later = Timeline {
            position_ms: 16000,
            updated_at_ms: 10000,
            ..fast
        };
        assert!(later.agrees_with(&fast, true));
        assert!(
            !Timeline {
                rate_milli: 500,
                ..later
            }
            .agrees_with(&fast, true)
        );
    }

    #[test]
    fn ignores_a_timeline_that_matches_playback() {
        let mut state = MediaState::default();
        state.update(Some(at(
            session("Song", PlaybackStatus::Playing),
            10_000,
            0,
        )));
        // Reported a second later, a second further on, give or take.
        let again = at(session("Song", PlaybackStatus::Playing), 11_300, 1_000);
        assert_eq!(state.update(Some(again)), None);
        assert_eq!(
            state
                .current()
                .and_then(|s| s.timeline)
                .map(|t| t.position_ms),
            Some(10_000)
        );
    }

    #[test]
    fn reports_a_seek() {
        let mut state = MediaState::default();
        state.update(Some(at(
            session("Song", PlaybackStatus::Playing),
            10_000,
            0,
        )));
        let seek = at(session("Song", PlaybackStatus::Playing), 90_000, 1_000);
        let change = state.update(Some(seek)).expect("seeked");
        assert_eq!(
            change
                .session
                .and_then(|s| s.timeline)
                .map(|t| t.position_ms),
            Some(90_000)
        );
    }

    #[test]
    fn paused_playback_does_not_move_on() {
        let mut state = MediaState::default();
        state.update(Some(at(session("Song", PlaybackStatus::Paused), 10_000, 0)));
        let same = at(session("Song", PlaybackStatus::Paused), 10_000, 60_000);
        assert_eq!(state.update(Some(same)), None);
        let moved = at(session("Song", PlaybackStatus::Paused), 70_000, 60_000);
        assert!(state.update(Some(moved)).is_some());
    }

    #[test]
    fn pausing_reports_the_timeline() {
        let mut state = MediaState::default();
        state.update(Some(at(
            session("Song", PlaybackStatus::Playing),
            10_000,
            0,
        )));
        let paused = at(session("Song", PlaybackStatus::Paused), 15_000, 5_000);
        let change = state.update(Some(paused)).expect("paused");
        assert_eq!(
            change
                .session
                .and_then(|s| s.timeline)
                .map(|t| t.position_ms),
            Some(15_000)
        );
    }

    #[test]
    fn serializes_the_timeline() {
        let timeline = Timeline {
            position_ms: 1,
            duration_ms: 2,
            updated_at_ms: 3,
            rate_milli: 1000,
        };
        assert_eq!(
            serde_json::to_value(timeline).expect("serialize"),
            serde_json::json!({"positionMs": 1, "durationMs": 2, "updatedAtMs": 3, "rateMilli":1000})
        );
    }

    #[test]
    fn parses_commands_from_the_ui() {
        let parse = |s: &str| serde_json::from_str::<MediaCommand>(s).ok();
        assert_eq!(
            parse("\"togglePlayPause\""),
            Some(MediaCommand::TogglePlayPause)
        );
        assert_eq!(parse("\"next\""), Some(MediaCommand::Next));
        assert_eq!(parse("\"previous\""), Some(MediaCommand::Previous));
        assert_eq!(
            parse(r#"{"seek":{"positionMs":61500}}"#),
            Some(MediaCommand::Seek {
                position_ms: 61_500
            })
        );
        assert_eq!(parse("\"eject\""), None);
        assert_eq!(parse(r#"{"seek":{"positionMs":-1}}"#), None);
    }

    #[test]
    fn serializes_for_the_ui() {
        let json = serde_json::to_value(PlaybackStatus::Paused).expect("serialize");
        assert_eq!(json, "paused");
        let json = serde_json::to_value(MediaControls::default()).expect("serialize");
        assert_eq!(
            json,
            serde_json::json!({
                "play": false,
                "pause": false,
                "next": false,
                "previous": false,
                "seek": false
            })
        );
    }
}
