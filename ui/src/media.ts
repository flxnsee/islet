import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type PlaybackStatus = "playing" | "paused" | "stopped";

export type MediaCommand =
  | "play"
  | "pause"
  | "togglePlayPause"
  | "next"
  | "previous"
  /** Plays from `positionMs` into the track. */
  | { seek: { positionMs: number } };

export interface MediaControls {
  play: boolean;
  pause: boolean;
  next: boolean;
  previous: boolean;
  /** Whether the app lets Islet move playback within the track. */
  seek: boolean;
}

/**
 * Where playback is, as the media app last reported it. Apps report now
 * and then, so the current position is worked out with {@link positionAt}.
 */
export interface MediaTimeline {
  /** Where playback was at `updatedAtMs`, in milliseconds from the start. */
  positionMs: number;
  durationMs: number;
  /** When the app reported `positionMs`, in Unix milliseconds. */
  updatedAtMs: number;
  /** Playback speed in thousandths. */
  rateMilli: number;
}

export interface MediaSession {
  title: string;
  artist: string;
  album: string;
  status: PlaybackStatus;
  controls: MediaControls;
  /** `null` if the app does not say where playback is. */
  timeline: MediaTimeline | null;
}

/**
 * Where playback is at `nowMs`, in milliseconds, or `null` if the app does
 * not say. It moves on from the last report only while playing, and never
 * past the end of the track.
 */
export function positionAt(session: MediaSession, nowMs: number = Date.now()): number | null {
  const timeline = session.timeline;
  if (timeline === null) {
    return null;
  }
  const elapsed = session.status === "playing" ? Math.max(0, nowMs - timeline.updatedAtMs) : 0;
  return Math.min(timeline.positionMs + elapsed * (timeline.rateMilli / 1000), timeline.durationMs);
}

/** What Rust sends, as a `media-changed` event or from `media_state`. */
export interface MediaPayload {
  revision: number;
  session: MediaSession | null;
  /** Whether `artwork` replaces the current image. */
  artworkChanged: boolean;
  /** Album art as a `data:` URL. */
  artwork: string | null;
}

/** What the UI shows. */
export interface NowPlaying {
  session: MediaSession | null;
  artwork: string | null;
  /** Revision of the payload that set `session`. */
  revision: number;
  /** Revision of the payload that set `artwork`. */
  artworkRevision: number;
}

export const NOTHING_PLAYING: NowPlaying = {
  session: null,
  artwork: null,
  revision: -1,
  artworkRevision: -1,
};

/**
 * Merges `payload` into `state`. Payloads may arrive out of order (the
 * initial `media_state` reply can race the first events), so anything older
 * than what is shown is ignored, separately for the session and the artwork.
 */
export function applyMediaPayload(state: NowPlaying, payload: MediaPayload): NowPlaying {
  let next = state;
  if (payload.revision > state.revision) {
    next = { ...next, session: payload.session, revision: payload.revision };
  }
  if (payload.artworkChanged && payload.revision > state.artworkRevision) {
    next = { ...next, artwork: payload.artwork, artworkRevision: payload.revision };
  }
  return next;
}

/**
 * Calls `onChange` with the current media session now and whenever it
 * changes. Does nothing outside Tauri.
 */
export async function watchMedia(onChange: (state: NowPlaying) => void): Promise<void> {
  if (!isTauri()) {
    return;
  }
  let state = NOTHING_PLAYING;
  const apply = (payload: MediaPayload): void => {
    const next = applyMediaPayload(state, payload);
    if (next !== state) {
      state = next;
      onChange(state);
    }
  };

  // Listen first so no change between the two calls is lost.
  await listen<MediaPayload>("media-changed", (event) => apply(event.payload));
  apply(await invoke<MediaPayload>("media_state"));
}

/** Sends a transport command to the current media app. */
export function sendMediaCommand(command: MediaCommand): void {
  if (!isTauri()) {
    return;
  }
  invoke("media_command", { command }).catch((err: unknown) => {
    console.error("media_command failed", err);
  });
}
