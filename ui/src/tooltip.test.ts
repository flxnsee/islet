import { describe, expect, it } from "vitest";
import { unionBox } from "./tooltip";

describe("unionBox", () => {
  it("holds a glide's start and end", () => {
    const from = { x: 40, y: 60, width: 50, height: 20 };
    const to = { x: 300, y: 60, width: 120, height: 20 };
    expect(unionBox(from, to)).toEqual({ x: 40, y: 60, width: 380, height: 20 });
  });

  it("does not care about order", () => {
    const a = { x: 10, y: 5, width: 30, height: 40 };
    const b = { x: 0, y: 20, width: 20, height: 10 };
    expect(unionBox(a, b)).toEqual(unionBox(b, a));
    expect(unionBox(a, b)).toEqual({ x: 0, y: 5, width: 40, height: 40 });
  });

  it("returns a box that holds itself unchanged", () => {
    const box = { x: 1, y: 2, width: 3, height: 4 };
    expect(unionBox(box, box)).toEqual(box);
  });
});
