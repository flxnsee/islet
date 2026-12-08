import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/**
 * Auto-hide. While the window in front reaches under the island, such as
 * a maximized browser with its tabs at the top edge, the line slides up
 * and leaves a sliver at the top of the screen. Pushing the pointer up
 * onto the sliver brings it back, and it slides away again a moment after
 * the pointer leaves. Other windows are never moved.
 */

/** Whether the window in front covers the island, as Rust sends it. */
export interface CoverPayload {
  revision: number;
  covered: boolean;
}

export interface CoverStatus {
  covered: boolean;
  revision: number;
}

export const NOT_COVERED: CoverStatus = { covered: false, revision: 0 };

/** How long the pointer rests on the sliver before the island comes out. */
export const PEEK_DELAY = 120;

/** How long the island stays out after the pointer leaves it. */
export const TUCK_DELAY = 600;

/** How much of the tucked line's hit area reaches below what shows of it. */
const SLIVER_GRACE = 3;

/** Merges a payload into `state`; older revisions are ignored. */
export function applyCoverPayload(state: CoverStatus, payload: CoverPayload): CoverStatus {
  if (payload.revision <= state.revision || payload.covered === state.covered) {
    return payload.revision > state.revision ? { ...state, revision: payload.revision } : state;
  }
  return { covered: payload.covered, revision: payload.revision };
}

/**
 * Whether the line should be tucked away: a window covers it, the pointer
 * is elsewhere, and nothing it shows is open (a dropdown, a popup or the
 * launcher keeps it out).
 */
export function shouldTuck(covered: boolean, hovered: boolean, held: boolean): boolean {
  return covered && !hovered && !held;
}

/**
 * How tall the line's hit area is while a window covers the island. It
 * starts at the top edge, so the pointer can move from the sliver into the
 * line without leaving the island, and ends at the line's moving bottom
 * edge: just below the sliver when tucked, under the shadow when out.
 */
export function coveredHitHeight(lineBottom: number, tucked: boolean, shadow: number): number {
  return Math.max(0, lineBottom) + (tucked ? SLIVER_GRACE : shadow);
}

/** Calls `onChange` with whether the window in front covers the island. */
export async function watchCover(onChange: (covered: boolean) => void): Promise<void> {
  if (!isTauri()) {
    return;
  }
  let status = NOT_COVERED;
  const apply = (payload: CoverPayload): void => {
    const next = applyCoverPayload(status, payload);
    const changed = next.covered !== status.covered;
    status = next;
    if (changed) {
      onChange(status.covered);
    }
  };

  // Listen first so no change between the two calls is lost.
  await listen<CoverPayload>("island-covered", (event) => apply(event.payload));
  apply(await invoke<CoverPayload>("cover_state"));
}

/**
 * Slides `host` up out of the way and back. `held` says whether something
 * open keeps the island out; call {@link Tuck.refresh} when that changes.
 * `onChange` runs whenever the line starts to slide, so the hit area can
 * follow it.
 */
export class Tuck {
  private readonly host: HTMLElement;
  private readonly held: () => boolean;
  private readonly onChange: () => void;
  private isCovered = false;
  private hovered = false;
  private isTucked = false;
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor(host: HTMLElement, held: () => boolean, onChange: () => void) {
    this.host = host;
    this.held = held;
    this.onChange = onChange;
    // The window only gets the pointer inside its hit area, so any pointer
    // over the page is on the island, and leaving the page leaves it.
    document.addEventListener("pointerover", () => this.setHovered(true));
    document.documentElement.addEventListener("pointerleave", () => this.setHovered(false));
  }

  /** Whether a window in front reaches under the island. */
  get covered(): boolean {
    return this.isCovered;
  }

  /** Whether the line is tucked away, or on its way there. */
  get tucked(): boolean {
    return this.isTucked;
  }

  setCovered(covered: boolean): void {
    if (covered === this.isCovered) {
      return;
    }
    this.isCovered = covered;
    // A window just came under the island, or left it: follow at once.
    this.apply();
  }

  /** Looks again now, after something open closed or opened. */
  refresh(): void {
    this.apply();
  }

  private setHovered(hovered: boolean): void {
    if (hovered === this.hovered) {
      return;
    }
    this.hovered = hovered;
    clearTimeout(this.timer);
    // Resting on the sliver a moment brings the island out, so a quick
    // trip to a browser tab under it does not. Leaving gives a moment to
    // come back before it slides away.
    this.timer = setTimeout(() => this.apply(), hovered ? PEEK_DELAY : TUCK_DELAY);
  }

  private apply(): void {
    clearTimeout(this.timer);
    this.timer = undefined;
    const next = shouldTuck(this.isCovered, this.hovered, this.held());
    if (next === this.isTucked) {
      return;
    }
    this.isTucked = next;
    this.host.classList.toggle("tucked", next);
    this.onChange();
  }
}
