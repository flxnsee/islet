import { describe, expect, it } from "vitest";
import {
  applyMediaPayload,
  type MediaPayload,
  type MediaSession,
  NOTHING_PLAYING,
  positionAt,
} from "./media";

const SONG: MediaSession = {
  title: "Song",
  artist: "Artist",
  album: "Album",
  status: "playing",
  controls: { play: false, pause: true, next: true, previous: true, seek: true },
  timeline: null,
};

function payload(
  revision: number,
  session: MediaSession | null,
  artwork?: string | null,
): MediaPayload {
  return {
    revision,
    session,
    artworkChanged: artwork !== undefined,
    artwork: artwork ?? null,
  };
}

describe("applyMediaPayload", () => {
  it("shows the first session with its artwork", () => {
    const state = applyMediaPayload(NOTHING_PLAYING, payload(1, SONG, "data:a"));
    expect(state.session).toEqual(SONG);
    expect(state.artwork).toBe("data:a");
  });

  it("keeps the artwork when it did not change", () => {
    let state = applyMediaPayload(NOTHING_PLAYING, payload(1, SONG, "data:a"));
    state = applyMediaPayload(state, payload(2, { ...SONG, status: "paused" }));
    expect(state.session?.status).toBe("paused");
    expect(state.artwork).toBe("data:a");
  });

  it("clears the artwork when told to", () => {
    let state = applyMediaPayload(NOTHING_PLAYING, payload(1, SONG, "data:a"));
    state = applyMediaPayload(state, payload(2, null, null));
    expect(state.session).toBeNull();
    expect(state.artwork).toBeNull();
  });

  it("ignores payloads older than what is shown", () => {
    let state = applyMediaPayload(NOTHING_PLAYING, payload(3, SONG, "data:new"));
    const before = state;
    state = applyMediaPayload(state, payload(2, { ...SONG, title: "Old" }, "data:old"));
    expect(state).toBe(before);
  });

  it("takes artwork from a late initial reply when newer events kept it", () => {
    // An event for revision 3 arrives first and leaves the artwork alone...
    let state = applyMediaPayload(NOTHING_PLAYING, payload(3, { ...SONG, status: "paused" }));
    // ...then the initial reply for revision 2 brings the artwork.
    state = applyMediaPayload(state, payload(2, SONG, "data:a"));
    expect(state.session?.status).toBe("paused");
    expect(state.artwork).toBe("data:a");
  });

  it("does not let a late initial reply undo newer artwork", () => {
    let state = applyMediaPayload(NOTHING_PLAYING, payload(3, SONG, "data:new"));
    state = applyMediaPayload(state, payload(2, SONG, "data:old"));
    expect(state.artwork).toBe("data:new");
  });
});

describe("positionAt", () => {
  const timeline = { positionMs: 10_000, durationMs: 60_000, updatedAtMs: 1_000_000, rateMilli: 1000 };

  it("predicts the player position at the reported speed", () => {
    const at = (rateMilli: number) => positionAt({ ...SONG, timeline: { ...timeline, rateMilli } }, 1_010_000);
    expect(at(1500)).toBe(25_000);
    expect(at(500)).toBe(15_000);
  });

  it("moves on from the last report while playing", () => {
    expect(positionAt({ ...SONG, timeline }, 1_002_500)).toBe(12_500);
  });

  it("stays put while paused", () => {
    expect(positionAt({ ...SONG, status: "paused", timeline }, 1_002_500)).toBe(10_000);
  });

  it("never goes back or past the end", () => {
    expect(positionAt({ ...SONG, timeline }, 999_000)).toBe(10_000);
    expect(positionAt({ ...SONG, timeline }, 9_000_000)).toBe(60_000);
  });

  it("is null without a timeline", () => {
    expect(positionAt(SONG, 1_000_000)).toBeNull();
  });
});
