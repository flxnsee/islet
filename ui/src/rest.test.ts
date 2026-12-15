import { describe, expect, it } from "vitest";
import { LIVELY, Liveliness } from "./rest";

describe("Liveliness", () => {
  it("rests until something happens", () => {
    const state = new Liveliness();
    expect(state.moving(false, 0)).toBe(false);
    expect(state.untilRest(0)).toBeNull();
  });

  it("moves for a moment after a change", () => {
    const state = new Liveliness();
    state.wake(1_000);
    expect(state.moving(false, 1_000)).toBe(true);
    expect(state.untilRest(1_000)).toBe(LIVELY);
    expect(state.moving(false, 1_000 + LIVELY - 1)).toBe(true);
    expect(state.moving(false, 1_000 + LIVELY)).toBe(false);
  });

  it("does not cut a moment short with an earlier one", () => {
    const state = new Liveliness();
    state.wake(5_000);
    state.wake(1_000);
    expect(state.untilRest(5_000)).toBe(LIVELY);
  });

  it("moves while the pointer is on the island, and a moment after it leaves", () => {
    const state = new Liveliness();
    state.hover(true, 0);
    expect(state.moving(false, 60_000)).toBe(true);
    expect(state.untilRest(60_000)).toBeNull();
    state.hover(false, 60_000);
    expect(state.moving(false, 60_000 + LIVELY - 1)).toBe(true);
    expect(state.moving(false, 60_000 + LIVELY)).toBe(false);
  });

  it("does not wake for a pointer that was never on the island", () => {
    const state = new Liveliness();
    state.hover(false, 0);
    expect(state.moving(false, 0)).toBe(false);
  });

  it("moves while a panel or popup is open", () => {
    const state = new Liveliness();
    expect(state.moving(true, 0)).toBe(true);
  });
});
