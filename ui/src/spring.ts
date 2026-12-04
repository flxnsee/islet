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
