import { type Month, monthDays, monthOf, monthTitle, stepMonth, weekdayNames } from "./calendar";
import { shortDay, timeFormat } from "./clockFormat";
import { button, element } from "./dom";
import type { Dropdown } from "./dropdown";
import { icon } from "./icons";
import { roll } from "./motion";
import type { ClockHours } from "./settings";
import { COUNTDOWN_PRESETS, type TimerCommand } from "./timer";
import type { UpdateButton } from "./update";

/** The dropdown key of the clock. */
const CLOCK = "clock";

/** A little past the minute, so the clock never shows the old minute. */
const MINUTE_SLACK = 50;

const weekdayFormat = new Intl.DateTimeFormat(undefined, { weekday: "long" });
const dateFormat = new Intl.DateTimeFormat(undefined, {
  calendar: "gregory",
  day: "numeric",
  month: "long",
  year: "numeric",
});

const dayNumber = new Intl.NumberFormat();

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

/** What the clock needs from the rest of the island. */
export interface ClockOptions {
  dropdown: Dropdown;
  /** Called when a quick timer is picked. */
  onTimerCommand: (command: TimerCommand) => void;
  /** Opens the quick settings under `anchor`. */
  onQuickSettings: (anchor: HTMLElement) => void;
  /** Whether the quick settings need a way in here, with no marks in the line. */
  needsQuickSettings: () => boolean;
  /** Opens the settings window. */
  onSettings: () => void;
  /** Quits Islet. */
  onQuit: () => void;
  /** The update button to offer, or `null` while there is nothing to install. */
  update: () => UpdateButton | null;
  /** Installs the newer version. */
  onUpdate: () => void;
}

/**
 * The end of the line: the time. A click opens the calendar, quick
 * timers, and the way to Islet's own settings and to quit.
 *
 * The time is redrawn once a minute, on the minute, and only the digits
 * that change roll over.
 */
export class ClockView {
  private readonly button: HTMLElement;
  private readonly time: HTMLElement;
  private readonly dropdown: Dropdown;
  private readonly options: ClockOptions;
  private tick: ReturnType<typeof setTimeout> | undefined;
  private month: Month = monthOf(new Date());
  private format = timeFormat("system");
  /** The day beside the time, while the settings ask for it. */
  private day: HTMLElement | null = null;

  /** @param opener the clock button, holding `.time`. */
  constructor(opener: HTMLElement, options: ClockOptions) {
    this.button = opener;
    this.time = opener.querySelector<HTMLElement>(".time") ?? opener;
    this.dropdown = options.dropdown;
    this.options = options;
    opener.addEventListener("click", () => this.toggle());
    // Waking from sleep can skip the scheduled update.
    document.addEventListener("visibilitychange", () => this.update());
    this.update();
  }

  /** Writes the hour as `hours` says, with the day beside it if `date`. */
  setStyle(hours: ClockHours, date: boolean): void {
    this.format = timeFormat(hours);
    if (date && this.day === null) {
      this.day = element("span", "day");
      this.time.before(this.day);
    } else if (!date) {
      this.day?.remove();
      this.day = null;
    }
    this.update();
  }

  private update(): void {
    clearTimeout(this.tick);
    const now = new Date();
    const time = this.format.format(now);
    roll(this.time, time);
    if (this.day !== null) {
      this.day.textContent = shortDay(now);
    }
    const date = `${weekdayFormat.format(now)}, ${dateFormat.format(now)}`;
    this.button.dataset.tip = date;
    this.button.setAttribute("aria-label", `${time}, ${date}. Calendar`);
    const next = 60_000 - (now.getTime() % 60_000) + MINUTE_SLACK;
    this.tick = setTimeout(() => this.update(), next);
    this.refresh();
  }

  /** Redraws the open dropdown if what it shows changed. */
  refresh(): void {
    if (this.dropdown.key === CLOCK) {
      this.dropdown.refresh(this.signature(), (el) => this.fill(el));
    }
  }

  private signature(): string {
    return JSON.stringify([
      dateFormat.format(new Date()),
      this.month,
      this.options.needsQuickSettings(),
      this.options.update(),
    ]);
  }

  private toggle(): void {
    if (this.dropdown.key === CLOCK) {
      this.dropdown.close();
      return;
    }
    this.month = monthOf(new Date());
    this.dropdown.open(CLOCK, this.button, this.signature(), (el) => this.fill(el));
  }

  private fill(el: HTMLElement): void {
    const now = new Date();
    const date = element("div", "date", el);
    const text = element("div", "", date);
    element("b", "", text).textContent = weekdayFormat.format(now);
    element("span", "", text).textContent = dateFormat.format(now);
    date.append(this.settingsButton());

    this.fillCalendar(element("div", "cal", el), now);

    const presets = element("div", "presets", el);
    for (const preset of PRESETS) {
      const start = button("preset", presets);
      start.dataset.tint = preset.tint;
      start.setAttribute("aria-label", preset.label);
      element("b", "", start).textContent = preset.value;
      start.append(preset.caption);
      start.addEventListener("click", () => {
        this.options.onTimerCommand(preset.command);
        this.dropdown.close();
      });
    }

    const update = this.options.update();
    if (update !== null) {
      element("div", "actions", el).append(this.updateButton(update));
    }

    const actions = element("div", "actions", el);
    if (this.options.needsQuickSettings()) {
      const quick = button("", actions);
      quick.innerHTML = `${icon("sliders")}<span>Quick settings</span>`;
      quick.addEventListener("click", () => this.options.onQuickSettings(this.button));
    }
    actions.append(this.quitButton());
  }

  private fillCalendar(el: HTMLElement, now: Date): void {
    const head = element("div", "cal-head", el);
    element("b", "", head).textContent = monthTitle(this.month);
    const step = (by: number): void => {
      const turn = button("", head);
      turn.innerHTML = icon(by < 0 ? "chevronLeft" : "chevronRight");
      turn.setAttribute("aria-label", by < 0 ? "Previous month" : "Next month");
      turn.addEventListener("click", () => {
        this.month = stepMonth(this.month, by);
        this.refresh();
      });
    };
    step(-1);
    step(1);

    const grid = element("div", "cal-grid", el);
    for (const name of weekdayNames()) {
      element("span", "wd", grid).textContent = name;
    }
    for (const { day, inside, today } of monthDays(this.month, now)) {
      const cell = element("span", today ? "now" : inside ? "" : "out", grid);
      cell.textContent = dayNumber.format(day);
      if (today) {
        cell.dataset.tint = "lilac";
        cell.setAttribute("aria-current", "date");
      }
    }
  }

  private settingsButton(): HTMLElement {
    const gear = button("gear");
    gear.innerHTML = icon("gear");
    gear.setAttribute("aria-label", "Islet settings");
    gear.addEventListener("click", () => {
      this.dropdown.close();
      this.options.onSettings();
    });
    return gear;
  }

  /**
   * Installs the newer version. Islet quits for the installer, which
   * starts it again, so the dropdown stays open to show the download.
   */
  private updateButton(update: UpdateButton): HTMLElement {
    const install = button("update");
    install.dataset.tint = "mint";
    install.disabled = update.busy;
    install.innerHTML = `${icon("download")}<span></span>`;
    const label = install.querySelector("span");
    if (label !== null) {
      label.textContent = update.label;
    }
    install.addEventListener("click", () => this.options.onUpdate());
    return install;
  }

  /** Quits Islet, which also brings back the native taskbar. */
  private quitButton(): HTMLElement {
    const quit = button("quit");
    quit.innerHTML = `${icon("power")}<span>Quit Islet</span>`;
    quit.addEventListener("click", () => {
      this.dropdown.close();
      this.options.onQuit();
    });
    return quit;
  }
}
