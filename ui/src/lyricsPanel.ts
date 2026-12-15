import { button, element } from "./dom";
import type { Dropdown } from "./dropdown";
import type { LyricsPayload } from "./lyrics";
import type { MediaSession } from "./media";

/** The dropdown key of the lyrics panel. */
export const LYRICS_PANEL = "lyrics";

/** How much one press of Earlier or Later moves the lyrics. */
export const OFFSET_STEP_MS = 500;

/** How long the panel leaves the list alone after the user scrolls it. */
const MANUAL_SCROLL_MS = 4000;

/** What the panel shows. */
export interface LyricsPanelState {
  payload: LyricsPayload;
  /** The song shown in the island. */
  session: MediaSession | null;
  offsetMs: number;
  pillHidden: boolean;
  /** The line sung, -1 before the first, or -2 for none. */
  sung: number;
}

export interface LyricsPanelOptions {
  dropdown: Dropdown;
  /** Plays the song from `positionMs`. */
  onSeek: (positionMs: number) => void;
  /** Moves the lyrics of the song to `offsetMs`. */
  onOffset: (offsetMs: number) => void;
  /** Hides or shows the lyrics beside the island. */
  onPill: (hidden: boolean) => void;
}

/** The offset as the panel writes it, such as "+0.5 s" or "In time". */
export function offsetLabel(ms: number): string {
  if (ms === 0) {
    return "In time";
  }
  const seconds = (Math.abs(ms) / 1000).toFixed(1);
  return `${ms > 0 ? "+" : "−"}${seconds} s`;
}

/**
 * All the lyrics of the song playing, in a dropdown under the song's
 * capsule or the lyrics beside the island. The line being sung stands out
 * and stays in view; a click on a line plays the song from there, if the
 * player allows it. Earlier and Later move lyrics that run out of time.
 */
export class LyricsPanel {
  private readonly options: LyricsPanelOptions;
  private state: LyricsPanelState | null = null;
  private list: HTMLElement | null = null;
  private lines: HTMLElement[] = [];
  private scrolledAt = -Infinity;

  constructor(options: LyricsPanelOptions) {
    this.options = options;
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
    this.options.dropdown.open(LYRICS_PANEL, anchor, signature(state), (el) => this.fill(el));
    this.follow(false);
  }

  /** Shows `state` if the panel is open. */
  update(state: LyricsPanelState): void {
    if (!this.isOpen) {
      return;
    }
    const before = this.state;
    this.state = state;
    if (before === null || signature(before) !== signature(state)) {
      this.options.dropdown.refresh(signature(state), (el) => this.fill(el));
      this.follow(false);
    } else if (before.sung !== state.sung) {
      this.follow(true);
    }
  }

  private fill(el: HTMLElement): void {
    const state = this.state;
    this.list = null;
    this.lines = [];
    if (state === null) {
      return;
    }
    const { payload, session, offsetMs, pillHidden } = state;
    const head = element("div", "lyr-head", el);
    element("b", "", head).textContent = session?.title ?? payload.title;
    element("span", "", head).textContent = session?.artist ?? payload.artist;

    const ours =
      session !== null && payload.title === session.title && payload.artist === session.artist;
    const lyrics = ours ? payload.lyrics : null;
    if (lyrics?.kind === "synced") {
      const canSeek = session?.controls.seek === true;
      const list = element("div", "lyr-lines", el);
      list.classList.toggle("can-seek", canSeek);
      const touched = (): void => {
        this.scrolledAt = performance.now();
      };
      list.addEventListener("wheel", touched, { passive: true });
      list.addEventListener("pointerdown", touched);
      this.lines = lyrics.lines.map(({ atMs, text }) => {
        const line = button("lyr-line", list);
        line.textContent = text === "" ? "♪" : text;
        line.classList.toggle("rest", text === "");
        line.disabled = !canSeek;
        line.addEventListener("click", () => {
          this.scrolledAt = -Infinity;
          this.options.onSeek(Math.max(0, atMs + offsetMs));
        });
        return line;
      });
      this.list = list;

      const tools = element("div", "lyr-tools", el);
      const step = (label: string, by: number): void => {
        const press = button("lyr-step", tools);
        press.textContent = label;
        press.addEventListener("click", () => this.options.onOffset(offsetMs + by));
      };
      step("Earlier", -OFFSET_STEP_MS);
      const shown = element("span", "lyr-offset", tools);
      shown.textContent = offsetLabel(offsetMs);
      step("Later", OFFSET_STEP_MS);
      const pill = button("lyr-pill", tools);
      pill.textContent = "Beside the island";
      pill.setAttribute("aria-pressed", String(!pillHidden));
      pill.addEventListener("click", () => this.options.onPill(!pillHidden));
    } else if (lyrics?.kind === "plain") {
      const list = element("div", "lyr-lines plain", el);
      for (const text of lyrics.text.split("\n")) {
        const line = element("div", text.trim() === "" ? "lyr-gap" : "lyr-line", list);
        line.textContent = text;
      }
      element("div", "lyr-note", el).textContent = "These lyrics are not timed.";
    } else {
      element("div", "empty", el).textContent = emptyText(ours ? payload.status : "looking", lyrics);
    }
    element("div", "lyr-src", el).textContent = "Lyrics from lrclib.net";
  }

  /** Marks the line sung, and brings it to the middle of the list. */
  private follow(smooth: boolean): void {
    const sung = this.state?.sung ?? -2;
    this.lines.forEach((line, i) => {
      line.classList.toggle("now", i === sung);
      line.classList.toggle("past", i < sung);
    });
    const list = this.list;
    const current = this.lines[sung];
    if (list === null || current === undefined) {
      return;
    }
    if (performance.now() - this.scrolledAt < MANUAL_SCROLL_MS) {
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
  const { payload, session, offsetMs, pillHidden } = state;
  return JSON.stringify([
    payload.revision,
    session?.title,
    session?.artist,
    session?.controls.seek,
    offsetMs,
    pillHidden,
  ]);
}
