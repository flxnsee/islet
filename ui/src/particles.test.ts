import { describe, expect, it } from "vitest";
import {
  PARTICLE_MARGIN,
  PARTICLE_STYLES,
  ParticleField,
  particleAlpha,
  particleStyle,
  particleX,
} from "./particles";
import type { ParticleKind } from "./theme";

const KINDS = Object.keys(PARTICLE_STYLES) as ParticleKind[];
const WIDTH = 700;
const HEIGHT = 44;
const FRAME = 1 / 60;

/** Repeatable numbers from 0 up to 1. */
function seeded(seed = 1): () => number {
  let state = seed;
  return () => {
    state = (state * 48271) % 2147483647;
    return state / 2147483647;
  };
}

function field(kind: ParticleKind = "snow", density = 0.4): ParticleField {
  const made = new ParticleField({ type: kind, density }, seeded());
  made.setSize(WIDTH, HEIGHT);
  return made;
}

function run(target: ParticleField, seconds: number, active: boolean): void {
  for (let time = 0; time < seconds; time += FRAME) {
    target.step(FRAME, active);
  }
}

describe("PARTICLE_STYLES", () => {
  it.each(KINDS)("has as many dark colours as light ones for %s", (kind) => {
    expect(PARTICLE_STYLES[kind].dark).toHaveLength(PARTICLE_STYLES[kind].light.length);
  });
});

describe("particleStyle", () => {
  it.each(KINDS)("keeps the colours of %s when the theme has none", (kind) => {
    expect(particleStyle({ type: kind, density: 0.4 })).toEqual(PARTICLE_STYLES[kind]);
  });

  it("uses the theme's colours and leaves the rest alone", () => {
    const colors = { light: ["#0057b7", "#ffd700"], dark: ["#4d9bff", "#ffe14d"] };
    const style = particleStyle({ type: "confetti", density: 0.4, colors });
    expect(style).toEqual({ ...PARTICLE_STYLES.confetti, ...colors });
    expect(PARTICLE_STYLES.confetti.light).not.toEqual(colors.light);
  });
});

describe("ParticleField", () => {
  it.each([1, 2, 8])("spreads its particles over the theme's %i colours", (count) => {
    const list = Array.from({ length: count }, (_, i) => `#00000${i}`);
    const colors = { light: list, dark: list };
    const confetti = new ParticleField({ type: "confetti", density: 1, colors }, seeded());
    confetti.setSize(WIDTH, HEIGHT);
    run(confetti, 5, true);
    const used = new Set(confetti.particles.map(({ tone }) => confetti.style.light[tone]));
    expect([...used].sort()).toEqual(list);
  });

  it("has nothing to move until it falls", () => {
    const snow = field();
    expect(snow.step(FRAME, false)).toBe(false);
    expect(snow.particles).toHaveLength(0);
  });

  it("brings particles in from above the line", () => {
    const snow = field();
    expect(snow.step(0, true)).toBe(true);
    expect(snow.particles).toHaveLength(snow.wanted);
    for (const particle of snow.particles) {
      expect(particle.y).toBeLessThanOrEqual(-PARTICLE_MARGIN);
      expect(particle.x).toBeGreaterThanOrEqual(0);
      expect(particle.x).toBeLessThan(WIDTH);
    }
  });

  it("brings embers in from below and carries them upwards", () => {
    const embers = field("embers");
    embers.step(0, true);
    const start = embers.particles.map((particle) => particle.y);
    expect(start.every((y) => y >= HEIGHT + PARTICLE_MARGIN)).toBe(true);
    run(embers, 2, true);
    expect(embers.particles.some((particle) => particleAlpha(particle, HEIGHT) > 0)).toBe(true);
    embers.particles.forEach((particle, i) => {
      expect(particle.y).toBeLessThan(start[i]);
    });
  });

  it("has more particles in a denser field and a wider line", () => {
    expect(field("snow", 1).wanted).toBeGreaterThan(field("snow", 0.4).wanted);
    const narrow = field();
    narrow.setSize(WIDTH / 2, HEIGHT);
    expect(narrow.wanted).toBeLessThan(field().wanted);
  });

  it("keeps the density between none and full", () => {
    expect(field("snow", 5).wanted).toBe(field("snow", 1).wanted);
    const none = field("snow", 0);
    expect(none.step(FRAME, true)).toBe(false);
    expect(field("snow", -1).wanted).toBe(0);
  });

  it.each(KINDS)("keeps the same number of %s while active", (kind) => {
    const active = field(kind);
    run(active, 30, true);
    expect(active.particles).toHaveLength(active.wanted);
    for (const particle of active.particles) {
      expect(particle.y).toBeGreaterThanOrEqual(-PARTICLE_MARGIN);
      expect(particle.y).toBeLessThanOrEqual(HEIGHT + PARTICLE_MARGIN);
    }
  });

  it.each(KINDS)("lets the last %s leave, then has nothing to move", (kind) => {
    const active = field(kind, 1);
    run(active, 10, true);
    run(active, 6, false);
    expect(active.step(FRAME, false)).toBe(false);
  });

  it.each(KINDS)("drops unseen %s as soon as it stops", (kind) => {
    const active = field(kind);
    active.step(0, true);
    expect(active.step(FRAME, false)).toBe(false);
  });

  it("takes everything away at once when cleared", () => {
    const snow = field();
    run(snow, 2, true);
    snow.clear();
    expect(snow.particles).toHaveLength(0);
    expect(snow.step(FRAME, false)).toBe(false);
  });

  it("falls again after it stopped", () => {
    const snow = field();
    run(snow, 2, true);
    run(snow, 8, false);
    expect(snow.step(FRAME, true)).toBe(true);
    expect(snow.particles).toHaveLength(snow.wanted);
  });

  it("thins out when the line shrinks", () => {
    const snow = field("snow", 1);
    run(snow, 5, true);
    snow.setSize(WIDTH / 2, HEIGHT);
    run(snow, 8, true);
    expect(snow.particles).toHaveLength(snow.wanted);
  });

  it("does not jump after a long pause, or move backwards", () => {
    const snow = field();
    run(snow, 2, true);
    const before = snow.particles.map((particle) => particle.y);
    snow.step(-1, true);
    snow.step(Number.NaN, true);
    expect(snow.particles.map((particle) => particle.y)).toEqual(before);
    snow.step(60, true);
    snow.particles.forEach((particle, i) => {
      expect(particle.y - before[i]).toBeLessThan(2);
    });
  });
});

describe("particleX", () => {
  it("stays within its swing", () => {
    const leaves = field("leaves");
    run(leaves, 5, true);
    for (const particle of leaves.particles) {
      expect(Math.abs(particleX(particle) - particle.x)).toBeLessThanOrEqual(particle.sway);
    }
  });
});

describe("particleAlpha", () => {
  it("fades at both edges and never goes below zero", () => {
    const snow = field();
    snow.step(0, true);
    const [particle] = snow.particles;
    const at = (y: number): number => particleAlpha({ ...particle, y }, HEIGHT);
    expect(at(-PARTICLE_MARGIN)).toBe(0);
    expect(at(HEIGHT + PARTICLE_MARGIN)).toBe(0);
    expect(at(HEIGHT / 2)).toBe(particle.alpha);
    expect(at(2)).toBeGreaterThan(0);
    expect(at(2)).toBeLessThan(particle.alpha);
  });
});
