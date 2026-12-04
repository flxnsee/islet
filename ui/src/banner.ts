import type { PillState } from "./pill";

/** The part of `Pill` a banner drives. */
export interface BannerPill {
  readonly state: PillState;
  setState(state: PillState): void;
}

/**
 * A short-lived popup, such as "Charging", shown in the pill's banner shape.
 *
 * It remembers the shape the pill had before and returns to it when the
 * banner times out or is dismissed. `kind` is written to the pill element as
 * `data-banner`, so CSS shows the matching activity.
 */
export class Banner {
  private readonly pill: BannerPill;
  private readonly el: { dataset: DOMStringMap };
  private timer: ReturnType<typeof setTimeout> | undefined;
  private resume: PillState = "collapsed";

  constructor(pill: BannerPill, el: { dataset: DOMStringMap }) {
    this.pill = pill;
    this.el = el;
  }

  get active(): boolean {
    return this.timer !== undefined;
  }

  /** Which banner is showing, if any. */
  get kind(): string | undefined {
    return this.active ? this.el.dataset.banner : undefined;
  }

  /** Shows the `kind` banner for `durationMs`, replacing any banner showing. */
  show(kind: string, durationMs: number): void {
    if (this.timer === undefined) {
      this.resume = this.pill.state;
    } else {
      clearTimeout(this.timer);
    }
    this.el.dataset.banner = kind;
    this.pill.setState("banner");
    this.timer = setTimeout(() => this.dismiss(), durationMs);
  }

  /**
   * Changes the shape the pill returns to after the banner, for example when
   * the activity it was showing ended meanwhile. Does nothing if no banner is up.
   */
  resumeTo(state: PillState): void {
    if (this.active) {
      this.resume = state;
    }
  }

  /** Hides the banner now and restores the previous shape. */
  dismiss(): void {
    if (this.timer === undefined) {
      return;
    }
    clearTimeout(this.timer);
    this.timer = undefined;
    delete this.el.dataset.banner;
    this.pill.setState(this.resume);
  }
}
