import { describe, expect, it } from "vitest";
import {
  applyLyricsPayload,
  type LyricsPayload,
  lineAt,
  MAX_OFFSET_MS,
  NO_LYRICS,
  offsetKey,
  readOffsets,
  syncedLines,
  withOffset,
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

describe("offsets", () => {
  it("keeps the latest offset of each song", () => {
    let offsets = withOffset([], "a", 500);
    offsets = withOffset(offsets, "b", -1_000);
    offsets = withOffset(offsets, "a", 1_000);
    expect(offsets).toEqual([
      ["b", -1_000],
      ["a", 1_000],
    ]);
  });

  it("forgets a song set back to zero, and limits how far", () => {
    expect(withOffset([["a", 500]], "a", 0)).toEqual([]);
    expect(withOffset([], "a", 60_000)).toEqual([["a", MAX_OFFSET_MS]]);
  });

  it("names a song the same however it is written", () => {
    expect(offsetKey(" Song ", "ARTIST")).toBe(offsetKey("song", "artist"));
    expect(offsetKey("a", "bc")).not.toBe(offsetKey("ab", "c"));
  });

  it("reads back only what it wrote", () => {
    expect(readOffsets(JSON.stringify([["a", 500]]))).toEqual([["a", 500]]);
    expect(readOffsets("not json")).toEqual([]);
    expect(readOffsets(null)).toEqual([]);
    expect(readOffsets(JSON.stringify([["a", "x"], 3, ["b", 1]]))).toEqual([["b", 1]]);
  });
});
