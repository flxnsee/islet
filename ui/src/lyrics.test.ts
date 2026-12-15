import { describe, expect, it } from "vitest";
import {
  applyLyricsPayload,
  type LyricsPayload,
  lineAt,
  NO_LYRICS,
  syncedLines,
} from "./lyrics";
import type { MediaSession } from "./media";

const SONG: MediaSession = {
  title: "Song",
  artist: "Artist",
  album: "Album",
  status: "playing",
  controls: { play: false, pause: true, next: true, previous: true, seek: true },
  timeline: null,
};

const LINES = [
  { atMs: 1_000, text: "one" },
  { atMs: 3_000, text: "" },
  { atMs: 5_000, text: "three" },
];

function found(revision: number, title = "Song", artist = "Artist"): LyricsPayload {
  return { revision, status: "found", title, artist, lyrics: { kind: "synced", lines: LINES } };
}

describe("lineAt", () => {
  it("finds the line that started last", () => {
    expect(lineAt(LINES, 1_000)).toBe(0);
    expect(lineAt(LINES, 2_999)).toBe(0);
    expect(lineAt(LINES, 3_000)).toBe(1);
    expect(lineAt(LINES, 60_000)).toBe(2);
  });

  it("is before every line until the first starts", () => {
    expect(lineAt(LINES, 0)).toBe(-1);
    expect(lineAt([], 5_000)).toBe(-1);
  });
});

describe("syncedLines", () => {
  it("gives the lines of the song playing", () => {
    expect(syncedLines(found(1), SONG)).toBe(LINES);
  });

  it("gives none for another song, while the new one is looked up", () => {
    expect(syncedLines(found(1, "Old song"), SONG)).toBeNull();
    expect(syncedLines(found(1, "Song", "Someone else"), SONG)).toBeNull();
  });

  it("gives none without a song or timed lines", () => {
    expect(syncedLines(found(1), null)).toBeNull();
    const plain: LyricsPayload = {
      ...found(1),
      lyrics: { kind: "plain", text: "one\nthree" },
    };
    expect(syncedLines(plain, SONG)).toBeNull();
    expect(syncedLines(NO_LYRICS, SONG)).toBeNull();
  });
});

describe("applyLyricsPayload", () => {
  it("takes only newer lyrics", () => {
    const first = applyLyricsPayload(NO_LYRICS, found(2));
    expect(first.revision).toBe(2);
    expect(applyLyricsPayload(first, found(1, "Old song"))).toBe(first);
  });
});
