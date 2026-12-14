/**
 * The particles a theme draws inside the line: where they are and how
 * they move. Drawing them is up to the particle view.
 */
import type { ParticleColors, ParticleKind, ThemeParticles } from "./theme";

/** A pair of values to interpolate between. */
type Range = readonly [number, number];

/** How a kind of particle looks and moves. */
export interface ParticleStyle extends ParticleColors {
  /** Radius in CSS pixels. */
  size: Range;
  /** Vertical velocity from far to near in CSS pixels per second. Negative values move up. */
  velocityY: Range;
  /** How far it swings to each side, in CSS pixels. */
  sway: Range;
  /** How fast it turns, in radians per second. */
  turn: number;
  /** Opacity of the nearest ones; farther ones are fainter. */
  alpha: number;
  /** How many there are per CSS pixel of the line's width at full density. */
  perPixel: number;
}

export const PARTICLE_STYLES: Readonly<Record<ParticleKind, ParticleStyle>> = {
  snow: {
    size: [0.9, 2.1],
    velocityY: [9, 17],
    sway: [2, 5],
    turn: 0,
    alpha: 0.9,
    perPixel: 0.12,
    // White would not show on a light line, so its snow is a pale blue.
    light: ["#a9c8e8", "#bcd5ef", "#c3bdea"],
    dark: ["#ffffff", "#dcebfa", "#e3ddfb"],
  },
  confetti: {
    size: [1.6, 2.6],
    velocityY: [15, 26],
    sway: [1, 3],
    turn: 3.2,
    alpha: 0.85,
    perPixel: 0.11,
    light: ["#f6b3a2", "#f0cf6c", "#9fd9b6", "#a5c9ec", "#c3b2f0", "#f2a9ba"],
    dark: ["#ffdcd2", "#fff0bf", "#d3f1de", "#d8e9f8", "#e6defa", "#fbd6de"],
  },
  petals: {
    size: [2.2, 3.6],
    velocityY: [9, 16],
    sway: [5, 11],
    turn: 0.9,
    alpha: 0.8,
    perPixel: 0.085,
    light: ["#f5b5c6", "#f9cbd6", "#f3c1dd"],
    dark: ["#fbd6de", "#f3b9c9", "#f6d3e8"],
  },
  leaves: {
    size: [2.4, 3.8],
    velocityY: [10, 18],
    sway: [6, 13],
    turn: 1.1,
    alpha: 0.75,
    perPixel: 0.075,
    light: ["#e8a66a", "#e3bd62", "#d68a6c"],
    dark: ["#f2bd88", "#ecd08c", "#e2a085"],
  },
  embers: {
    size: [0.9, 2],
    velocityY: [-11, -21],
    sway: [3, 8],
    turn: 0.7,
    alpha: 0.85,
    perPixel: 0.095,
    light: ["#f27032", "#ed9725", "#d65342"],
    dark: ["#ff964b", "#ffda80", "#ff7456"],
  },
};

export interface Particle {
  /** The middle of its swing. */
  readonly x: number;
  y: number;
  readonly size: number;
  readonly velocityY: number;
  readonly alpha: number;
  readonly sway: number;
  /** How fast it swings, in radians per second. */
  readonly swayRate: number;
  /** Where in its swing it started. */
  readonly phase: number;
  angle: number;
  readonly turn: number;
  /** Which of its style's colours it has. */
  readonly tone: number;
  /** Seconds since it appeared. */
  age: number;
}

/** Room above and below the line for a particle to be out of sight. */
export const PARTICLE_MARGIN = 5;

/** Particles fade in and out over this much of the line's top and bottom. */
const EDGE = 9;

/** Longest step, so particles resume smoothly after a pause. */
const MAX_STEP = 0.05;

const FULL_TURN = Math.PI * 2;

/** Where `particle` is drawn across the line, its swing included. */
export function particleX(particle: Particle): number {
  return particle.x + Math.sin(particle.phase + particle.age * particle.swayRate) * particle.sway;
}

/** The opacity of `particle` in a line `height` tall: soft at both edges. */
export function particleAlpha(particle: Particle, height: number): number {
  const fade = Math.min(1, particle.y / EDGE, (height - particle.y) / EDGE);
  return particle.alpha * Math.max(0, fade);
}

/** How a theme's particles look and move: like their kind, in the theme's colours if it has some. */
export function particleStyle({ type, colors }: ThemeParticles): ParticleStyle {
  const style = PARTICLE_STYLES[type];
  return colors === undefined ? style : { ...style, light: colors.light, dark: colors.dark };
}

/** The particles of one kind moving through a box. */
export class ParticleField {
  private readonly list: Particle[] = [];
  readonly style: ParticleStyle;
  private readonly density: number;
  private readonly random: () => number;
  private width = 0;
  private height = 0;

  /**
   * @param particles what to draw.
   * @param random a number from 0 up to 1, for tests.
   */
  constructor(particles: ThemeParticles, random: () => number = Math.random) {
    this.style = particleStyle(particles);
    this.density = Math.min(Math.max(particles.density, 0), 1);
    this.random = random;
  }

  get particles(): readonly Particle[] {
    return this.list;
  }

  /** How many particles fit in a box this wide. */
  get wanted(): number {
    return Math.round(this.style.perPixel * this.width * this.density);
  }

  setSize(width: number, height: number): void {
    this.width = width;
    this.height = height;
  }

  /** Takes every particle away at once. */
  clear(): void {
    this.list.length = 0;
  }

  /**
   * Moves everything on by `seconds`. While active, new particles replace
   * those leaving the line. Returns whether there is anything left to move.
   */
  step(seconds: number, active: boolean): boolean {
    const dt = Number.isFinite(seconds) ? Math.min(Math.max(seconds, 0), MAX_STEP) : 0;
    const wanted = this.wanted;
    while (active && this.list.length < wanted) {
      // Stagger the first particles so they do not arrive in a row.
      this.list.push(this.spawn(this.random() * this.height));
    }
    for (let i = this.list.length - 1; i >= 0; i--) {
      const particle = this.list[i];
      particle.age += dt;
      particle.y += particle.velocityY * dt;
      particle.angle += particle.turn * dt;
      // Measure from the edge the particle entered, whichever way it moves.
      const travel = particle.velocityY < 0 ? this.height - particle.y : particle.y;
      if (travel <= this.height + PARTICLE_MARGIN && (active || travel >= 0)) {
        continue;
      }
      if (active && this.list.length <= wanted) {
        this.list[i] = this.spawn(0);
      } else {
        this.list.splice(i, 1);
      }
    }
    return this.list.length > 0;
  }

  /** A new particle starting `offset` pixels beyond the margin. */
  private spawn(offset: number): Particle {
    const { size, velocityY, sway, turn, alpha, light } = this.style;
    const between = ([low, high]: Range, at: number): number => low + (high - low) * at;
    // From 0, far away, to 1, near: near ones are larger, faster and bolder.
    const near = this.random();
    const speed = between(velocityY, near);
    const distance = PARTICLE_MARGIN + offset;
    return {
      x: this.random() * this.width,
      y: speed < 0 ? this.height + distance : -distance,
      size: between(size, near),
      velocityY: speed,
      alpha: alpha * between([0.55, 1], near),
      sway: between(sway, this.random()),
      swayRate: between([0.6, 1.5], this.random()),
      phase: this.random() * FULL_TURN,
      angle: this.random() * FULL_TURN,
      turn: turn * between([0.5, 1.5], this.random()) * (this.random() < 0.5 ? -1 : 1),
      tone: Math.floor(this.random() * light.length),
      age: 0,
    };
  }
}
