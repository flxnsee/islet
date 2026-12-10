import type { Dropdown } from "./dropdown";
import { icon } from "./icons";
import { roll } from "./motion";
import type { ShellPanel } from "./status";
import type { DrawnTile } from "./statusView";
import { COUNTDOWN_PRESETS, type TimerCommand } from "./timer";

/** The dropdown key of the clock. */
const CLOCK = "clock";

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

/** What the clock needs from the rest of the island. */
export interface ClockOptions {
  dropdown: Dropdown;
  /** Called when a quick timer is picked. */
  onTimerCommand: (command: TimerCommand) => void;
  /** Opens a Windows panel. */
  onPanel: (panel: ShellPanel) => void;
  /** Opens the settings window. */
  onSettings: () => void;
  /** Quits Islet. */
  onQuit: () => void;
  /** The network, sound and battery tiles to show in the dropdown. */
  tiles: () => DrawnTile[];
}

/**
 * The end of the line: the time, with small status marks beside it. A
 * click opens the date, the network, sound and battery, quick timers, and
 * the way to Windows' quick settings and notification center, to Islet's
 * own settings, and to quit.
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

  /** @param button the clock button, holding `.time` and `.status`. */
  constructor(button: HTMLElement, options: ClockOptions) {
    this.button = button;
    this.time = button.querySelector<HTMLElement>(".time") ?? button;
    this.dropdown = options.dropdown;
    this.options = options;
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
    this.button.setAttribute("aria-label", `${timeFormat.format(now)}, ${date}. Status and timers`);
    const next = 60_000 - (now.getTime() % 60_000) + MINUTE_SLACK;
    this.tick = setTimeout(() => this.update(), next);
  }

  /** Redraws the open dropdown when the network, sound or battery changed. */
  refresh(): void {
    if (this.dropdown.key === CLOCK) {
      this.dropdown.refresh(this.signature(), (el) => this.fill(el));
    }
  }

  private signature(): string {
    const tiles = this.options.tiles().map((tile) => [tile.kind, tile.title, tile.detail, tile.icon]);
    return JSON.stringify([dateFormat.format(new Date()), tiles]);
  }

  private toggle(): void {
    this.dropdown.toggle(CLOCK, this.button, this.signature(), (el) => this.fill(el));
  }

  private open(panel: ShellPanel): void {
    this.dropdown.close();
    this.options.onPanel(panel);
  }

  private fill(el: HTMLElement): void {
    const now = new Date();
    const date = document.createElement("div");
    date.className = "date";
    const weekday = document.createElement("b");
    weekday.textContent = weekdayFormat.format(now);
    const day = document.createElement("span");
    day.textContent = dateFormat.format(now);
    const text = document.createElement("div");
    text.append(weekday, day);
    date.append(text, this.settingsButton());

    const tiles = document.createElement("div");
    tiles.className = "tiles";
    for (const tile of this.options.tiles()) {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "tile";
      button.dataset.kind = tile.kind;
      button.setAttribute("aria-label", `${tile.detail}: ${tile.title}. Open quick settings`);
      button.innerHTML = tile.icon;
      const title = document.createElement("b");
      title.textContent = tile.title;
      const detail = document.createElement("span");
      detail.textContent = tile.detail;
      button.append(title, detail);
      button.addEventListener("click", () => this.open("quickSettings"));
      tiles.append(button);
    }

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
        this.options.onTimerCommand(preset.command);
        this.dropdown.close();
      });
      presets.append(button);
    }

    const actions = document.createElement("div");
    actions.className = "actions";
    actions.append(
      this.action("sliders", "Quick settings", "quickSettings"),
      this.action("bell", "Notifications", "notifications"),
      this.quitButton(),
    );

    el.append(date);
    if (tiles.childElementCount > 0) {
      el.append(tiles);
    }
    el.append(presets, actions);
  }

  private action(name: "sliders" | "bell", text: string, panel: ShellPanel): HTMLElement {
    const button = document.createElement("button");
    button.type = "button";
    button.innerHTML = icon(name);
    button.append(text);
    button.addEventListener("click", () => this.open(panel));
    return button;
  }

  private settingsButton(): HTMLElement {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "gear";
    button.innerHTML = icon("gear");
    button.setAttribute("aria-label", "Islet settings");
    button.addEventListener("click", () => {
      this.dropdown.close();
      this.options.onSettings();
    });
    return button;
  }

  /** Quits Islet, which also brings back the native taskbar. */
  private quitButton(): HTMLElement {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "quit";
    button.innerHTML = icon("power");
    button.append("Quit");
    button.setAttribute("aria-label", "Quit Islet");
    button.addEventListener("click", () => {
      this.dropdown.close();
      this.options.onQuit();
    });
    return button;
  }
}
