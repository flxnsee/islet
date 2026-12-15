import type { LyricLine, LyricsPayload } from "./lyrics";
import type { MediaSession } from "./media";

/** Made-up words for the demo songs, a line every few seconds. */
const WORDS: Record<string, string[]> = {
  "Midnight Drive": [
    "Headlights on an empty road",
    "The radio hums a song I know",
    "",
    "We drive until the city sleeps",
    "And every sign says nothing here is ours to keep, so we just keep on going past the edge of town",
    "Midnight drive",
    "Midnight drive",
    "",
  ],
  Evergreen: [
    "Pines along the morning hill",
    "The frost is gone, the air is still",
    "Something green that never fades",
    "",
  ],
};

/** A demo song whose words are not timed. */
const PLAIN: Record<string, string> = {
  "Deep Water": "Down where the light gives out\nThe harbour keeps its secrets\n\nDeep water, deep water\nHold me while the tide turns",
};

const made = new Map<string, LyricLine[]>();

/**
 * Development only: lyrics for the demo songs that have words, as Rust
 * would send them, and none for the rest.
 */
export function demoLyrics(session: MediaSession | null, revision: number): LyricsPayload {
  const words = session === null ? undefined : WORDS[session.title];
  const plain = session === null ? undefined : PLAIN[session.title];
  if (session !== null && plain !== undefined) {
    return {
      revision,
      status: "found",
      title: session.title,
      artist: session.artist,
      lyrics: { kind: "plain", text: plain },
    };
  }
  if (session === null || words === undefined) {
    return {
      revision,
      status: session === null ? "off" : "missing",
      title: session?.title ?? "",
      artist: session?.artist ?? "",
      lyrics: null,
    };
  }
  // The verse comes round again and again, from two seconds in. The same
  // song keeps the same lines, as it would from Rust.
  let lines = made.get(session.title);
  if (lines === undefined) {
    lines = [];
    for (let at = 2_000, i = 0; at < 200_000; at += 3_500, i++) {
      lines.push({ atMs: at, text: words[i % words.length] ?? "" });
    }
    made.set(session.title, lines);
  }
  return {
    revision,
    status: "found",
    title: session.title,
    artist: session.artist,
    lyrics: { kind: "synced", lines },
  };
}
