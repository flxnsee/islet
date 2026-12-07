import { describe, expect, it } from "vitest";
import { POP, SOFT, Spring, type SpringConfig, springEasing } from "./spring";

/** Snappy with a small, visible overshoot (damping ratio 0.75). */
const EXPAND: SpringConfig = { stiffness: 400, damping: 30, mass: 1 };

/** Quick and nearly without bounce (damping ratio about 0.9). */
const COLLAPSE: SpringConfig = { stiffness: 500, damping: 40, mass: 1 };

const FRAME = 1 / 60;

/** Steps at 60 fps until rest and returns the frame count and value range. */
function run(spring: Spring, maxFrames = 600): { frames: number; min: number; max: number } {
  let min = spring.value;
  let max = spring.value;
  for (let frames = 1; frames <= maxFrames; frames++) {
    const done = spring.step(FRAME);
    min = Math.min(min, spring.value);
    max = Math.max(max, spring.value);
    if (done) {
      return { frames, min, max };
    }
  }
  throw new Error(`spring did not settle within ${maxFrames} frames`);
}

describe("Spring", () => {
  it("starts at rest on its initial value", () => {
    const spring = new Spring(36, EXPAND);
    expect(spring.atRest).toBe(true);
    expect(spring.step(FRAME)).toBe(true);
    expect(spring.value).toBe(36);
  });

  it("settles exactly on the target in under a second", () => {
    const spring = new Spring(126, EXPAND);
    spring.setTarget(340);
    const { frames } = run(spring);
    expect(spring.value).toBe(340);
    expect(spring.velocity).toBe(0);
    expect(frames).toBeLessThan(60);
  });

  it("overshoots a little when expanding", () => {
    const spring = new Spring(0, EXPAND);
    spring.setTarget(100);
    const { max } = run(spring);
    // Damping ratio 0.75 gives roughly 3% overshoot.
    expect(max).toBeGreaterThan(100.5);
    expect(max).toBeLessThan(105);
  });

  it("barely overshoots when collapsing", () => {
    const spring = new Spring(340, COLLAPSE);
    spring.setTarget(126);
    const { min } = run(spring);
    // Less than half a percent of the 214 px travel.
    expect(126 - min).toBeLessThan(1);
  });

  it("never overshoots when critically damped", () => {
    const critical: SpringConfig = { stiffness: 400, damping: 40, mass: 1 };
    const spring = new Spring(0, critical);
    spring.setTarget(100);
    const { max } = run(spring);
    expect(max).toBeLessThanOrEqual(100);
  });

  it("keeps its velocity when retargeted mid-flight", () => {
    const spring = new Spring(0, EXPAND);
    spring.setTarget(100);
    for (let i = 0; i < 5; i++) {
      spring.step(FRAME);
    }
    const { value, velocity } = spring;
    spring.setTarget(0, COLLAPSE);
    expect(spring.value).toBe(value);
    expect(spring.velocity).toBe(velocity);
    run(spring);
    expect(spring.value).toBe(0);
  });

  it("stays stable across a long frame gap", () => {
    const spring = new Spring(0, EXPAND);
    spring.setTarget(100);
    spring.step(5);
    expect(Number.isFinite(spring.value)).toBe(true);
    expect(Math.abs(spring.value)).toBeLessThan(200);
    run(spring);
    expect(spring.value).toBe(100);
  });

  it("ignores zero, negative and non-finite frame times", () => {
    const spring = new Spring(0, EXPAND);
    spring.setTarget(100);
    for (const dt of [0, -1, Number.NaN, Number.POSITIVE_INFINITY]) {
      expect(spring.step(dt)).toBe(false);
      expect(spring.value).toBe(0);
    }
  });

  it("jumps without animating", () => {
    const spring = new Spring(0, EXPAND);
    spring.setTarget(100);
    spring.step(FRAME);
    spring.jump(50);
    expect(spring.atRest).toBe(true);
    expect(spring.value).toBe(50);
    expect(spring.target).toBe(50);
  });

  it("rejects invalid configs", () => {
    const bad: SpringConfig[] = [
      { stiffness: 0, damping: 10, mass: 1 },
      { stiffness: 100, damping: -1, mass: 1 },
      { stiffness: 100, damping: 10, mass: 0 },
      { stiffness: Number.NaN, damping: 10, mass: 1 },
    ];
    for (const config of bad) {
      expect(() => new Spring(0, config)).toThrow(RangeError);
      expect(() => new Spring(0, EXPAND).setTarget(1, config)).toThrow(RangeError);
    }
  });
});

describe("springEasing", () => {
  const points = (easing: string): number[] =>
    easing
      .replace(/^linear\(|\)$/g, "")
      .split(",")
      .map(Number);

  it("runs from 0 to 1 as a CSS linear() curve", () => {
    const { easing } = springEasing(SOFT);
    expect(easing.startsWith("linear(")).toBe(true);
    const values = points(easing);
    expect(values[0]).toBe(0);
    expect(values.at(-1)).toBe(1);
    expect(values.every(Number.isFinite)).toBe(true);
  });

  it("overshoots a little for a soft spring and more for a bouncy one", () => {
    const soft = Math.max(...points(springEasing(SOFT).easing));
    const pop = Math.max(...points(springEasing(POP).easing));
    expect(soft).toBeGreaterThan(1);
    expect(soft).toBeLessThan(1.05);
    expect(pop).toBeGreaterThan(soft);
  });

  it("never overshoots a critically damped spring", () => {
    const critical = { stiffness: 400, damping: 40, mass: 1 };
    expect(Math.max(...points(springEasing(critical).easing))).toBeLessThanOrEqual(1);
  });

  it("lasts as long as the spring takes to settle", () => {
    const soft = springEasing(SOFT).duration;
    expect(soft).toBeGreaterThan(400);
    expect(soft).toBeLessThan(1000);
    const slow = springEasing({ stiffness: 60, damping: 8, mass: 1 }).duration;
    expect(slow).toBeGreaterThan(soft);
  });

  it("stops at a limit for a spring that barely settles", () => {
    expect(springEasing({ stiffness: 100, damping: 0, mass: 1 }).duration).toBe(3000);
  });
});
