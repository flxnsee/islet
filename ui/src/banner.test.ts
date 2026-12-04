import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Banner, type BannerPill } from "./banner";
import type { PillState } from "./pill";

class FakePill implements BannerPill {
  state: PillState = "collapsed";
  setState(state: PillState): void {
    this.state = state;
  }
}

function setup(start: PillState = "collapsed") {
  const pill = new FakePill();
  pill.state = start;
  const el = { dataset: {} as DOMStringMap };
  return { pill, el, banner: new Banner(pill, el) };
}

describe("Banner", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("shows, then returns to the previous shape", () => {
    const { pill, el, banner } = setup("expanded");
    banner.show("battery", 3000);
    expect(pill.state).toBe("banner");
    expect(el.dataset.banner).toBe("battery");
    expect(banner.kind).toBe("battery");

    vi.advanceTimersByTime(2999);
    expect(banner.active).toBe(true);
    vi.advanceTimersByTime(1);
    expect(banner.active).toBe(false);
    expect(pill.state).toBe("expanded");
    expect(el.dataset.banner).toBeUndefined();
  });

  it("restarts the timer and keeps the original shape when replaced", () => {
    const { pill, banner } = setup("expanded");
    banner.show("battery", 3000);
    vi.advanceTimersByTime(2000);
    banner.show("battery", 3000);
    vi.advanceTimersByTime(2000);
    expect(pill.state).toBe("banner");
    vi.advanceTimersByTime(1000);
    expect(pill.state).toBe("expanded");
  });

  it("dismisses early", () => {
    const { pill, banner } = setup();
    banner.show("battery", 3000);
    banner.dismiss();
    expect(pill.state).toBe("collapsed");
    expect(banner.active).toBe(false);
    // The old timer must not fire later.
    pill.state = "expanded";
    vi.advanceTimersByTime(5000);
    expect(pill.state).toBe("expanded");
  });

  it("returns to a shape changed while showing", () => {
    const { pill, banner } = setup("expanded");
    banner.show("battery", 3000);
    banner.resumeTo("collapsed");
    vi.advanceTimersByTime(3000);
    expect(pill.state).toBe("collapsed");
  });

  it("ignores resumeTo and dismiss when nothing shows", () => {
    const { pill, banner } = setup("expanded");
    banner.resumeTo("collapsed");
    banner.dismiss();
    expect(pill.state).toBe("expanded");
    expect(banner.kind).toBeUndefined();
  });
});
