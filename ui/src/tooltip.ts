/** How long the pointer rests on an item before its tooltip shows. */
const SHOW_DELAY = 450;

/** Gaps between icons shorter than this do not make the bubble blink. */
const HIDE_DELAY = 140;

/** Space between the line and the bubble. */
const GAP = 8;

/**
 * One tooltip bubble for everything in the line marked `data-tip`. The
 * first one shows after a short rest; moving on to the next item glides
 * the bubble over instead of fading it out and in.
 */
export class Tooltip {
  private readonly area: HTMLElement;
  private readonly tip: HTMLElement;
  private readonly onChange: () => void;
  private target: HTMLElement | null = null;
  private showing = false;
  private showTimer: ReturnType<typeof setTimeout> | undefined;
  private hideTimer: ReturnType<typeof setTimeout> | undefined;

  /**
   * @param area the element whose items have tooltips.
   * @param tip the bubble element.
   * @param onChange called when the bubble shows, moves or hides.
   */
  constructor(area: HTMLElement, tip: HTMLElement, onChange: () => void) {
    this.area = area;
    this.tip = tip;
    this.onChange = onChange;
    area.addEventListener("pointerover", (event) => this.over(event));
    area.addEventListener("pointerleave", () => this.hide());
    area.addEventListener("pointerdown", () => this.hide());
  }

  /** Whether the bubble is on screen. */
  get visible(): boolean {
    return this.showing;
  }

  /** The bubble element. */
  get element(): HTMLElement {
    return this.tip;
  }

  hide(): void {
    clearTimeout(this.showTimer);
    clearTimeout(this.hideTimer);
    this.target = null;
    if (!this.showing) {
      return;
    }
    this.showing = false;
    this.tip.classList.remove("on");
    this.onChange();
  }

  /** Updates the text when the item under the pointer changed its tooltip. */
  refresh(): void {
    const target = this.target;
    if (!this.showing || target === null) {
      return;
    }
    if (!target.isConnected || target.dataset.tip === undefined || target.classList.contains("open")) {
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
    if (text === "" || target.classList.contains("open")) {
      this.hide();
      return;
    }
    this.tip.textContent = text;
    const rect = target.getBoundingClientRect();
    const line = this.area.getBoundingClientRect();
    const width = this.tip.offsetWidth;
    const x = Math.round(
      Math.min(Math.max(rect.left + rect.width / 2 - width / 2, 4), innerWidth - width - 4),
    );
    const y = Math.round(line.bottom + GAP);
    // The first bubble appears in place; later ones glide there.
    this.tip.style.transition = glide ? "" : "opacity 0.16s ease";
    this.tip.style.transform = `translate(${x}px, ${y}px)`;
    this.tip.classList.add("on");
    this.showing = true;
    this.onChange();
  }
}
