import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { MediaSession } from "./media";

/** One timed line. An empty `text` is a gap, such as a solo. */
export interface LyricLine {
  atMs: number;
  text: string;
}

export type Lyrics =
  | { kind: "synced"; lines: LyricLine[] }
  | { kind: "plain"; text: string }
  | { kind: "instrumental" };

export type LyricsStatus = "off" | "looking" | "found" | "missing" | "failed";

/** What Rust sends, as a `lyrics-changed` event or from `lyrics_state`. */
export interface LyricsPayload {
  revision: number;
  status: LyricsStatus;
  /** The song the lyrics are for, as the player names it. */
  title: string;
  artist: string;
  lyrics: Lyrics | null;
}

export const NO_LYRICS: LyricsPayload = {
  revision: -1,
  status: "off",
  title: "",
  artist: "",
  lyrics: null,
};

/** `next` if it is newer than `current`, else `current`. */
export function applyLyricsPayload(current: LyricsPayload, next: LyricsPayload): LyricsPayload {
  return next.revision > current.revision ? next : current;
}

/**
 * The timed lines for `session`, or `null` if there are none for it: no
 * lyrics, only plain ones, or lyrics of the song before, which stay until
 * Rust has looked up the new one.
 */
export function syncedLines(payload: LyricsPayload, session: MediaSession | null): LyricLine[] | null {
  if (
    session === null ||
    payload.lyrics?.kind !== "synced" ||
    payload.title !== session.title ||
    payload.artist !== session.artist
  ) {
    return null;
  }
  return payload.lyrics.lines;
}

/**
 * The index of the line sung at `positionMs`: the last one that started by
 * then, or -1 before the first.
 */
export function lineAt(lines: readonly LyricLine[], positionMs: number): number {
  let low = 0;
  let high = lines.length - 1;
  let found = -1;
  while (low <= high) {
    const mid = (low + high) >> 1;
    if ((lines[mid]?.atMs ?? Infinity) <= positionMs) {
      found = mid;
      low = mid + 1;
    } else {
      high = mid - 1;
    }
  }
  return found;
}

/**
 * Calls `onChange` with the lyrics of the song playing now and whenever
 * they change. Does nothing outside Tauri.
 */
export async function watchLyrics(onChange: (payload: LyricsPayload) => void): Promise<void> {
  if (!isTauri()) {
    return;
  }
  let current = NO_LYRICS;
  const apply = (payload: LyricsPayload): void => {
    const next = applyLyricsPayload(current, payload);
    if (next !== current) {
      current = next;
      onChange(current);
    }
  };
  // Listen first so no change between the two calls is lost.
  await listen<LyricsPayload>("lyrics-changed", (event) => apply(event.payload));
  apply(await invoke<LyricsPayload>("lyrics_state"));
}

/** How far lyrics may be moved, either way. */
export const MAX_OFFSET_MS = 10_000;
/** How many songs' offsets are kept. */
const MAX_OFFSETS = 200;

/** The key a song's offset is kept under. */
export function offsetKey(title: string, artist: string): string {
  return `${artist.trim().toLowerCase()}\u0000${title.trim().toLowerCase()}`;
}

/**
 * `offsets` with `ms` kept for `key`, as the most recent, and the oldest
 * dropped past {@link MAX_OFFSETS}. An offset of zero is not kept.
 */
export function withOffset(
  offsets: ReadonlyArray<[string, number]>,
  key: string,
  ms: number,
): [string, number][] {
  const rest = offsets.filter(([k]) => k !== key);
  const clamped = Math.max(-MAX_OFFSET_MS, Math.min(MAX_OFFSET_MS, Math.round(ms)));
  const next: [string, number][] = clamped === 0 ? rest : [...rest, [key, clamped]];
  return next.slice(-MAX_OFFSETS);
}

/** The offsets read back from `stored`, ignoring anything malformed. */
export function readOffsets(stored: string | null): [string, number][] {
  try {
    const parsed: unknown = JSON.parse(stored ?? "[]");
    if (!Array.isArray(parsed)) {
      return [];
    }
    return parsed.filter(
      (entry): entry is [string, number] =>
        Array.isArray(entry) &&
        typeof entry[0] === "string" &&
        typeof entry[1] === "number" &&
        Number.isFinite(entry[1]),
    );
  } catch {
    return [];
  }
}
