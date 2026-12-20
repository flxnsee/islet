import { animate, morph, pop } from "./motion";

/**
 * Short popups in the line, such as "Charging" or the volume: a tinted
 * capsule that springs in next to the clock and leaves after a while.
 * One shows at a time; a new one crossfades over the last.
 *
 * Showing the same content again, such as the next volume step, only
 * updates it in place and restarts the timer, so holding a key keeps the
 * popup up without it bouncing.
 */
export class PopupSlot {
  private readonly slot: HTMLElement;
  private readonly onClick: (kind: string) => void;
  private readonly onChange: () => void;
  private current: string | null = null;
  private content: HTMLElement | null = null;
  private cap: HTMLElement | null = null;
  private count = 0;
  private timer: ReturnType<typeof setTimeout> | undefined;
  /** How much longer or shorter than asked for popups stay. */
  stay = 1;

  /**
   * @param slot the line's popup slot.
   * @param onClick called with the popup's kind when it is clicked; the
   *   popup then closes.
   * @param onChange called when a popup opens or closes.
   */
  constructor(slot: HTMLElement, onClick: (kind: string) => void, onChange: () => void = () => {}) {
    this.slot = slot;
    this.onClick = onClick;
    this.onChange = onChange;
    slot.addEventListener("click", (event) => {
      const kind = this.current;
      if (kind !== null && event.target instanceof Element && event.target.closest(".cap")) {
        this.onClick(kind);
        this.dismiss();
      }
    });
  }

  /** Which popup is showing, if any. */
  get kind(): string | null {
    return this.current;
  }

  /** Shows `content` tinted `tint` for `durationMs`, replacing any popup. */
  show(kind: string, content: HTMLElement, tint: string, durationMs: number): void {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.dismiss(), durationMs * this.stay);
    const cap = this.cap;
    if (cap !== null && kind === this.current && content === this.content) {
      if (cap.dataset.tint !== tint) {
        cap.dataset.tint = tint;
      }
      // A gentle nudge says the popup heard the change.
      animate(cap, [{ transform: "scale(1.04)" }, { transform: "none" }], pop());
      return;
    }
    this.current = kind;
    this.content = content;
    const next = document.createElement("div");
    next.className = "cap pop";
    next.dataset.tint = tint;
    next.setAttribute("role", "status");
    next.append(content);
    this.cap = next;
    this.count += 1;
    morph(this.slot, `${kind}#${this.count}`, next);
    this.onChange();
  }

  /** Closes the popup now. */
  dismiss(): void {
    clearTimeout(this.timer);
    this.timer = undefined;
    this.current = null;
    this.content = null;
    this.cap = null;
    morph(this.slot, "", null);
    this.onChange();
  }
}
