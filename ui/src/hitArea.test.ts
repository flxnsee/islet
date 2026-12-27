import { describe, expect, it } from "vitest";
import { panelRoom } from "./hitArea";

describe("panelRoom", () => {
  it("is the whole window where the screen has room for it", () => {
    expect(panelRoom(1040, 1)).toBe(640);
    expect(panelRoom(1040, 1.2)).toBe(640);
  });

  it("stops at the edge of a short screen, sooner with a large island", () => {
    expect(panelRoom(600, 1)).toBe(600);
    expect(panelRoom(600, 1.2)).toBe(500);
    expect(panelRoom(600, 0.85)).toBe(640);
  });

  it("does without a screen height", () => {
    expect(panelRoom(0, 1)).toBe(640);
  });
});
