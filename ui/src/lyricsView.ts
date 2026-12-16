import { type LyricLine, lineAt } from "./lyrics";
import { type MediaSession, type MediaTimeline, positionAt } from "./media";
import { animate, kick } from "./motion";

/** Room between the island and the lyrics. */
const GAP = 8;
/** Room between the lyrics and the end of the window. */
const EDGE = 12;
/** The widest the lyrics get, and the narrowest worth showing. */
const MAX_WIDTH = 360;
const MIN_WIDTH = 120;
/** Padding on each side of the line of text. */
const PAD = 16;
/** Shown before the first line and in gaps, such as a solo. */
const REST = "♪";
/**
 * Lines are shown this much early: the eye needs a moment to read, and the
 * line slides in over a few frames.
 */
const LEAD_MS = 150;
/** How long the pill takes to fade, before it is put away. */
const GONE_MS = 260;
/** A long line rests this long before it scrolls, and again at its end. */
const SCROLL_REST_MS = 500;

/** All timer and animation lengths are wall time, even when the player
 * runs at another speed. A line past the end can never be reached. */
export function lineTiming(lines: LyricLine[], position: number, timeline: MediaTimeline) {
  const speed = timeline.rateMilli / 1000;
  const at = Math.min(position + LEAD_MS * speed, timeline.durationMs);
  const index = lineAt(lines, at);
  const next = lines[index + 1];
  const delay = next !== undefined && next.atMs <= timeline.durationMs
    ? (next.atMs - at) / speed
    : null;
  return {
    index,
    delay,
    scrollMs: delay ?? Math.max(0, timeline.durationMs - position) / speed,
  };
}

/**
 * The lyrics beside the island: a small pill of its own that shows the line
 * being sung. It sits to the right of the line, or to its left while the
 * island is at the right edge, and follows the line as it grows.
 *
 * It follows the song while it has timed lyrics, and tells `onLine` which
 * line is sung, for the lyrics panel. The pill shows while the song plays
 * and the user has not hidden it. A timer wakes it for each next line;
 * nothing runs between lines, and nothing at all while the song is paused.
 */
export class LyricsView {
  private readonly pill: HTMLElement;
  private readonly line: HTMLElement;
  private readonly onLayout: () => void;
  private readonly onLine: (index: number) => void;
  private lines: LyricLine[] | null = null;
  private session: MediaSession | null = null;
  private hiddenByUser: boolean;
  /** The line sung, -1 before the first, or -2 for no lyrics. */
  private sung = -2;
  /** The line the pill shows, or -1 for the rest mark. */
  private index = -2;
  private text: HTMLElement | null = null;
  private timer = 0;
  /** Puts the pill away once it has faded. */
  private goneTimer = 0;
  /** Whether it is on screen or on its way off. */
  private present = false;
  private showing = false;
  /** Whether a song with lyrics plays and the user wants them. */
  private wanted = false;

  /**
   * @param pill the element the lyrics are drawn in, beside `line`.
   * @param line the island's line.
   * @param onLayout called when the lyrics appear, go or change size, so
   *   the window can draw them.
   * @param onLine called with the index of the line sung when it changes,
   *   -1 before the first, or -2 when there are no lyrics to follow.
   * @param onClick called when the pill is clicked.
   */
  constructor(
    pill: HTMLElement,
    line: HTMLElement,
    onLayout: () => void,
    onLine: (index: number) => void = () => {},
    onClick: () => void = () => {},
  ) {
    this.pill = pill;
    this.line = line;
    this.onLayout = onLayout;
    this.onLine = onLine;
    pill.addEventListener("click", onClick);
    this.hiddenByUser = localStorage.getItem(HIDDEN_KEY) === "1";
    // The window can change size too, which moves the line.
    window.addEventListener("resize", () => this.place());
  }

  /** Whether lyrics are there to show, hidden or not. */
  get available(): boolean {
    return this.lines !== null && this.session !== null;
  }

  /** Whether the user hid them with the button in the song's capsule. */
  get hidden(): boolean {
    return this.hiddenByUser;
  }

  /** The lyrics' box, while they are on screen, for the window to draw. */
  get bounds(): HTMLElement | null {
    return this.present ? this.pill : null;
  }

  /** The timed lines of the song playing, or `null` for none. */
  setLines(lines: LyricLine[] | null): void {
    if (lines === this.lines) {
      return;
    }
    this.lines = lines;
    this.index = -2;
    this.sync();
  }

  /** The song playing, with where it is. */
  setSession(session: MediaSession | null): void {
    if (session?.timeline?.rateMilli !== this.session?.timeline?.rateMilli) {
      this.index = -2;
    }
    this.session = session;
    this.sync();
  }

  /** The line sung, -1 before the first, or -2 for no lyrics. */
  get lineSung(): number {
    return this.sung;
  }

  /** Hides or shows them, and remembers it. */
  setHidden(hidden: boolean): void {
    this.hiddenByUser = hidden;
    localStorage.setItem(HIDDEN_KEY, hidden ? "1" : "0");
    this.sync();
  }

  /**
   * Keeps them beside the line, and brings them back or puts them away as
   * room beside it comes and goes. Called whenever the line moves.
   */
  place(): void {
    if (!this.wanted && !this.present) {
      return;
    }
    const room = this.room();
    const fits = room >= MIN_WIDTH;
    if (this.wanted && fits !== this.showing) {
      this.sync();
      return;
    }
    if (!this.present) {
      return;
    }
    const lineLeft = this.line.offsetLeft;
    const lineRight = lineLeft + this.line.offsetWidth;
    const atRight = document.documentElement.dataset.place === "right";
    const width = Math.min(this.pill.offsetWidth, room);
    const left = atRight ? lineLeft - GAP - width : lineRight + GAP;
    this.pill.style.left = `${left}px`;
    this.pill.style.maxWidth = `${Math.max(0, Math.min(MAX_WIDTH, room))}px`;
    this.pill.classList.toggle("at-left", atRight);
  }

  /** Room beside the line, as `place` works it out. */
  private room(): number {
    const lineLeft = this.line.offsetLeft;
    const lineRight = lineLeft + this.line.offsetWidth;
    return document.documentElement.dataset.place === "right"
      ? lineLeft - GAP - EDGE
      : window.innerWidth - lineRight - GAP - EDGE;
  }

  /** Brings the pill to where the song is, and sets a timer for the next line. */
  private sync(): void {
    window.clearTimeout(this.timer);
    this.timer = 0;
    const { lines, session } = this;
    const playing = session?.status === "playing";
    const position = session === null ? null : positionAt(session);
    if (lines === null || position === null || !session?.timeline) {
      this.wanted = false;
      this.setShowing(false);
      this.tell(-2);
      return;
    }

    const { index, delay, scrollMs } = lineTiming(lines, position, session.timeline);
    this.tell(index);
    const text = lines[index]?.text ?? "";
    // Hidden or without room beside the line, the lines go on being
    // followed, for the panel and for when the pill comes back.
    this.wanted = playing && !this.hiddenByUser;
    const fits = this.wanted && this.room() >= MIN_WIDTH;
    this.setShowing(fits);
    if (fits && index !== this.index) {
      this.index = index;
      this.showText(text === "" ? REST : text, scrollMs);
    }
    if (playing && delay !== null) {
      // A little late rather than early, so the line has surely started.
      this.timer = window.setTimeout(() => this.sync(), Math.min(delay + 20, 2_147_483_647));
    }
  }

  private tell(index: number): void {
    if (index !== this.sung) {
      this.sung = index;
      this.onLine(index);
    }
  }

  private setShowing(showing: boolean): void {
    if (showing === this.showing) {
      return;
    }
    this.showing = showing;
    window.clearTimeout(this.goneTimer);
    if (showing) {
      this.present = true;
      this.pill.hidden = false;
      this.place();
      // The pill starts where it was hidden, then buds out of the line.
      void this.pill.offsetWidth;
      this.pill.classList.add("shown");
    } else {
      this.index = -2;
      this.pill.classList.remove("shown");
      // A timer rather than transitionend, which never comes when motion
      // is reduced, so the pill surely stops catching the mouse.
      this.goneTimer = window.setTimeout(() => {
        this.present = false;
        this.pill.hidden = true;
        this.pill.replaceChildren();
        this.text = null;
        this.onLayout();
      }, GONE_MS);
    }
    this.onLayout();
    kick(600);
  }

  /** Slides `text` in for the line before it, and scrolls it if it is long. */
  private showText(text: string, forMs: number): void {
    const old = this.text;
    const next = document.createElement("span");
    next.className = "lyric-text";
    next.textContent = text;
    this.pill.append(next);
    this.text = next;

    // The pill springs to the new line's width, as far as there is room.
    const natural = next.scrollWidth;
    const inner = Math.min(MAX_WIDTH, this.room()) - 2 * PAD;
    this.pill.style.width = `${Math.min(natural, inner) + 2 * PAD}px`;
    const overflow = natural - inner;
    this.pill.classList.toggle("overflows", overflow > 0);

    if (old !== null) {
      const out = animate(
        old,
        [
          { transform: "translateY(0)", opacity: 1, filter: "blur(0)" },
          { transform: "translateY(-70%)", opacity: 0, filter: "blur(2px)" },
        ],
        { duration: 260, easing: "cubic-bezier(0.4, 0, 1, 1)", fill: "forwards" },
      );
      if (out === null) {
        old.remove();
      } else {
        out.onfinish = () => old.remove();
      }
      animate(next, [
        { transform: "translateY(70%)", opacity: 0, filter: "blur(2px)" },
        { transform: "translateY(0)", opacity: 1, filter: "blur(0)" },
      ]);
    }

    // A long line scrolls along while it is sung, resting at each end.
    if (overflow > 0) {
      const duration = forMs - 2 * SCROLL_REST_MS;
      if (duration > 300) {
        animate(
          next,
          [{ translate: "0 0" }, { translate: `${-overflow}px 0` }],
          { duration, delay: SCROLL_REST_MS, easing: "linear", fill: "forwards" },
        );
      }
    }
    this.onLayout();
    kick(500);
  }
}

const HIDDEN_KEY = "islet.lyrics.hidden";
