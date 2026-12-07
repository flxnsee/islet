import type { Dropdown } from "./dropdown";
import { roll } from "./motion";
import { COUNTDOWN_PRESETS, type TimerCommand } from "./timer";

/** A little past the minute, so the clock never shows the old minute. */
const MINUTE_SLACK = 50;

const timeFormat = new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" });
const weekdayFormat = new Intl.DateTimeFormat(undefined, { weekday: "long" });
const dateFormat = new Intl.DateTimeFormat(undefined, {
  day: "numeric",
  month: "long",
  year: "numeric",
});

/** A timer the clock's dropdown can start. */
interface Preset {
  value: string;
  caption: string;
  label: string;
  tint: string;
  command: TimerCommand;
}

const PRESETS: Preset[] = [
  ...COUNTDOWN_PRESETS.map(
    (seconds): Preset => ({
      value: String(Math.round(seconds / 60)),
      caption: "min",
      label: `Start a ${Math.round(seconds / 60)} minute timer`,
      tint: "butter",
      command: { type: "startCountdown", seconds },
    }),
  ),
  {
    value: "Focus",
    caption: "pomodoro",
    label: "Start a Pomodoro cycle",
    tint: "rose",
    command: { type: "startPomodoro" },
  },
  {
    value: "0:00",
    caption: "stopwatch",
    label: "Start a stopwatch",
    tint: "sky",
    command: { type: "startStopwatch" },
  },
];

/**
 * The end of the line: the time, with small status marks beside it. A
 * click opens the date and quick timers.
 *
 * The time is redrawn once a minute, on the minute, and only the digits
 * that change roll over.
 */
export class ClockView {
  private readonly button: HTMLElement;
  private readonly time: HTMLElement;
  private readonly dropdown: Dropdown;
  private readonly onTimerCommand: (command: TimerCommand) => void;
  private tick: ReturnType<typeof setTimeout> | undefined;

  /**
   * @param button the clock button, holding `.time` and `.status`.
   * @param onTimerCommand called when a quick timer is picked.
   */
  constructor(
    button: HTMLElement,
    dropdown: Dropdown,
    onTimerCommand: (command: TimerCommand) => void,
  ) {
    this.button = button;
    this.time = button.querySelector<HTMLElement>(".time") ?? button;
    this.dropdown = dropdown;
    this.onTimerCommand = onTimerCommand;
    button.addEventListener("click", () => this.toggle());
    // Waking from sleep can skip the scheduled update.
    document.addEventListener("visibilitychange", () => this.update());
    this.update();
  }

  /** The element for status marks such as the battery. */
  get status(): HTMLElement {
    return this.button.querySelector<HTMLElement>(".status") ?? this.button;
  }

  private update(): void {
    clearTimeout(this.tick);
    const now = new Date();
    roll(this.time, timeFormat.format(now));
    const date = `${weekdayFormat.format(now)}, ${dateFormat.format(now)}`;
    this.button.dataset.tip = date;
    this.button.setAttribute("aria-label", `${timeFormat.format(now)}, ${date}. Timers`);
    const next = 60_000 - (now.getTime() % 60_000) + MINUTE_SLACK;
    this.tick = setTimeout(() => this.update(), next);
  }

  private toggle(): void {
    const now = new Date();
    this.dropdown.toggle("clock", this.button, dateFormat.format(now), (el) => {
      const date = document.createElement("div");
      date.className = "date";
      const weekday = document.createElement("b");
      weekday.textContent = weekdayFormat.format(now);
      const day = document.createElement("span");
      day.textContent = dateFormat.format(now);
      date.append(weekday, day);

      const presets = document.createElement("div");
      presets.className = "presets";
      for (const preset of PRESETS) {
        const button = document.createElement("button");
        button.type = "button";
        button.className = "preset";
        button.dataset.tint = preset.tint;
        button.setAttribute("aria-label", preset.label);
        const value = document.createElement("b");
        value.textContent = preset.value;
        button.append(value, preset.caption);
        button.addEventListener("click", () => {
          this.onTimerCommand(preset.command);
          this.dropdown.close();
        });
        presets.append(button);
      }
      el.append(date, presets);
    });
  }
}
