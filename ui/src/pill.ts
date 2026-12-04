import { COLLAPSE, EXPAND, Spring } from "./spring";

/** Size and corner radius of the pill, in CSS pixels. */
export interface PillShape {
  width: number;
  height: number;
  radius: number;
}

/**
 * `banner` is a wide, short shape for brief popups such as "Charging",
 * shown in place of the current activity.
 */
export type PillState = "collapsed" | "expanded" | "banner";

const FALLBACK: Record<PillState, PillShape> = {
  collapsed: { width: 126, height: 36, radius: 18 },
  expanded: { width: 340, height: 80, radius: 32 },
  banner: { width: 260, height: 36, radius: 18 },
};

/** Prefix of each state's CSS custom properties. */
const PREFIX: Record<PillState, string> = {
  collapsed: "--pill",
  expanded: "--pill-expanded",
  banner: "--pill-banner",
};

/** Assumed length of the first frame, which has no previous timestamp. */
const FIRST_FRAME = 1 / 60;

function readLength(style: CSSStyleDeclaration, name: string, fallback: number): number {
  const value = Number.parseFloat(style.getPropertyValue(name));
  return Number.isFinite(value) && value >= 0 ? value : fallback;
}

/**
 * Reads the pill shape for `state` from CSS custom properties on `:root`,
 * so themes can resize the pill without touching code.
 */
export function readShape(state: PillState): PillShape {
  const style = getComputedStyle(document.documentElement);
  const prefix = PREFIX[state];
  const fallback = FALLBACK[state];
  return {
    width: readLength(style, `${prefix}-width`, fallback.width),
    height: readLength(style, `${prefix}-height`, fallback.height),
    radius: readLength(style, `${prefix}-radius`, fallback.radius),
  };
}

/**
 * Drives the pill between collapsed and expanded with spring physics.
 *
 * The animation loop only runs while a spring is moving, so an idle pill
 * costs no frames.
 */
export class Pill {
  private readonly el: HTMLElement;
  private readonly onFrame: () => void;
  private readonly reducedMotion: MediaQueryList;
  private readonly width: Spring;
  private readonly height: Spring;
  private readonly radius: Spring;
  private frame = 0;
  private lastTime: number | null = null;
  private current: PillState = "collapsed";

  /**
   * @param el the pill element; its size is written as inline styles.
   * @param onFrame called after every frame that changed the pill.
   */
  constructor(el: HTMLElement, onFrame: () => void = () => {}) {
    this.el = el;
    this.onFrame = onFrame;
    this.reducedMotion = matchMedia("(prefers-reduced-motion: reduce)");
    const shape = readShape("collapsed");
    this.width = new Spring(shape.width, COLLAPSE);
    this.height = new Spring(shape.height, COLLAPSE);
    this.radius = new Spring(shape.radius, COLLAPSE);
    this.el.dataset.state = this.current;
    this.render();
  }

  get state(): PillState {
    return this.current;
  }

  /** Animates to `state`. Calling it mid-animation retargets smoothly. */
  setState(state: PillState): void {
    if (state === this.current) {
      return;
    }
    this.current = state;
    this.el.dataset.state = state;

    const shape = readShape(state);
    const config = state === "collapsed" ? COLLAPSE : EXPAND;
    const springs: [Spring, number][] = [
      [this.width, shape.width],
      [this.height, shape.height],
      [this.radius, shape.radius],
    ];

    if (this.reducedMotion.matches) {
      for (const [spring, target] of springs) {
        spring.jump(target);
      }
      this.stop();
      this.render();
      return;
    }

    for (const [spring, target] of springs) {
      spring.setTarget(target, config);
    }
    this.start();
  }

  /** Switches between collapsed and expanded; the banner counts as collapsed. */
  toggle(): void {
    this.setState(this.current === "expanded" ? "collapsed" : "expanded");
  }

  private start(): void {
    if (this.frame === 0) {
      this.lastTime = null;
      this.frame = requestAnimationFrame(this.tick);
    }
  }

  private stop(): void {
    if (this.frame !== 0) {
      cancelAnimationFrame(this.frame);
      this.frame = 0;
    }
  }

  private readonly tick = (now: number): void => {
    const dt = this.lastTime === null ? FIRST_FRAME : (now - this.lastTime) / 1000;
    this.lastTime = now;

    // Step every spring; `&&` would skip the rest once one is still moving.
    const done = [this.width, this.height, this.radius]
      .map((spring) => spring.step(dt))
      .every(Boolean);
    this.render();

    this.frame = done ? 0 : requestAnimationFrame(this.tick);
  };

  private render(): void {
    const style = this.el.style;
    style.width = `${Math.max(this.width.value, 0)}px`;
    style.height = `${Math.max(this.height.value, 0)}px`;
    style.borderRadius = `${Math.max(this.radius.value, 0)}px`;
    this.onFrame();
  }
}
