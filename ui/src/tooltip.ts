import { atBottom } from "./hitArea";
import { reducedMotion } from "./motion";

/** How long the pointer rests on an item before its tooltip shows. */
const SHOW_DELAY = 450;

/** Gaps between icons shorter than this do not make the bubble blink. */
const HIDE_DELAY = 140;

/** Space between the line and the bubble. */
const GAP = 8;

/** A box in CSS pixels relative to the viewport. */
export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** The smallest box that holds both `a` and `b`. */
export function unionBox(a: Box, b: Box): Box {
  const x = Math.min(a.x, b.x);
  const y = Math.min(a.y, b.y);
  return {
    x,
    y,
    width: Math.max(a.x + a.width, b.x + b.width) - x,
    height: Math.max(a.y + a.height, b.y + b.height) - y,
  };
}

/**
 * One tooltip bubble for everything in the line marked `data-tip`. The
 * first one shows after a short rest; moving on to the next item glides
 * the bubble over instead of fading it out and in.
 */
export class Tooltip {
  private readonly area: HTMLElement;
  private readonly tip: HTMLElement;
  private readonly onChange: () => void;
  private readonly blocked: () => boolean;
  private target: HTMLElement | null = null;
  private showing = false;
  /** Where the bubble rests once it stops moving. */
  private to: Box | null = null;
  /** Where a glide started, while the bubble is on its way to `to`. */
  private from: Box | null = null;
  private showTimer: ReturnType<typeof setTimeout> | undefined;
  private hideTimer: ReturnType<typeof setTimeout> | undefined;

  /**
   * @param area the element whose items have tooltips.
   * @param tip the bubble element.
   * @param onChange called when the bubble shows, moves or hides.
   */
  constructor(area: HTMLElement, tip: HTMLElement, onChange: () => void, blocked = () => false) {
    this.blocked = blocked;
    this.area = area;
    this.tip = tip;
    this.onChange = onChange;
    area.addEventListener("pointerover", (event) => this.over(event));
    area.addEventListener("pointerleave", () => this.hide());
    area.addEventListener("pointerdown", () => this.hide());
    // Once a glide ends, the bubble's area shrinks to where it rests.
    const settle = (event: TransitionEvent): void => {
      if (event.propertyName === "transform" && this.from !== null) {
        this.from = null;
        this.onChange();
      }
    };
    tip.addEventListener("transitionend", settle);
    tip.addEventListener("transitioncancel", settle);
  }

  /** Whether the bubble is on screen. */
  get visible(): boolean {
    return this.showing;
  }

  /**
   * The space the bubble takes: where it rests, plus where it glides from
   * while it moves, so the window shows all of it on the way. The bubble
   * is placed with a transition, so its bounding rect is only where it
   * happens to be right now.
   */
  get bounds(): Box | null {
    if (!this.showing || this.to === null) {
      return null;
    }
    return this.from === null ? this.to : unionBox(this.from, this.to);
  }

  hide(): void {
    clearTimeout(this.showTimer);
    clearTimeout(this.hideTimer);
    this.target = null;
    if (!this.showing) {
      return;
    }
    this.showing = false;
    this.to = null;
    this.from = null;
    this.tip.classList.remove("on");
    this.onChange();
  }

  /** Updates the text when the item under the pointer changed its tooltip. */
  refresh(): void {
    const target = this.target;
    if (!this.showing || target === null) {
      return;
    }
    if (!target.isConnected || target.dataset.tip === undefined || target.closest(".open") !== null) {
      this.hide();
    } else if (this.tip.textContent !== target.dataset.tip) {
      this.show(target, true);
    }
  }

  private over(event: PointerEvent): void {
    const target =
      event.target instanceof Element ? event.target.closest<HTMLElement>("[data-tip]") : null;
    if (target === null || !this.area.contains(target) || target.closest(".leaving") !== null) {
      clearTimeout(this.showTimer);
      clearTimeout(this.hideTimer);
      this.target = null;
      this.hideTimer = setTimeout(() => this.hide(), HIDE_DELAY);
      return;
    }
    if (target === this.target) {
      return;
    }
    this.target = target;
    clearTimeout(this.hideTimer);
    clearTimeout(this.showTimer);
    if (this.showing) {
      this.show(target, true);
    } else {
      this.showTimer = setTimeout(() => this.show(target, false), SHOW_DELAY);
    }
  }

  private show(target: HTMLElement, glide: boolean): void {
    const text = target.dataset.tip ?? "";
    // An item with its dropdown open already shows what the tip would say.
    if (this.blocked() || text === "" || target.closest(".open") !== null) {
      this.hide();
      return;
    }
    // Where the bubble is before its text and place change: a glide starts
    // there, even from halfway through another one.
    const before = this.tip.getBoundingClientRect();
    this.tip.textContent = text;
    const rect = target.getBoundingClientRect();
    const line = this.area.getBoundingClientRect();
    const width = this.tip.offsetWidth;
    const x = Math.round(
      Math.min(Math.max(rect.left + rect.width / 2 - width / 2, 4), innerWidth - width - 4),
    );
    const y = Math.round(atBottom() ? line.top - GAP - this.tip.offsetHeight : line.bottom + GAP);
    // The first bubble appears in place; later ones glide there.
    this.tip.style.transition = glide ? "" : "opacity 0.16s ease";
    this.tip.style.transform = `translate(${x}px, ${y}px)`;
    this.tip.classList.add("on");
    // With reduced motion it is there at once, and no transition ends.
    const glides = glide && this.showing && !reducedMotion();
    const moves = glides && (Math.abs(before.x - x) > 0.5 || Math.abs(before.y - y) > 0.5);
    this.from = moves ? { x: before.x, y: before.y, width: before.width, height: before.height } : null;
    this.to = { x, y, width, height: this.tip.offsetHeight };
    this.showing = true;
    this.onChange();
  }
}
