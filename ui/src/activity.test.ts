import { describe, expect, it } from "vitest";
import { compactActivity, defaultPage, expandedPages, keepPage, movePage } from "./activity";

const none = { media: false, timer: false };
const media = { media: true, timer: false };
const timer = { media: false, timer: true };
const both = { media: true, timer: true };

describe("compactActivity", () => {
  it("prefers a timer over media", () => {
    expect(compactActivity(none)).toBeNull();
    expect(compactActivity(media)).toBe("media");
    expect(compactActivity(timer)).toBe("timer");
    expect(compactActivity(both)).toBe("timer");
  });
});

describe("pages", () => {
  it("always offers the running apps and the timer", () => {
    expect(expandedPages(none)).toEqual(["apps", "timer"]);
    expect(expandedPages(both)).toEqual(["apps", "media", "timer"]);
  });

  it("opens on the collapsed activity or the running apps", () => {
    expect(defaultPage(none)).toBe("apps");
    expect(defaultPage(media)).toBe("media");
    expect(defaultPage(both)).toBe("timer");
  });

  it("moves between pages and stops at the ends", () => {
    expect(movePage(media, "media", 1)).toBe("timer");
    expect(movePage(media, "timer", 1)).toBe("timer");
    expect(movePage(media, "timer", -1)).toBe("media");
    expect(movePage(media, "timer", -3)).toBe("media");
    expect(movePage(media, "media", -1)).toBe("apps");
    expect(movePage(none, "media", 1)).toBe("timer");
  });

  it("falls back when the page is gone", () => {
    expect(keepPage(media, "media")).toBe("media");
    expect(keepPage(none, "media")).toBe("apps");
    expect(keepPage(timer, "media")).toBe("timer");
  });
});
