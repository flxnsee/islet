import { element } from "./dom";
import { type MediaSession, type MediaTimeline, positionAt } from "./media";
import { formatClock } from "./timer";

/**
 * How long the bar stays where the user put it while the player has not
 * said it moved. After that the player most likely turned the seek down,
 * and the bar goes back to where the song really is.
 */
export const SEEK_HOLD_MS = 2000;

/** The steps of the bar, so the arrow keys move by a second. */
const STEP_MS = 1000;

/**
 * Where the song is: what the player last reported, or for a moment after
 * a seek, where the user put it. Players take a moment to follow, and the
 * bar would otherwise jump back and forth.
 */
export class Playhead {
  private session: MediaSession | null = null;
  private sought: { positionMs: number; atMs: number; reported: MediaTimeline } | null = null;

  /** Takes the latest `session`. Returns whether it is another song. */
  setSession(session: MediaSession | null): boolean {
    const another = songOf(session) !== songOf(this.session);
    const timeline = session?.timeline ?? null;
    if (another || (this.sought !== null && !sameReport(timeline, this.sought.reported))) {
      this.sought = null;
    }
    this.session = session;
    return another;
  }

  /** The user moved the song to `positionMs` at `nowMs`. */
  seek(positionMs: number, nowMs: number): void {
    const reported = this.session?.timeline ?? null;
    this.sought = reported === null ? null : { positionMs, atMs: nowMs, reported };
  }

  /** Whether the player has yet to follow a seek at `nowMs`. */
  isHeld(nowMs: number): boolean {
    return this.sought !== null && nowMs - this.sought.atMs < SEEK_HOLD_MS;
  }

  /** Where the song is at `nowMs`, or `null` if the player does not say. */
  at(nowMs: number): number | null {
    const { session, sought } = this;
    if (session === null) {
      return null;
    }
    if (sought === null || !this.isHeld(nowMs)) {
      return positionAt(session, nowMs);
    }
    const timeline = {
      ...sought.reported,
      positionMs: sought.positionMs,
      updatedAtMs: sought.atMs,
    };
    return positionAt({ ...session, timeline }, nowMs);
  }
}

function songOf(session: MediaSession | null): string {
  return session === null ? "" : JSON.stringify([session.title, session.artist, session.album]);
}

function sameReport(a: MediaTimeline | null, b: MediaTimeline): boolean {
  return a !== null && a.positionMs === b.positionMs && a.updatedAtMs === b.updatedAtMs;
}

/**
 * The time, a bar to drag through the song, and the song's length.
 *
 * The song moves once, when the bar is let go, so players are not flooded
 * with seeks. The bar moves on once a second while it is shown and the song
 * plays, and nothing runs otherwise. For players that do not take seeks it
 * only shows where the song is.
 */
export class SeekBar {
  private readonly root: HTMLElement;
  private readonly input: HTMLInputElement;
  private readonly time: HTMLElement;
  private readonly length: HTMLElement;
  private readonly playhead = new Playhead();
  private session: MediaSession | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;
  /** Whether the user is moving the bar. */
  private held = false;
  /** Whether the song ended under the drag, so letting go does nothing. */
  private dropped = false;

  /** @param onSeek called with where to play from, in milliseconds. */
  constructor(onSeek: (positionMs: number) => void) {
    this.root = element("div", "seek");
    this.time = element("span", "num", this.root);
    this.input = element("input", "", this.root);
    this.length = element("span", "num", this.root);
    const { input } = this;
    input.type = "range";
    input.min = "0";
    input.step = String(STEP_MS);
    input.setAttribute("aria-label", "Position in the song");

    const grab = (held: boolean): void => {
      this.held = held;
      this.dropped = false;
    };
    input.addEventListener("pointerdown", () => grab(!input.disabled));
    input.addEventListener("keydown", () => grab(false));
    input.addEventListener("input", () => {
      if (!this.dropped) {
        this.held = true;
        this.label();
      }
    });
    input.addEventListener("change", () => {
      if (this.dropped) {
        this.paint();
        return;
      }
      const positionMs = Number(input.value);
      this.held = false;
      this.playhead.seek(positionMs, Date.now());
      onSeek(positionMs);
      this.paint();
    });
    // Let go where it was: no change follows, so the bar moves on by itself.
    const release = (): void => {
      setTimeout(() => {
        if (this.held) {
          this.held = false;
          this.paint();
        }
      });
    };
    input.addEventListener("pointerup", release);
    input.addEventListener("pointercancel", release);
    input.addEventListener("lostpointercapture", release);
  }

  /** Shows the bar at the end of `parent`. */
  mount(parent: HTMLElement): void {
    this.held = false;
    parent.append(this.root);
    this.paint();
  }

  /** Follows `session`, or stops with `null`. */
  setSession(session: MediaSession | null): void {
    this.session = session;
    if (this.playhead.setSession(session) && this.held) {
      this.held = false;
      this.dropped = true;
    }
    this.paint();
  }

  /** Puts the bar where the song is, and sets a timer for the next second. */
  private paint(): void {
    clearTimeout(this.timer);
    const { session, input } = this;
    const timeline = session?.timeline ?? null;
    const now = Date.now();
    const at = this.playhead.at(now);
    if (session === null || timeline === null || at === null) {
      return;
    }
    if (!this.held) {
      input.disabled = !session.controls.seek;
      input.max = String(timeline.durationMs);
      input.value = String(at);
      this.length.textContent = formatClock(timeline.durationMs, false);
      this.label();
    }
    if (session.status === "playing" && at < timeline.durationMs) {
      const speed = Math.max(timeline.rateMilli / 1000, 0.1);
      const next = (STEP_MS - (at % STEP_MS)) / speed;
      this.timer = setTimeout(() => this.paint(), Math.min(next, STEP_MS) + 20);
    } else if (this.playhead.isHeld(now)) {
      this.timer = setTimeout(() => this.paint(), SEEK_HOLD_MS);
    }
  }

  /** Writes the time the bar is at, and fills the bar up to it. */
  private label(): void {
    const { input } = this;
    const at = Number(input.value);
    const share = at / Math.max(Number(input.max), 1);
    const text = formatClock(at, false);
    this.time.textContent = text;
    input.style.setProperty("--at", `${share * 100}%`);
    input.setAttribute("aria-valuetext", `${text} of ${this.length.textContent}`);
  }
}
