import { element } from "./dom";
import type { Dropdown } from "./dropdown";
import type { MediaSession } from "./media";
import { PREVIEW_DELAY } from "./previews";
import { SeekBar } from "./seekBar";

/** The dropdown key of the song's panel. */
export const MEDIA_PANEL = "media";

/** Adds the song's album art, title and artist to `parent`. */
export function songHead(
  parent: HTMLElement,
  title: string,
  artist: string,
  artwork: string | null,
): HTMLElement {
  const head = element("div", "lyr-head", parent);
  const art = element("div", "lyr-art", head);
  if (artwork !== null) {
    const img = element("img", "", art);
    img.alt = "";
    img.src = artwork;
  }
  const names = element("div", "lyr-names", head);
  element("b", "", names).textContent = title;
  element("span", "", names).textContent = artist;
  return head;
}

/**
 * The song and its seek bar, in a dropdown under the song's capsule.
 *
 * It opens while the pointer rests on the capsule, like an app's previews,
 * so the capsule's buttons stay a click away. Songs whose player does not
 * say where it is have no panel, and keep the capsule's tooltip.
 */
export class MediaPanel {
  private readonly slot: HTMLElement;
  private readonly dropdown: Dropdown;
  private readonly seekBar: SeekBar;
  private session: MediaSession | null = null;
  private artwork: string | null = null;
  private hoverTimer: ReturnType<typeof setTimeout> | undefined;

  /**
   * @param slot the line's media slot.
   * @param onSeek called with where to play from, in milliseconds.
   */
  constructor(slot: HTMLElement, dropdown: Dropdown, onSeek: (positionMs: number) => void) {
    this.slot = slot;
    this.dropdown = dropdown;
    this.seekBar = new SeekBar(onSeek);
    slot.addEventListener("pointerenter", () => this.openSoon());
    slot.addEventListener("pointerleave", () => clearTimeout(this.hoverTimer));
  }

  /** Shows `session`, or closes the panel if there is nothing to show. */
  update(session: MediaSession | null, artwork: string | null): void {
    this.session = session;
    this.artwork = artwork;
    if (this.dropdown.key !== MEDIA_PANEL) {
      return;
    }
    if (session === null || session.timeline === null) {
      this.dropdown.close();
      return;
    }
    this.seekBar.setSession(session);
    this.dropdown.refresh(this.signature(), (el) => this.fill(el));
  }

  private openSoon(): void {
    clearTimeout(this.hoverTimer);
    this.hoverTimer = setTimeout(() => this.open(), PREVIEW_DELAY);
  }

  private open(): void {
    const { session, dropdown, slot } = this;
    if (session === null || session.timeline === null || !slot.matches(":hover")) {
      return;
    }
    if (dropdown.key !== null) {
      // The previews of the app the pointer came from are about to close.
      if (dropdown.onHover && dropdown.key !== MEDIA_PANEL) {
        this.openSoon();
      }
      return;
    }
    this.seekBar.setSession(session);
    dropdown.open(MEDIA_PANEL, slot, this.signature(), (el) => this.fill(el), {
      hover: true,
      onClose: () => this.seekBar.setSession(null),
    });
  }

  private fill(el: HTMLElement): void {
    const { session } = this;
    if (session !== null) {
      songHead(el, session.title || session.album, session.artist || session.album, this.artwork);
      this.seekBar.mount(el);
    }
  }

  /** What the panel's content depends on, apart from the position. */
  private signature(): string {
    const { session, artwork } = this;
    return JSON.stringify([session?.title, session?.artist, session?.album, artwork?.length]);
  }
}
