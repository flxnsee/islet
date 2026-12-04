import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type PlaybackStatus = "playing" | "paused" | "stopped";

export type MediaCommand = "play" | "pause" | "togglePlayPause" | "next" | "previous";

export interface MediaControls {
  play: boolean;
  pause: boolean;
  next: boolean;
  previous: boolean;
}

export interface MediaSession {
  title: string;
  artist: string;
  album: string;
  status: PlaybackStatus;
  controls: MediaControls;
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
