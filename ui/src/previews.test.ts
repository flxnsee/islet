import { describe, expect, it } from "vitest";
import type { AppWindow, TaskbarItem } from "./apps";
import { FADE_DELAY, FADE_DURATION, MAX_PREVIEWS, fadeOpacity, hasPreviews } from "./previews";

function item(windows: number, pinned = false): TaskbarItem {
  const list: AppWindow[] = Array.from({ length: windows }, (_, i) => ({
    id: i + 1,
    title: `Window ${i + 1}`,
    minimized: false,
    active: false,
    attention: false,
  }));
  return {
    id: "path:c:\\editor.exe",
    name: "Editor",
    pinned,
    app:
      windows === 0
        ? null
        : {
            id: "path:c:\\editor.exe",
            name: "Editor",
            active: false,
            attention: false,
            windows: list,
            canEnd: true,
            alsoEnds: [],
          },
  };
}

describe("hasPreviews", () => {
  it("previews running apps with a few windows", () => {
    expect(hasPreviews(item(1))).toBe(true);
    expect(hasPreviews(item(MAX_PREVIEWS, true))).toBe(true);
  });

  it("skips pins that are not running and apps with too many windows", () => {
    expect(hasPreviews(item(0, true))).toBe(false);
    expect(hasPreviews(item(MAX_PREVIEWS + 1))).toBe(false);
  });
});

describe("fadeOpacity", () => {
  it("waits for the cards to settle, then fades in", () => {
    expect(fadeOpacity(0)).toBe(0);
    expect(fadeOpacity(FADE_DELAY)).toBe(0);
    const half = fadeOpacity(FADE_DELAY + FADE_DURATION / 2);
    expect(half).toBeGreaterThan(0.5);
    expect(half).toBeLessThan(1);
    expect(fadeOpacity(FADE_DELAY + FADE_DURATION)).toBe(1);
    expect(fadeOpacity(10_000)).toBe(1);
  });

  it("only grows", () => {
    let last = 0;
    for (let t = 0; t <= FADE_DELAY + FADE_DURATION + 20; t += 5) {
      const next = fadeOpacity(t);
      expect(next).toBeGreaterThanOrEqual(last);
      last = next;
    }
  });

  it("shows at once when motion is reduced, and treats bad times as not started", () => {
    expect(fadeOpacity(0, true)).toBe(1);
    expect(fadeOpacity(Number.NaN)).toBe(0);
  });
});
