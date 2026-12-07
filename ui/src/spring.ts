/** Physical parameters of a damped spring. */
export interface SpringConfig {
  /** Spring constant: higher pulls harder towards the target. */
  stiffness: number;
  /** Friction: higher loses energy faster and overshoots less. */
  damping: number;
  /** Inertia: higher moves slower and swings longer. */
  mass: number;
}

/** Snappy with a small, visible overshoot (damping ratio 0.75). */
export const EXPAND: SpringConfig = { stiffness: 400, damping: 30, mass: 1 };

/** Quick and nearly without bounce (damping ratio about 0.9). */
export const COLLAPSE: SpringConfig = { stiffness: 500, damping: 40, mass: 1 };

/** Settles with a whisper of overshoot: the line growing, things moving. */
export const SOFT: SpringConfig = { stiffness: 230, damping: 23, mass: 1 };

/** A little bounce: icons, buttons and small things popping in. */
export const POP: SpringConfig = { stiffness: 420, damping: 19, mass: 1 };

/** Fixed integration step. Small enough to stay stable for stiff springs. */
const SUBSTEP = 1 / 240;

/**
 * Longest frame time simulated in one call. A longer gap (window hidden,
 * debugger pause) only slows the animation down instead of making it jump.
 */
const MAX_FRAME = 0.1;

/** Distance from the target, in units of the value, that counts as arrived. */
const REST_DISTANCE = 0.01;

/** Speed, in units per second, below which the spring counts as at rest. */
const REST_SPEED = 0.05;

function validate(config: SpringConfig): SpringConfig {
  const { stiffness, damping, mass } = config;
  const finite = [stiffness, damping, mass].every(Number.isFinite);
  if (!finite || stiffness <= 0 || mass <= 0 || damping < 0) {
    throw new RangeError(`invalid spring config: ${JSON.stringify(config)}`);
  }
  return { ...config };
}

/**
 * A single value animated by a damped spring.
 *
 * Changing the target keeps the current velocity, so retargeting mid-flight
 * stays smooth. Call {@link Spring.step} once per frame until it reports
 * that the spring is at rest.
 */
export class Spring {
  value: number;
  velocity = 0;
  target: number;
  private config: SpringConfig;

  constructor(value: number, config: SpringConfig) {
    this.value = value;
    this.target = value;
    this.config = validate(config);
  }

  /** Whether the value sits exactly on the target and is not moving. */
  get atRest(): boolean {
    return this.value === this.target && this.velocity === 0;
  }

  /** Starts moving towards `target`, optionally with a different feel. */
  setTarget(target: number, config?: SpringConfig): void {
    this.target = target;
    if (config) {
      this.config = validate(config);
    }
  }

  /** Moves to `value` immediately, without animating. */
  jump(value: number): void {
    this.value = value;
    this.target = value;
    this.velocity = 0;
  }

  /**
   * Advances the simulation by `seconds` and returns whether the spring is
   * now at rest. Once close enough it snaps exactly onto the target.
   */
  step(seconds: number): boolean {
    if (this.atRest) {
      return true;
    }
    let remaining = Number.isFinite(seconds) ? Math.min(Math.max(seconds, 0), MAX_FRAME) : 0;
    const { stiffness, damping, mass } = this.config;

    while (remaining > 0) {
      const dt = Math.min(SUBSTEP, remaining);
      remaining -= dt;
      // Semi-implicit Euler: update velocity first, then position with it.
      const force = -stiffness * (this.value - this.target) - damping * this.velocity;
      this.velocity += (force / mass) * dt;
      this.value += this.velocity * dt;
    }

    const near = Math.abs(this.value - this.target) < REST_DISTANCE;
    if (near && Math.abs(this.velocity) < REST_SPEED) {
      this.jump(this.target);
    }
    return this.atRest;
  }
}

/** A spring's motion from 0 to 1, as a CSS easing, and how long it takes. */
export interface SpringEasing {
  /** A CSS `linear()` easing that traces the spring, overshoot included. */
  easing: string;
  /** Milliseconds until the spring has settled. */
  duration: number;
}

/**
 * The easing is simulated over this distance, so the rest thresholds of
 * {@link Spring} are tiny compared with the motion.
 */
const EASING_DISTANCE = 1000;

/** Closer than this to the end, and slower than {@link EASING_REST_SPEED}, counts as settled. */
const EASING_REST_DISTANCE = 1.5;
const EASING_REST_SPEED = 20;

/** Points in the `linear()` curve: enough to trace an overshoot smoothly. */
const EASING_POINTS = 60;

/** Longest easing produced, in seconds, for springs that barely settle. */
const EASING_LIMIT = 3;

/**
 * Turns a spring into a CSS easing, so CSS transitions and Web Animations
 * move with the same physics as {@link Spring} without a frame loop.
 */
export function springEasing(config: SpringConfig): SpringEasing {
  const spring = new Spring(0, config);
  spring.setTarget(EASING_DISTANCE);
  const samples = [0];
  let time = 0;
  while (time < EASING_LIMIT) {
    spring.step(SUBSTEP);
    time += SUBSTEP;
    samples.push(spring.value / EASING_DISTANCE);
    const left = Math.abs(spring.value - EASING_DISTANCE);
    if (left < EASING_REST_DISTANCE && Math.abs(spring.velocity) < EASING_REST_SPEED) {
      break;
    }
  }
  const points: number[] = [];
  for (let i = 0; i <= EASING_POINTS; i++) {
    const at = Math.round((i / EASING_POINTS) * (samples.length - 1));
    const value = i === EASING_POINTS ? 1 : (samples[at] ?? 1);
    points.push(Math.round(value * 10_000) / 10_000);
  }
  return { easing: `linear(${points.join(", ")})`, duration: Math.round(time * 1000) };
}
