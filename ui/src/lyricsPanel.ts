import { button, element } from "./dom";
import type { Dropdown } from "./dropdown";
import { icon } from "./icons";
import type { LyricsPayload } from "./lyrics";
import type { MediaSession } from "./media";
import { songHead } from "./mediaPanel";
import { SeekBar } from "./seekBar";

/** The dropdown key of the lyrics panel. */
export const LYRICS_PANEL = "lyrics";

/** How long the panel leaves the list alone after the user scrolls it. */
const MANUAL_SCROLL_MS = 3000;

/** How many lines away from the one sung the lines stop fading further. */
const FADE_LINES = 4;

/** Distant lines have the default fade from CSS. Only these rows can
 * change when playback moves, even on a seek across a long song. */
export function affectedLines(previous: number, sung: number, count: number): Set<number> {
  const rows = new Set<number>();
  for (const center of [previous, sung]) {
    if (center < 0) continue;
    const start = Math.max(0, center - FADE_LINES + 1);
    const end = Math.min(count, center + FADE_LINES);
    for (let i = start; i < end; i++) {
      rows.add(i);
    }
  }
  return rows;
}

/** What the panel shows. */
export interface LyricsPanelState {
  payload: LyricsPayload;
  /** The song shown in the island. */
  session: MediaSession | null;
  /** The song's album art, as a data URL, or `null`. */
  artwork: string | null;
  pillHidden: boolean;
  /** The line sung, -1 before the first, or -2 for none. */
  sung: number;
}

export interface LyricsPanelOptions {
  dropdown: Dropdown;
  /** Plays the song from `positionMs`. */
  onSeek: (positionMs: number) => void;
  /** Hides or shows the lyrics beside the island. */
  onPill: (hidden: boolean) => void;
}

/**
 * All the lyrics of the song playing, in a dropdown under the song's
 * capsule or the lyrics beside the island, washed with the song's colour.
 *
 * The line sung is clear and full size; the others fade and soften the
 * further they are from it, and every change glides. The line sung stays in
 * the middle unless the user scrolls, which brings all the lines into
 * focus for a moment. A click on a line plays the song from there, if the
 * player allows it, and so does the seek bar over them.
 */
export class LyricsPanel {
  private readonly options: LyricsPanelOptions;
  private readonly seekBar: SeekBar;
  private state: LyricsPanelState | null = null;
  private list: HTMLElement | null = null;
  private lines: HTMLElement[] = [];
  private browseTimer = 0;

  constructor(options: LyricsPanelOptions) {
    this.options = options;
    this.seekBar = new SeekBar(options.onSeek);
  }

  /** Whether the panel is open. */
  get isOpen(): boolean {
    return this.options.dropdown.key === LYRICS_PANEL;
  }

  /** Opens the panel under `anchor`, or closes it if it is open. */
  toggle(anchor: HTMLElement, state: LyricsPanelState): void {
    if (this.isOpen) {
      this.options.dropdown.close();
      return;
    }
    this.state = state;
    this.seekBar.setSession(state.session);
    this.options.dropdown.open(LYRICS_PANEL, anchor, signature(state), (el) => this.fill(el), {
      onClose: () => {
        window.clearTimeout(this.browseTimer);
        this.seekBar.setSession(null);
        this.state = null;
        this.lines = [];
        this.list = null;
      },
    });
    this.follow(false);
  }

  /** Shows `state` if the panel is open. */
  update(state: LyricsPanelState): void {
    if (!this.isOpen) {
      return;
    }
    const before = this.state;
    this.state = state;
    if (before?.session !== state.session) {
      this.seekBar.setSession(state.session);
    }
    if (before === null || signature(before) !== signature(state)) {
      this.options.dropdown.refresh(signature(state), (el) => this.fill(el));
      this.follow(false);
    } else if (before.sung !== state.sung) {
      this.follow(true, before.sung);
    }
  }

  private fill(el: HTMLElement): void {
    const state = this.state;
    this.list = null;
    this.lines = [];
    window.clearTimeout(this.browseTimer);
    if (state === null) {
      return;
    }
    const { payload, session, artwork, pillHidden } = state;
    const ours =
      session !== null && payload.title === session.title && payload.artist === session.artist;
    const lyrics = ours ? payload.lyrics : null;

    const head = songHead(
      el,
      session?.title ?? payload.title,
      session?.artist ?? payload.artist,
      artwork,
    );
    if (lyrics?.kind === "synced") {
      const pill = button("lyr-pill", head);
      pill.innerHTML = icon("lyrics");
      pill.setAttribute("aria-pressed", String(!pillHidden));
      pill.setAttribute("aria-label", pillHidden ? "Show beside the island" : "Hide beside the island");
      pill.title = pillHidden ? "Show beside the island" : "Hide beside the island";
      pill.addEventListener("click", () => this.options.onPill(!pillHidden));
    }
    if (session !== null && session.timeline !== null) {
      this.seekBar.mount(el);
    }

    if (lyrics?.kind === "synced") {
      const canSeek = session?.controls.seek === true;
      const list = element("div", "lyr-lines synced", el);
      list.classList.toggle("can-seek", canSeek);
      // Scrolling by hand brings every line into focus for a moment, and
      // the list stays where it was put.
      const browse = (): void => {
        list.classList.add("browsing");
        window.clearTimeout(this.browseTimer);
        this.browseTimer = window.setTimeout(() => {
          list.classList.remove("browsing");
          this.follow(true);
        }, MANUAL_SCROLL_MS);
      };
      list.addEventListener("wheel", browse, { passive: true });
      list.addEventListener("pointerdown", (event) => {
        if (event.target === list) {
          browse();
        }
      });
      this.lines = lyrics.lines.map(({ atMs, text }) => {
        const line = button("lyr-line", list);
        line.textContent = text === "" ? "♪" : text;
        line.classList.toggle("rest", text === "");
        line.disabled = !canSeek;
        line.addEventListener("click", () => {
          window.clearTimeout(this.browseTimer);
          list.classList.remove("browsing");
          this.options.onSeek(atMs);
        });
        return line;
      });
      this.list = list;
    } else if (lyrics?.kind === "plain") {
      const list = element("div", "lyr-lines plain", el);
      for (const text of lyrics.text.split("\n")) {
        const line = element("div", text.trim() === "" ? "lyr-gap" : "lyr-line", list);
        line.textContent = text;
      }
    } else {
      element("div", "lyr-empty", el).textContent = emptyText(
        ours ? payload.status : "looking",
        lyrics,
      );
    }
  }

  /**
   * Marks how far each line is from the one sung, which sets how faded
   * and soft it is, and brings the line sung to the middle of the list.
   */
  private follow(smooth: boolean, previous = -1): void {
    const sung = this.state?.sung ?? -2;
    const from = Math.max(sung, 0);
    for (const i of affectedLines(previous, sung, this.lines.length)) {
      const line = this.lines[i];
      const away = sung < 0 ? FADE_LINES : Math.min(Math.abs(i - sung), FADE_LINES);
      line.style.setProperty("--away", String(away));
      line.classList.toggle("now", i === sung);
    }
    const list = this.list;
    const current = this.lines[from];
    if (list === null || current === undefined || list.classList.contains("browsing")) {
      return;
    }
    const top = current.offsetTop - (list.clientHeight - current.offsetHeight) / 2;
    list.scrollTo({ top: Math.max(0, top), behavior: smooth ? "smooth" : "auto" });
  }
}

function emptyText(status: LyricsPayload["status"], lyrics: LyricsPayload["lyrics"]): string {
  if (lyrics?.kind === "instrumental") {
    return "An instrumental: no words to sing.";
  }
  switch (status) {
    case "missing":
      return "No lyrics for this song yet.";
    case "failed":
      return "Could not reach lrclib.net just now.";
    case "off":
      return "Lyrics are turned off in the settings.";
    default:
      return "Looking for the lyrics…";
  }
}

/** What the panel's content depends on, apart from the line sung. */
function signature(state: LyricsPanelState): string {
  const { payload, session, artwork, pillHidden } = state;
  return JSON.stringify([
    payload.revision,
    session?.title,
    session?.artist,
    session?.controls.seek,
    session === null || session.timeline === null,
    artwork?.length,
    pillHidden,
  ]);
}
