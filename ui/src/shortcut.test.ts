import { describe, expect, it } from "vitest";
import { NO_SHORTCUT, applyShortcutPayload, shortcutHint, startTip } from "./shortcut";

describe("applyShortcutPayload", () => {
  it("takes the first answer and ignores older ones", () => {
    const first = applyShortcutPayload(NO_SHORTCUT, { revision: 0, state: "off" });
    expect(first.revision).toBe(0);
    const taken = applyShortcutPayload(first, { revision: 2, state: "taken" });
    expect(applyShortcutPayload(taken, { revision: 1, state: "on" })).toBe(taken);
  });
});

describe("the words for the shortcut", () => {
  it("only names it in the tooltip while it works", () => {
    expect(startTip("on")).toBe("Search apps (Alt+Space)");
    expect(startTip("taken")).toBe("Search apps");
    expect(startTip("off")).toBe("Search apps");
  });

  it("says when another app has it", () => {
    expect(shortcutHint("taken")).toContain("Another app");
    expect(shortcutHint("off")).toBe(shortcutHint("on"));
  });
});
