import {
  COUNTDOWN_PRESETS,
  type TimerAlert,
  type TimerCommand,
  type TimerStatus,
  type TimerView,
  alertText,
  alertTone,
  elapsedAt,
  formatClock,
  nextTickDelay,
  presetLabel,
  timerClock,
  timerLabel,
  timerProgress,
  timerTone,
} from "./timer";

const ICONS = {
  play: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M8 5v14l11-7z"/></svg>',
  pause:
    '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 5h4v14H7zM13 5h4v14h-4z"/></svg>',
  skip: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15 6h2v12h-2zM4 6v12l9-6z"/></svg>',
  cancel:
    '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6.4 5 12 10.6 17.6 5 19 6.4 13.4 12l5.6 5.6-1.4 1.4-5.6-5.6L6.4 19 5 17.6 10.6 12 5 6.4z"/></svg>',
  bell: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 22a2.5 2.5 0 0 0 2.4-2h-4.8a2.5 2.5 0 0 0 2.4 2zm7-6V11a7 7 0 0 0-5.5-6.8V3.5a1.5 1.5 0 0 0-3 0v.7A7 7 0 0 0 5 11v5l-2 2v1h18v-1z"/></svg>',
} as const;

/** A progress ring; `pathLength` lets the fill be set in percent. */
const RING =
  '<svg viewBox="0 0 36 36" aria-hidden="true">' +
  '<circle class="ring-track" cx="18" cy="18" r="15"/>' +
  '<circle class="ring-fill" cx="18" cy="18" r="15" pathLength="100" transform="rotate(-90 18 18)"/>' +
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

function ring(className: string, parent: HTMLElement): SVGCircleElement | null {
  const el = element("div", `ring ${className}`, parent);
  el.innerHTML = RING;
  return el.querySelector<SVGCircleElement>(".ring-fill");
}

/**
 * The timer activity inside the pill: a ring and the time while collapsed;
 * a ring, the time, a label and controls while expanded, or presets to
 * start one when no timer is set; and a popup when a countdown ends or a
 * Pomodoro phase changes.
 *
 * The time is counted locally from the last change Rust sent, and only
 * redrawn when the shown second changes, so a running timer costs one
 * small update a second and a paused or idle one costs nothing.
 */
export class TimerActivityView {
  private readonly root: HTMLElement;
  private readonly rings: (SVGCircleElement | null)[];
  private readonly compactTime: HTMLElement;
  private readonly clock: HTMLElement;
  private readonly label: HTMLElement;
  private readonly toggle: HTMLButtonElement;
  private readonly skip: HTMLButtonElement;
  private readonly bannerText: HTMLElement;
  private readonly bannerValue: HTMLElement;
  private status: TimerStatus | null = null;
  private tick: ReturnType<typeof setTimeout> | undefined;

  /**
   * @param pill the pill element; the view adds itself as a child.
   * @param onCommand called when a preset or control is clicked.
   */
  constructor(pill: HTMLElement, onCommand: (command: TimerCommand) => void) {
    this.root = element("div", "timer", pill);
    this.root.dataset.idle = "";

    const compact = element("div", "timer-compact", this.root);
    const smallRing = ring("ring-small", compact);
    this.compactTime = element("span", "timer-time", compact);

    const full = element("div", "timer-full", this.root);
    const active = element("div", "timer-active", full);
    const largeRing = ring("ring-large", active);
    const text = element("div", "timer-text", active);
    text.setAttribute("role", "timer");
    this.clock = element("div", "timer-clock", text);
    this.label = element("div", "timer-label", text);
    const controls = element("div", "timer-controls", active);

    const button = (
      parent: HTMLElement,
      className: string,
      label: string,
      command: TimerCommand,
    ): HTMLButtonElement => {
      const btn = element("button", className, parent);
      btn.type = "button";
      btn.setAttribute("aria-label", label);
      btn.addEventListener("click", (event) => {
        // The pill itself toggles on click; a button press must not.
        event.stopPropagation();
        onCommand(command);
      });
      return btn;
    };
    this.toggle = button(controls, "timer-button", "Pause", { type: "togglePause" });
    this.toggle.innerHTML = ICONS.pause;
    this.skip = button(controls, "timer-button timer-skip", "Next phase", { type: "skip" });
    this.skip.innerHTML = ICONS.skip;
    const cancel = button(controls, "timer-button", "Stop timer", { type: "cancel" });
    cancel.innerHTML = ICONS.cancel;

    const launcher = element("div", "timer-launcher", full);
    for (const seconds of COUNTDOWN_PRESETS) {
      button(launcher, "timer-preset", `Start a ${presetLabel(seconds)} timer`, {
        type: "startCountdown",
        seconds,
      }).textContent = presetLabel(seconds);
    }
    button(launcher, "timer-preset", "Start a Pomodoro cycle", {
      type: "startPomodoro",
    }).textContent = "Pomodoro";
    button(launcher, "timer-preset", "Start a stopwatch", {
      type: "startStopwatch",
    }).textContent = "Stopwatch";

    const banner = element("div", "timer-banner", this.root);
    banner.setAttribute("role", "status");
    const bell = element("span", "timer-bell", banner);
    bell.innerHTML = ICONS.bell;
    this.bannerText = element("span", "timer-banner-text", banner);
    this.bannerValue = element("span", "timer-banner-value", banner);

    this.rings = [smallRing, largeRing];
  }

  /** Shows `status` and keeps counting while it runs. */
  setStatus(status: TimerStatus): void {
    this.status = status;
    const timer = status.timer;
    if (timer === null) {
      this.root.dataset.idle = "";
      delete this.root.dataset.tone;
    } else {
      delete this.root.dataset.idle;
      this.root.dataset.tone = timerTone(timer);
      this.root.classList.toggle("is-paused", !timer.running);
      const label = timer.running ? "Pause" : "Resume";
      if (this.toggle.getAttribute("aria-label") !== label) {
        this.toggle.setAttribute("aria-label", label);
        this.toggle.innerHTML = timer.running ? ICONS.pause : ICONS.play;
      }
      this.skip.hidden = timer.mode !== "pomodoro";
    }
    this.render();
  }

  /** Fills the popup for `alert`, using the timer that followed it. */
  setAlert(alert: TimerAlert, timer: TimerView | null): void {
    this.root.dataset.alert = alertTone(alert);
    setText(this.bannerText, alertText(alert));
    const length = alert === "finished" ? null : timer?.durationMs;
    setText(this.bannerValue, length == null ? "" : formatClock(length, true));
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
    const text = timerClock(timer, elapsed);
    setText(this.compactTime, text);
    setText(this.clock, text);
    setText(this.label, timerLabel(timer));

    // A countdown's ring empties as time runs out; a stopwatch's fills.
    const progress = timerProgress(timer, elapsed);
    const filled = timer.durationMs === null ? progress : 1 - progress;
    const offset = `${(1 - filled) * 100}`;
    for (const fill of this.rings) {
      fill?.setAttribute("stroke-dashoffset", offset);
    }

    // Rust ends the period; until its change arrives the clock stays at 0:00.
    const ended = timer.durationMs !== null && elapsed >= timer.durationMs;
    if (timer.running && !ended) {
      this.tick = setTimeout(() => this.render(), nextTickDelay(elapsed));
    }
  }
}

function setText(el: HTMLElement, text: string): void {
  if (el.textContent !== text) {
    el.textContent = text;
  }
}
