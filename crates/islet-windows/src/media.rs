//! Now-playing media through the system media transport controls.
//!
//! Windows keeps a list of media sessions (music players, browsers, video
//! apps) and picks a current one, the same one its own media flyout shows.
//! `GlobalSystemMediaTransportControlsSessionManager` exposes it as a
//! documented WinRT API, so this reads metadata and sends play, pause and
//! skip commands without touching the media app's process.
//!
//! All WinRT calls run on one worker thread. System events only post a
//! message to it, so nothing is polled and the thread sleeps while nothing
//! changes. Bursts of events, which apps send while a new track loads, are
//! merged into one refresh.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use islet_core::media::{
    Artwork, MAX_ARTWORK_BYTES, MediaChange, MediaCommand, MediaControls, MediaSession, MediaState,
    PlaybackStatus, Timeline, Track, scaled_artwork_size,
};
use windows::Foundation::{IAsyncOperation, TypedEventHandler};
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapDecoder, BitmapEncoder, BitmapInterpolationMode, BitmapPixelFormat,
    BitmapTransform, ColorManagementMode, ExifOrientationMode,
};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as SessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as SystemStatus,
};
use windows::Storage::Streams::{
    Buffer, DataReader, IRandomAccessStream, IRandomAccessStreamReference,
    InMemoryRandomAccessStream, InputStreamOptions,
};
use windows::core::{HSTRING, Interface as _};

/// How long to wait for more events after the first one before refreshing.
const SETTLE: Duration = Duration::from_millis(60);

/// WinRT times count 100 ns ticks; a millisecond is this many.
const TICKS_PER_MS: i64 = 10_000;
/// The Unix epoch in WinRT `DateTime` ticks, which count from 1601.
const UNIX_EPOCH_TICKS: i64 = 116_444_736_000_000_000;
/// A reported update time this far ahead of the clock is not believed.
const FUTURE_SLACK_MS: i64 = 5_000;

/// Errors from starting the media watcher.
#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    #[error("the system media session manager is unavailable")]
    Unavailable(#[source] windows::core::Error),
    #[error("failed to subscribe to media session changes")]
    Subscribe(#[source] windows::core::Error),
    #[error("failed to start the media thread")]
    Thread(#[source] std::io::Error),
    #[error("the media thread stopped")]
    Stopped,
}

enum Message {
    SessionChanged,
    PropertiesChanged,
    PlaybackChanged,
    TimelineChanged,
    Command(MediaCommand),
    Shutdown,
}

/// Watches the system's current media session and controls it.
///
/// Dropping the watcher stops the worker thread and unsubscribes from all
/// system events.
#[derive(Debug)]
pub struct MediaWatcher {
    tx: Sender<Message>,
}

impl MediaWatcher {
    /// Starts watching. `on_change` runs on the worker thread with the
    /// current state right away, then whenever what the island shows
    /// changes.
    ///
    /// # Errors
    ///
    /// Returns an error if the system media API is unavailable or its
    /// events cannot be subscribed to.
    pub fn start(on_change: impl Fn(MediaChange) + Send + 'static) -> Result<Self, MediaError> {
        let (tx, rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let worker_tx = tx.clone();
        thread::Builder::new()
            .name("islet-media".to_owned())
            .spawn(move || match Worker::new(worker_tx, on_change) {
                Ok(worker) => {
                    let _ = ready_tx.send(Ok(()));
                    worker.run(&rx);
                }
                Err(err) => {
                    let _ = ready_tx.send(Err(err));
                }
            })
            .map_err(MediaError::Thread)?;
        ready_rx.recv().map_err(|_| MediaError::Stopped)??;
        Ok(Self { tx })
    }

    /// Sends `command` to the current media session. It runs on the worker
    /// thread; failures are logged, since media apps may refuse commands.
    ///
    /// # Errors
    ///
    /// Returns an error if the worker thread has stopped.
    pub fn send(&self, command: MediaCommand) -> Result<(), MediaError> {
        self.tx
            .send(Message::Command(command))
            .map_err(|_| MediaError::Stopped)
    }
}

impl Drop for MediaWatcher {
    fn drop(&mut self) {
        let _ = self.tx.send(Message::Shutdown);
    }
}

/// Event subscriptions on one session, removed when dropped.
struct SessionHooks {
    session: Session,
    properties: i64,
    playback: i64,
    timeline: Option<i64>,
}

impl SessionHooks {
    fn attach(session: Session, tx: &Sender<Message>) -> windows::core::Result<Self> {
        let properties =
            session.MediaPropertiesChanged(&notify(tx, || Message::PropertiesChanged))?;
        let playback = match session.PlaybackInfoChanged(&notify(tx, || Message::PlaybackChanged)) {
            Ok(token) => token,
            Err(err) => {
                let _ = session.RemoveMediaPropertiesChanged(properties);
                return Err(err);
            }
        };
        // Without position events the island still works; only lyrics
        // would fall out of step until the next track or pause.
        let timeline = session
            .TimelinePropertiesChanged(&notify(tx, || Message::TimelineChanged))
            .inspect_err(|err| tracing::debug!(error = %err, "no media timeline events"))
            .ok();
        Ok(Self {
            session,
            properties,
            playback,
            timeline,
        })
    }
}

impl Drop for SessionHooks {
    fn drop(&mut self) {
        let _ = self.session.RemoveMediaPropertiesChanged(self.properties);
        let _ = self.session.RemovePlaybackInfoChanged(self.playback);
        if let Some(token) = self.timeline {
            let _ = self.session.RemoveTimelinePropertiesChanged(token);
        }
    }
}

/// An event handler that only posts `message()` to the worker.
fn notify<S, A>(
    tx: &Sender<Message>,
    message: impl Fn() -> Message + Send + Sync + 'static,
) -> TypedEventHandler<S, A>
where
    S: windows::core::RuntimeType + 'static,
    A: windows::core::RuntimeType + 'static,
{
    let tx = tx.clone();
    TypedEventHandler::new(move |_, _| {
        // The worker is gone only while shutting down; nothing to do then.
        let _ = tx.send(message());
        Ok(())
    })
}

/// Which parts of the session to read again.
#[derive(Debug, Default, Clone, Copy)]
struct Pending {
    session: bool,
    properties: bool,
    playback: bool,
}

impl Pending {
    fn any(self) -> bool {
        self.session || self.properties || self.playback
    }
}

struct Worker<F> {
    tx: Sender<Message>,
    manager: SessionManager,
    manager_token: i64,
    hooks: Option<SessionHooks>,
    state: MediaState,
    track: Option<(Track, Option<Artwork>)>,
    on_change: F,
}

impl<F: Fn(MediaChange)> Worker<F> {
    fn new(tx: Sender<Message>, on_change: F) -> Result<Self, MediaError> {
        let manager = SessionManager::RequestAsync()
            .and_then(|op| op.join())
            .map_err(MediaError::Unavailable)?;
        let manager_token = manager
            .CurrentSessionChanged(&notify(&tx, || Message::SessionChanged))
            .map_err(MediaError::Subscribe)?;
        Ok(Self {
            tx,
            manager,
            manager_token,
            hooks: None,
            state: MediaState::default(),
            track: None,
            on_change,
        })
    }

    fn run(mut self, rx: &Receiver<Message>) {
        self.refresh(Pending {
            session: true,
            properties: true,
            playback: true,
        });

        while let Ok(message) = rx.recv() {
            let mut pending = Pending::default();
            if !self.handle(message, &mut pending) {
                return;
            }
            if !pending.any() {
                continue;
            }
            // Wait briefly for the rest of a burst, still running commands
            // right away so buttons feel instant.
            let deadline = Instant::now() + SETTLE;
            loop {
                let left = deadline.saturating_duration_since(Instant::now());
                match rx.recv_timeout(left) {
                    Ok(message) => {
                        if !self.handle(message, &mut pending) {
                            return;
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            self.refresh(pending);
        }
    }

    /// Records or runs one message. Returns `false` on shutdown.
    fn handle(&self, message: Message, pending: &mut Pending) -> bool {
        match message {
            Message::SessionChanged => pending.session = true,
            Message::PropertiesChanged => pending.properties = true,
            // The timeline is read with the playback info, which is cheap.
            Message::PlaybackChanged | Message::TimelineChanged => pending.playback = true,
            Message::Command(command) => self.command(command),
            Message::Shutdown => return false,
        }
        true
    }

    fn command(&self, command: MediaCommand) {
        let Some(hooks) = &self.hooks else {
            tracing::debug!(?command, "no media session to control");
            return;
        };
        let session = &hooks.session;
        let request = match command {
            MediaCommand::Play => session.TryPlayAsync(),
            MediaCommand::Pause => session.TryPauseAsync(),
            MediaCommand::TogglePlayPause => session.TryTogglePlayPauseAsync(),
            MediaCommand::Next => session.TrySkipNextAsync(),
            MediaCommand::Previous => session.TrySkipPreviousAsync(),
            MediaCommand::Seek { position_ms } => seek(session, position_ms),
        };
        match request.and_then(|op| op.join()) {
            Ok(true) => tracing::debug!(?command, "media command sent"),
            Ok(false) => tracing::debug!(?command, "media app declined the command"),
            Err(err) => tracing::warn!(?command, error = %err, "media command failed"),
        }
    }

    fn refresh(&mut self, pending: Pending) {
        let mut pending = pending;
        if pending.session {
            self.rehook();
            pending.properties = true;
        }

        let session = self.hooks.as_ref().map(|hooks| hooks.session.clone());
        let snapshot = match session {
            None => {
                self.track = None;
                None
            }
            Some(session) => match self.read(&session, pending.properties) {
                Ok(snapshot) => Some(snapshot),
                Err(err) => {
                    // Apps briefly fail these calls while switching tracks.
                    // The event that follows will refresh again.
                    tracing::debug!(error = %err, "failed to read the media session");
                    return;
                }
            },
        };

        if let Some(change) = self.state.update(snapshot) {
            tracing::debug!(
                title = change.session.as_ref().map(|s| s.track.title.as_str()),
                status = ?change.session.as_ref().map(|s| s.status),
                timeline = ?change.session.as_ref().and_then(|s| s.timeline),
                artwork_changed = change.artwork_changed,
                "media changed"
            );
            (self.on_change)(change);
        }
    }

    /// Moves the event subscriptions to the system's current session.
    fn rehook(&mut self) {
        self.hooks = None;
        let session = match self.manager.GetCurrentSession() {
            Ok(session) => session,
            // A null session (no media app) comes back as an empty error.
            Err(err) if err.code().is_ok() => return,
            Err(err) => {
                tracing::warn!(error = %err, "failed to get the current media session");
                return;
            }
        };
        if let Ok(app) = session.SourceAppUserModelId() {
            tracing::debug!(app = %app.display(), "media session changed");
        }
        match SessionHooks::attach(session, &self.tx) {
            Ok(hooks) => self.hooks = Some(hooks),
            Err(err) => tracing::warn!(error = %err, "failed to watch the media session"),
        }
    }

    /// Reads a snapshot of `session`. Track text and artwork are only read
    /// again when `properties` changed, since that is the expensive part.
    fn read(&mut self, session: &Session, properties: bool) -> windows::core::Result<MediaSession> {
        if properties {
            // If reading it fails, the old track must not stand in for the
            // new one: it may even be from another app.
            self.track = None;
        }
        if self.track.is_none() {
            let props = session.TryGetMediaPropertiesAsync()?.join()?;
            let track = Track {
                title: text(props.Title()),
                artist: text(props.Artist()),
                album: text(props.AlbumTitle()),
            };
            let artwork = match props.Thumbnail() {
                Ok(thumbnail) => read_artwork(&thumbnail).unwrap_or_else(|err| {
                    tracing::debug!(error = %err, "failed to read album art");
                    None
                }),
                Err(_) => None,
            };
            self.track = Some((track, artwork));
        }

        let info = session.GetPlaybackInfo()?;
        let status = match info.PlaybackStatus()? {
            SystemStatus::Playing => PlaybackStatus::Playing,
            SystemStatus::Paused => PlaybackStatus::Paused,
            _ => PlaybackStatus::Stopped,
        };
        let controls = info
            .Controls()
            .map(|c| MediaControls {
                play: c.IsPlayEnabled().unwrap_or(false),
                pause: c.IsPauseEnabled().unwrap_or(false),
                next: c.IsNextEnabled().unwrap_or(false),
                previous: c.IsPreviousEnabled().unwrap_or(false),
                seek: c.IsPlaybackPositionEnabled().unwrap_or(false),
            })
            .unwrap_or_default();

        let mut timeline = read_timeline(session).unwrap_or_else(|err| {
            tracing::debug!(error = %err, "failed to read the media timeline");
            None
        });

        if let Some(timeline) = &mut timeline
            && let Ok(rate) = info.PlaybackRate().and_then(|value| value.Value())
        {
            timeline.rate_milli = rate_milli(rate);
        }
        let (track, artwork) = self.track.clone().unwrap_or_default();
        Ok(MediaSession {
            track,
            status,
            controls,
            artwork,
            timeline,
        })
    }
}

impl<F> Drop for Worker<F> {
    fn drop(&mut self) {
        self.hooks = None;
        let _ = self.manager.RemoveCurrentSessionChanged(self.manager_token);
    }
}

fn rate_milli(rate: f64) -> u32 {
    if !rate.is_finite() || rate <= 0.0 {
        return 1000;
    }
    // Positive finite player rates are rounded to the nearest thousandth.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let milli = (rate * 1000.0).round() as u32;
    milli.max(1)
}

/// Reads where playback is. `Ok(None)` if the app gives no track length,
/// as live streams and some players do.
fn read_timeline(session: &Session) -> windows::core::Result<Option<Timeline>> {
    let props = session.GetTimelineProperties()?;
    let start = props.StartTime()?.duration;
    let end = props.EndTime()?.duration;
    let position = props.Position()?.duration;
    let updated = props.LastUpdatedTime()?.universal_time;
    tracing::trace!(start, end, position, updated, "media timeline");
    Ok(timeline_from_ticks(start, end, position, updated, now_ms()))
}

/// The timeline from the raw WinRT values: `start`, `end` and `position`
/// as `TimeSpan` ticks, `updated` as `DateTime` ticks, and the clock now in
/// Unix milliseconds.
///
/// Some apps leave the update time empty or set it oddly; then the
/// position is taken as of now, which is when it was read.
fn timeline_from_ticks(
    start: i64,
    end: i64,
    position: i64,
    updated: i64,
    now_ms: i64,
) -> Option<Timeline> {
    let length = end.checked_sub(start).filter(|length| *length > 0)?;
    let into = position.saturating_sub(start).clamp(0, length);
    let updated_ms = updated
        .checked_sub(UNIX_EPOCH_TICKS)
        .filter(|ticks| *ticks > 0)
        .map(|ticks| ticks / TICKS_PER_MS)
        .filter(|ms| *ms <= now_ms.saturating_add(FUTURE_SLACK_MS))
        .unwrap_or(now_ms);
    Some(Timeline {
        position_ms: u64::try_from(into / TICKS_PER_MS).ok()?,
        duration_ms: u64::try_from(length / TICKS_PER_MS).ok()?,
        updated_at_ms: updated_ms,
        rate_milli: 1000,
    })
}

/// The clock in Unix milliseconds.
/// Asks the app to play from `position_ms` into the track. The player
/// counts from the track's start time, which is almost always zero.
fn seek(session: &Session, position_ms: u64) -> windows::core::Result<IAsyncOperation<bool>> {
    let start = session.GetTimelineProperties()?.StartTime()?.duration;
    let into = i64::try_from(position_ms)
        .unwrap_or(i64::MAX)
        .saturating_mul(TICKS_PER_MS);
    session.TryChangePlaybackPositionAsync(start.saturating_add(into))
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_millis()).ok())
        .unwrap_or(0)
}

fn text(value: windows::core::Result<HSTRING>) -> String {
    value.map(|s| s.to_string_lossy()).unwrap_or_default()
}

/// Reads the thumbnail into memory, scaled down to the size the UI shows
/// it at. Returns `Ok(None)` if it is too large or not a supported image.
fn read_artwork(
    thumbnail: &IRandomAccessStreamReference,
) -> windows::core::Result<Option<Artwork>> {
    let stream = open(thumbnail)?;
    let size = stream.Size()?;
    if size == 0 || size > MAX_ARTWORK_BYTES as u64 {
        return Ok(None);
    }
    match scale_down(&stream) {
        Ok(Some(small)) => return Ok(Artwork::from_bytes(small)),
        Ok(None) => {}
        // Not an image the system can decode: send it as it is, and let the
        // UI try.
        Err(err) => tracing::debug!(error = %err, "failed to scale album art down"),
    }
    // Decoding moved the stream along: read the file from a fresh one.
    Ok(Artwork::from_bytes(read_all(&open(thumbnail)?)?))
}

fn open(thumbnail: &IRandomAccessStreamReference) -> windows::core::Result<IRandomAccessStream> {
    thumbnail.OpenReadAsync()?.join()?.cast()
}

/// The image in `stream` as a PNG whose shorter side is
/// [`islet_core::media::ARTWORK_SIDE`], or `None` if it is that small
/// already.
fn scale_down(stream: &IRandomAccessStream) -> windows::core::Result<Option<Vec<u8>>> {
    let decoder = BitmapDecoder::CreateAsync(stream)?.join()?;
    let Some((width, height)) = scaled_artwork_size(decoder.PixelWidth()?, decoder.PixelHeight()?)
    else {
        return Ok(None);
    };
    let transform = BitmapTransform::new()?;
    transform.SetScaledWidth(width)?;
    transform.SetScaledHeight(height)?;
    transform.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    // The sizes above are before any EXIF rotation, so the pixels must be
    // too. Album art does not use it.
    let pixels = decoder
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Straight,
            &transform,
            ExifOrientationMode::IgnoreExifOrientation,
            ColorManagementMode::ColorManageToSRgb,
        )?
        .join()?
        .DetachPixelData()?;

    let output = InMemoryRandomAccessStream::new()?;
    let encoder = BitmapEncoder::CreateAsync(BitmapEncoder::PngEncoderId()?, &output)?.join()?;
    encoder.SetPixelData(
        BitmapPixelFormat::Bgra8,
        BitmapAlphaMode::Straight,
        width,
        height,
        96.0,
        96.0,
        &pixels,
    )?;
    encoder.FlushAsync()?.join()?;
    output.Seek(0)?;
    read_all(&output.cast()?).map(Some)
}

/// Reads the rest of `stream` into memory.
fn read_all(stream: &IRandomAccessStream) -> windows::core::Result<Vec<u8>> {
    let remaining = stream.Size()?.saturating_sub(stream.Position()?);
    // Larger than any art `read_artwork` accepts: read nothing, which no
    // image is.
    let size = u32::try_from(remaining).unwrap_or(0);
    let buffer = Buffer::Create(size)?;
    let filled = stream
        .ReadAsync(&buffer, size, InputStreamOptions::None)?
        .join()?;
    let reader = DataReader::FromBuffer(&filled)?;
    let mut bytes = vec![0; reader.UnconsumedBufferLength()? as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use islet_core::media::ARTWORK_SIDE;
    use windows::Storage::Streams::DataWriter;

    /// A 24-bit BMP of `width` by `height` pixels, all one colour.
    fn bmp(width: u32, height: u32) -> Vec<u8> {
        let row = (width * 3).next_multiple_of(4);
        let pixels = row * height;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"BM");
        bytes.extend_from_slice(&(54 + pixels).to_le_bytes());
        bytes.extend_from_slice(&[0; 4]);
        bytes.extend_from_slice(&54_u32.to_le_bytes());
        bytes.extend_from_slice(&40_u32.to_le_bytes());
        bytes.extend_from_slice(&width.to_le_bytes());
        bytes.extend_from_slice(&height.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&24_u16.to_le_bytes());
        bytes.extend_from_slice(&[0; 24]);
        for _ in 0..height {
            for _ in 0..width {
                bytes.extend_from_slice(&[0x40, 0x80, 0xC0]);
            }
            bytes.resize(bytes.len() + (row - width * 3) as usize, 0);
        }
        bytes
    }

    fn stream(bytes: &[u8]) -> IRandomAccessStream {
        let stream = InMemoryRandomAccessStream::new().unwrap();
        let writer = DataWriter::CreateDataWriter(&stream).unwrap();
        writer.WriteBytes(bytes).unwrap();
        writer.StoreAsync().unwrap().join().unwrap();
        writer.DetachStream().unwrap();
        stream.Seek(0).unwrap();
        stream.cast().unwrap()
    }

    #[test]
    fn scales_large_art_down_to_a_png() {
        let png = scale_down(&stream(&bmp(300, 200))).unwrap().unwrap();
        assert_eq!(
            Artwork::from_bytes(png.clone()).unwrap().mime(),
            "image/png"
        );
        let decoder = BitmapDecoder::CreateAsync(&stream(&png))
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(decoder.PixelWidth().unwrap(), 192);
        assert_eq!(decoder.PixelHeight().unwrap(), ARTWORK_SIDE);
    }

    #[test]
    fn leaves_small_art_alone() {
        assert_eq!(scale_down(&stream(&bmp(100, 100))).unwrap(), None);
    }

    #[test]
    fn reads_the_rest_of_a_stream() {
        let bytes = bmp(4, 4);
        let stream = stream(&bytes);
        assert_eq!(read_all(&stream).unwrap(), bytes);
        assert_eq!(read_all(&stream).unwrap(), Vec::<u8>::new());
    }

    const SECOND: i64 = 1_000 * TICKS_PER_MS;
    /// 2026-12-15 in Unix milliseconds.
    const NOW_MS: i64 = 1_797_300_000_000;
    const NOW_TICKS: i64 = UNIX_EPOCH_TICKS + NOW_MS * TICKS_PER_MS;

    #[test]
    fn uses_normal_speed_for_unusable_playback_rates() {
        for rate in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(rate_milli(rate), 1000);
        }
        assert_eq!(rate_milli(1.25), 1250);
    }

    #[test]
    fn reads_a_timeline() {
        let timeline =
            timeline_from_ticks(0, 200 * SECOND, 42 * SECOND, NOW_TICKS - SECOND, NOW_MS);
        assert_eq!(
            timeline,
            Some(Timeline {
                position_ms: 42_000,
                duration_ms: 200_000,
                updated_at_ms: NOW_MS - 1_000,
                rate_milli: 1000,
            })
        );
    }

    #[test]
    fn counts_from_the_start_time() {
        let timeline =
            timeline_from_ticks(10 * SECOND, 70 * SECOND, 25 * SECOND, NOW_TICKS, NOW_MS)
                .expect("timeline");
        assert_eq!(
            (timeline.position_ms, timeline.duration_ms),
            (15_000, 60_000)
        );
    }

    #[test]
    fn no_length_means_no_timeline() {
        assert_eq!(timeline_from_ticks(0, 0, 0, NOW_TICKS, NOW_MS), None);
        assert_eq!(
            timeline_from_ticks(5 * SECOND, SECOND, 0, NOW_TICKS, NOW_MS),
            None
        );
    }

    #[test]
    fn keeps_the_position_within_the_track() {
        let past_end = timeline_from_ticks(0, 60 * SECOND, 90 * SECOND, NOW_TICKS, NOW_MS);
        assert_eq!(past_end.map(|t| t.position_ms), Some(60_000));
        let before = timeline_from_ticks(0, 60 * SECOND, -SECOND, NOW_TICKS, NOW_MS);
        assert_eq!(before.map(|t| t.position_ms), Some(0));
    }

    #[test]
    fn an_empty_or_future_update_time_means_now() {
        let empty = timeline_from_ticks(0, 60 * SECOND, 0, 0, NOW_MS);
        assert_eq!(empty.map(|t| t.updated_at_ms), Some(NOW_MS));
        let future = timeline_from_ticks(0, 60 * SECOND, 0, NOW_TICKS + 60 * SECOND, NOW_MS);
        assert_eq!(future.map(|t| t.updated_at_ms), Some(NOW_MS));
    }
}
