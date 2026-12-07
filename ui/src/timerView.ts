import { icon } from "./icons";
import { morph, roll, swapIcon } from "./motion";
import {
  type TimerAlert,
  type TimerCommand,
  type TimerStatus,
  type TimerTone,
  type TimerView,
  alertText,
  alertTone,
  elapsedAt,
  formatClock,
  nextTickDelay,
  timerClock,
  timerLabel,
  timerProgress,
  timerTone,
} from "./timer";

/** The pastel each kind of timer is drawn in. */
const TINTS: Record<TimerTone, string> = {
  countdown: "butter",
  stopwatch: "sky",
  focus: "rose",
  break: "mint",
};

/** A progress ring; `pathLength` lets the fill be set in percent. */
const RING =
  '<svg class="ring" viewBox="0 0 20 20" aria-hidden="true">' +
  '<circle class="track" cx="10" cy="10" r="8"/>' +
  '<circle class="fill" cx="10" cy="10" r="8" pathLength="100" stroke-dasharray="100"/>' +
  "</svg>";

function element<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className: string,
  parent: HTMLElement,
): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  el.className = className;
  parent.append(el);
  return el;
}

/** The tint for a timer alert popup. */
export function alertTint(alert: TimerAlert): string {
  return TINTS[alertTone(alert)];
}

/**
 * The timer capsule: a ring and rolling digits in the line, tinted by the
 * kind of timer. Hovering it swaps in pause or resume, the next Pomodoro
 * phase, and stop.
 *
 * The time is counted locally from the last change Rust sent, and only
 * redrawn when the shown second changes, so a running timer costs one
 * small update a second and a paused one costs nothing.
 */
export class TimerActivityView {
  private readonly slot: HTMLElement;
  private readonly cap: HTMLElement;
  private readonly fill: SVGCircleElement | null;
  private readonly digits: HTMLElement;
  private readonly toggle: HTMLButtonElement;
  private readonly skip: HTMLButtonElement;
  private readonly alertFace: HTMLElement;
  private readonly alertText: HTMLElement;
  private readonly alertValue: HTMLElement;
  private status: TimerStatus | null = null;
  private tick: ReturnType<typeof setTimeout> | undefined;

  /**
   * @param slot the line's timer slot.
   * @param onCommand called when a control is clicked.
   */
  constructor(slot: HTMLElement, onCommand: (command: TimerCommand) => void) {
    this.slot = slot;
    this.cap = document.createElement("div");
    this.cap.className = "cap live timer";
    this.cap.setAttribute("role", "timer");

    const face = element("div", "face", this.cap);
    face.innerHTML = RING;
    this.fill = face.querySelector<SVGCircleElement>(".fill");
    this.digits = element("span", "digits roll", face);

    const controls = element("div", "face alt", this.cap);
    const button = (label: string, command: TimerCommand): HTMLButtonElement => {
      const btn = element("button", "cbtn", controls);
      btn.type = "button";
      btn.setAttribute("aria-label", label);
      btn.addEventListener("click", () => onCommand(command));
      return btn;
    };
    this.toggle = button("Pause", { type: "togglePause" });
    swapIcon(this.toggle, icon("pause"), "Pause");
    this.skip = button("Next phase", { type: "skip" });
    this.skip.innerHTML = icon("skip");
    button("Stop timer", { type: "cancel" }).innerHTML = icon("stop");

    this.alertFace = document.createElement("div");
    this.alertFace.className = "pop-face";
    element("span", "", this.alertFace).innerHTML = icon("bell");
    this.alertText = element("b", "", this.alertFace);
    this.alertValue = element("span", "", this.alertFace);
  }

  /** Shows `status` and keeps counting while it runs. */
  setStatus(status: TimerStatus): void {
    this.status = status;
    const timer = status.timer;
    if (timer === null) {
      clearTimeout(this.tick);
      morph(this.slot, "", null);
      return;
    }
    this.cap.dataset.tint = TINTS[timerTone(timer)];
    this.cap.dataset.tip = timerLabel(timer);
    this.cap.classList.toggle("paused", !timer.running);
    swapIcon(
      this.toggle,
      icon(timer.running ? "pause" : "play"),
      timer.running ? "Pause" : "Resume",
    );
    this.skip.hidden = timer.mode !== "pomodoro";
    this.render();
    morph(this.slot, "timer", this.cap);
  }

  /** The popup for `alert`, using the timer that followed it. */
  alertContent(alert: TimerAlert, timer: TimerView | null): HTMLElement {
    this.alertText.textContent = alertText(alert);
    const length = alert === "finished" ? null : timer?.durationMs;
    this.alertValue.textContent = length == null ? "" : formatClock(length, true);
    this.alertValue.hidden = length == null;
    return this.alertFace;
  }

  private render(): void {
    clearTimeout(this.tick);
    this.tick = undefined;
    const status = this.status;
    const timer = status?.timer ?? null;
    if (status === null || timer === null) {
      return;
    }

    const elapsed = elapsedAt(status, performance.now());
    roll(this.digits, timerClock(timer, elapsed));

    // A countdown's ring empties as time runs out; a stopwatch's fills.
    const progress = timerProgress(timer, elapsed);
    const filled = timer.durationMs === null ? progress : 1 - progress;
    this.fill?.setAttribute("stroke-dashoffset", `${(1 - filled) * 100}`);

    // Rust ends the period; until its change arrives the clock stays at 0:00.
    const ended = timer.durationMs !== null && elapsed >= timer.durationMs;
    if (timer.running && !ended) {
      this.tick = setTimeout(() => this.render(), nextTickDelay(elapsed));
    }
  }
}
