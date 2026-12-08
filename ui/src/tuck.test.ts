import { describe, expect, it } from "vitest";
import { NOT_COVERED, applyCoverPayload, coveredHitHeight, shouldTuck } from "./tuck";

describe("applyCoverPayload", () => {
  it("takes newer changes", () => {
    const next = applyCoverPayload(NOT_COVERED, { revision: 1, covered: true });
    expect(next).toEqual({ covered: true, revision: 1 });
  });

  it("ignores older ones", () => {
    const state = { covered: true, revision: 3 };
    expect(applyCoverPayload(state, { revision: 2, covered: false })).toBe(state);
  });

  it("only moves the revision when nothing changed", () => {
    const state = { covered: true, revision: 3 };
    expect(applyCoverPayload(state, { revision: 4, covered: true })).toEqual({ covered: true, revision: 4 });
  });
});

describe("shouldTuck", () => {
  it("tucks only when covered, not hovered and nothing is open", () => {
    expect(shouldTuck(true, false, false)).toBe(true);
    expect(shouldTuck(false, false, false)).toBe(false);
    expect(shouldTuck(true, true, false)).toBe(false);
    expect(shouldTuck(true, false, true)).toBe(false);
  });
});

describe("coveredHitHeight", () => {
  it("keeps a thin strip at the edge when tucked", () => {
    expect(coveredHitHeight(3, true, 6)).toBe(6);
    expect(coveredHitHeight(-10, true, 6)).toBe(3);
  });

  it("reaches under the shadow when out", () => {
    expect(coveredHitHeight(54, false, 6)).toBe(60);
  });
});
