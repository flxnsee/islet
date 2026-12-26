// @ts-expect-error The tests run in Node, but the island's types leave it out.
import { readFileSync } from "node:fs";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Tooltip, unionBox } from "./tooltip";

const motion = vi.hoisted(() => ({ reduced: false }));
vi.mock("./motion", () => ({ reducedMotion: () => motion.reduced }));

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

/** As much of an element as the tooltip uses. */
class FakeElement {
  textContent = "";
  offsetWidth = 60;
  offsetHeight = 24;
  isConnected = true;
  readonly dataset: Record<string, string> = {};
  readonly style: Record<string, string> = {};
  readonly classList = { add: (): void => {}, remove: (): void => {} };
  private readonly left: number;
  private readonly listeners = new Map<string, (event: unknown) => void>();

  constructor(left = 0, tip?: string) {
    this.left = left;
    if (tip !== undefined) {
      this.dataset.tip = tip;
    }
  }

  addEventListener(type: string, listener: (event: unknown) => void): void {
    this.listeners.set(type, listener);
  }

  fire(type: string, event: object): void {
    this.listeners.get(type)?.(event);
  }

  closest(selector: string): FakeElement | null {
    return selector === "[data-tip]" ? this : null;
  }

  contains(): boolean {
    return true;
  }

  getBoundingClientRect(): { x: number; y: number; left: number; bottom: number; width: number; height: number } {
    return { x: this.left, y: 0, left: this.left, bottom: 40, width: 40, height: 40 };
  }
}

describe("Tooltip", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.stubGlobal("Element", FakeElement);
    vi.stubGlobal("innerWidth", 1000);
    vi.stubGlobal("document", { documentElement: { dataset: {} } });
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  /** The space the bubble takes right after it moved between two items. */
  const afterMoving = (reduced: boolean): Tooltip["bounds"] => {
    motion.reduced = reduced;
    const area = new FakeElement();
    const tooltip = new Tooltip(
      area as unknown as HTMLElement,
      new FakeElement() as unknown as HTMLElement,
      () => {},
    );
    area.fire("pointerover", { target: new FakeElement(100, "Mail") });
    vi.advanceTimersByTime(1000);
    area.fire("pointerover", { target: new FakeElement(400, "Notes") });
    return tooltip.bounds;
  };

  it("takes the whole way of a glide until it ends", () => {
    expect(afterMoving(false)).toEqual({ x: 0, y: 0, width: 450, height: 72 });
  });

  it("only takes its new place with reduced motion, where no glide ends", () => {
    expect(afterMoving(true)).toEqual({ x: 390, y: 48, width: 60, height: 24 });
  });
});

describe("reduced motion", () => {
  it("runs no transitions, so what is measured is where things stay", () => {
    // Vitest empties imported stylesheets, so read the file itself.
    const css: string = readFileSync(new URL("./style.css", import.meta.url), "utf8");
    const block = css.split("@media (prefers-reduced-motion: reduce)")[1] ?? "";
    expect(block).toContain("transition: none !important;");
    expect(block).not.toContain("transition-duration");
  });
});
