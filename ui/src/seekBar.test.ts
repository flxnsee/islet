import { describe, expect, it } from "vitest";
import type { MediaSession, MediaTimeline } from "./media";
import { Playhead, SEEK_HOLD_MS } from "./seekBar";

const START = 1_000_000;

const TIMELINE: MediaTimeline = {
  positionMs: 10_000,
  durationMs: 200_000,
  updatedAtMs: START,
  rateMilli: 1000,
};

const song = (over: Partial<MediaSession> = {}): MediaSession => ({
  title: "Song",
  artist: "Artist",
  album: "Album",
  status: "playing",
  controls: { play: false, pause: true, next: true, previous: true, seek: true },
  timeline: TIMELINE,
  ...over,
});

const following = (session: MediaSession): Playhead => {
  const playhead = new Playhead();
  playhead.setSession(session);
  return playhead;
};

describe("Playhead", () => {
  it("follows what the player reports", () => {
    expect(following(song()).at(START + 5000)).toBe(15_000);
    expect(following(song({ timeline: null })).at(START)).toBeNull();
    expect(new Playhead().at(START)).toBeNull();
  });

  it("plays on from a seek before the player follows", () => {
    const playhead = following(song());
    playhead.seek(90_000, START + 1000);
    expect(playhead.at(START + 1000)).toBe(90_000);
    expect(playhead.at(START + 2000)).toBe(91_000);
  });

  it("stays at a seek while paused", () => {
    const playhead = following(song({ status: "paused" }));
    playhead.seek(90_000, START);
    expect(playhead.at(START + 1000)).toBe(90_000);
  });

  it("is not moved back by an update with the old report", () => {
    const playhead = following(song());
    playhead.seek(90_000, START);
    playhead.setSession(song({ timeline: { ...TIMELINE } }));
    expect(playhead.at(START)).toBe(90_000);
  });

  it("takes the player's word once it reports again", () => {
    const playhead = following(song());
    playhead.seek(90_000, START);
    playhead.setSession(
      song({ timeline: { ...TIMELINE, positionMs: 88_000, updatedAtMs: START + 300 } }),
    );
    expect(playhead.isHeld(START + 300)).toBe(false);
    expect(playhead.at(START + 300)).toBe(88_000);
  });

  it("goes back when the player ignores the seek", () => {
    const playhead = following(song());
    playhead.seek(90_000, START);
    expect(playhead.at(START + SEEK_HOLD_MS)).toBe(10_000 + SEEK_HOLD_MS);
  });

  it("forgets a seek when another song starts", () => {
    const playhead = following(song());
    playhead.seek(90_000, START);
    expect(playhead.setSession(song())).toBe(false);
    expect(playhead.setSession(song({ title: "Next" }))).toBe(true);
    expect(playhead.at(START)).toBe(10_000);
  });
});
