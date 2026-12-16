import { describe, expect, it, vi } from "vitest";
import type { MediaTimeline } from "./media";

vi.mock("./motion", () => ({ animate: vi.fn(), kick: vi.fn() }));
import { lineTiming } from "./lyricsView";

const timeline: MediaTimeline = { positionMs: 0, updatedAtMs: 0, durationMs: 10_000, rateMilli: 1000 };
const lines = [{ atMs: 0, text: "First" }, { atMs: 6_000, text: "Last" }];

describe("lineTiming", () => {
  it("never waits for a line past the track's end", () => {
    const late = [...lines, { atMs: 10_201, text: "" }];
    expect(lineTiming(late, 6_000, timeline)).toEqual({ index: 1, delay: null, scrollMs: 4000 });
    expect(lineTiming(late, 10_000, timeline).delay).toBeNull();
  });

  it("uses the remaining time for the final line's scroll", () => {
    expect(lineTiming(lines, 7_000, timeline)).toEqual({ index: 1, delay: null, scrollMs: 3000 });
  });

  it("adapts scroll and wake times to the reported speed", () => {
    const fast = { ...timeline, rateMilli: 1500 };
    expect(lineTiming(lines, 0, fast)).toEqual({ index: 0, delay: 3850, scrollMs: 3850 });
    expect(lineTiming(lines, 6_000, { ...timeline, rateMilli: 500 }).scrollMs).toBe(8000);
  });
});
