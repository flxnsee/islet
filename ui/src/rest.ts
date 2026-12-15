/**
 * Rest. A looping animation, such as the spinning cover and the bars while
 * music plays, makes WebView2 draw every frame, about a quarter of a CPU
 * core. Loops move while someone is looking at the island and for a moment
 * after something on it changes, and otherwise rest where they are.
 */

/** How long loops keep moving after something changes, in milliseconds. */
export const LIVELY = 6_000;

/** When loops should move, without the page: testable on its own. */
export class Liveliness {
  private hovered = false;
  private awakeUntil = Number.NEGATIVE_INFINITY;

  /** The pointer came onto the island, or left it at `now`. */
  hover(hovered: boolean, now: number): void {
    if (this.hovered && !hovered) {
      // Leaving gives the loops a moment, as a change does.
      this.wake(now);
    }
    this.hovered = hovered;
  }

  /** Something changed at `now`: move for {@link LIVELY}. */
  wake(now: number): void {
    this.awakeUntil = Math.max(this.awakeUntil, now + LIVELY);
  }

  /** Whether loops move at `now`. `held` says whether a panel or popup is open. */
  moving(held: boolean, now: number): boolean {
    return held || this.hovered || now < this.awakeUntil;
  }

  /**
   * How long until loops may rest, if only time keeps them moving: `null`
   * while the pointer is on the island, or once they rest already.
   */
  untilRest(now: number): number | null {
    if (this.hovered || now >= this.awakeUntil) {
      return null;
    }
    return this.awakeUntil - now;
  }
}

/**
 * Puts `resting` on `host` while loops should rest. `held` says whether a
 * panel or popup is open; call {@link Rest.wake} when it changes, and when
 * anything else on the island does.
 */
export class Rest {
  private readonly host: HTMLElement;
  private readonly held: () => boolean;
  private readonly state = new Liveliness();
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor(host: HTMLElement, held: () => boolean) {
    this.host = host;
    this.held = held;
    // The window only gets the pointer inside its hit area, so any pointer
    // over the page is on the island, and leaving the page leaves it.
    document.addEventListener("pointerover", () => this.hover(true));
    document.documentElement.addEventListener("pointerleave", () => this.hover(false));
    this.wake();
  }

  /** Something changed on the island: let the loops move for a moment. */
  wake(): void {
    this.state.wake(performance.now());
    this.refresh();
  }

  private hover(hovered: boolean): void {
    this.state.hover(hovered, performance.now());
    this.refresh();
  }

  private refresh(): void {
    const now = performance.now();
    this.host.classList.toggle("resting", !this.state.moving(this.held(), now));
    clearTimeout(this.timer);
    const wait = this.state.untilRest(now);
    if (wait !== null) {
      this.timer = setTimeout(() => this.refresh(), wait);
    }
  }
}
