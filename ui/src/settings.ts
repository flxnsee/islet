import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Accent } from "./accent";
import type { Background, SeeThrough } from "./background";

/** Vertical placement and horizontal alignment of the island. */
export type Edge = "top" | "bottom";
export type Place = "left" | "center" | "right";

/** Light, dark, or whichever Windows uses for apps. */
export type ColorMode = "system" | "light" | "dark";

/** How big the island and everything in it is. */
export type IslandSize = "small" | "normal" | "large";

/** How round the island's corners are. */
export type Corners = "round" | "soft" | "square";

/** How the clock writes the hour; `system` goes by the user's language. */
export type ClockHours = "system" | "twelve" | "twentyFour";

/** How long a popup stays in the line. */
export type PopupStay = "short" | "normal" | "long";

/** One part of a Pomodoro cycle. */
export type FocusPart = "work" | "shortBreak" | "longBreak";

/** One of the things the line can show besides the apps and the clock. */
export type ShowItem =
  | "media"
  | "battery"
  | "language"
  | "levels"
  | "hiddenIcons"
  | "status"
  | "privacy"
  | "notifications";

export interface ThemeSettings {
  /** The theme to wear whatever the date, or `null` to let `auto` decide. */
  id: string | null;
  /** Without a chosen theme, whether to wear the one in season. */
  auto: boolean;
}

/** The user's settings, as Rust sends them. */
export interface Settings {
  taskbar: {
    takeOver: boolean;
    /** Whether it then never slides in from its screen edge either. */
    hideCompletely: boolean;
  };
  theme: ThemeSettings;
  look: {
    mode: ColorMode;
    /** One that is not the theme's goes over any theme. */
    accent: Accent;
    /** One that is not the theme's goes over any theme, and decides between light and dark. */
    background: Background;
    /** How much of what is behind the line shows through it. */
    seeThrough: SeeThrough;
    size: IslandSize;
    corners: Corners;
    /** Whether a theme's snow, petals or confetti fall in the line. */
    particles: boolean;
  };
  island: {
    edge: Edge;
    place: Place;
    /** Whether it sits in a strip Windows keeps free. */
    dock: boolean;
    slideAway: boolean;
    hideInFullscreen: boolean;
  };
  show: Record<ShowItem, boolean>;
  /** `date` is whether the day shows beside the time. */
  clock: { hours: ClockHours; date: boolean };
  popups: { stay: PopupStay };
  /** How long each part of a Pomodoro cycle lasts, in minutes. */
  focus: Record<FocusPart, number>;
  /** Whether Alt+Space opens the launcher. */
  launcher: { shortcut: boolean };
  /** Whether Islet looks for a newer version by itself. */
  updates: { check: boolean };
  /** Whether Islet looks up song lyrics on lrclib.net. */
  lyrics: { find: boolean };
}

/** One change made in the settings window. */
export type SettingsChange =
  | { type: "takeOver"; on: boolean }
  | { type: "hideCompletely"; on: boolean }
  | { type: "theme"; id: string | null; auto: boolean }
  | { type: "spot"; edge: Edge; place: Place }
  | { type: "dock"; on: boolean }
  | { type: "slideAway"; on: boolean }
  | { type: "hideInFullscreen"; on: boolean }
  | { type: "show"; item: ShowItem; on: boolean }
  | { type: "shortcut"; on: boolean }
  | { type: "checkUpdates"; on: boolean }
  | { type: "lyrics"; on: boolean }
  | { type: "colorMode"; mode: ColorMode }
  | { type: "accent"; accent: Accent }
  | { type: "background"; background: Background }
  | { type: "seeThrough"; amount: SeeThrough }
  | { type: "size"; size: IslandSize }
  | { type: "corners"; corners: Corners }
  | { type: "particles"; on: boolean }
  | { type: "clockHours"; hours: ClockHours }
  | { type: "clockDate"; on: boolean }
  | { type: "popupStay"; stay: PopupStay }
  | { type: "focus"; part: FocusPart; minutes: number }
  | { type: "resetLook" }
  | { type: "reset" };

export interface SettingsPayload {
  revision: number;
  settings: Settings;
}

/** What Rust uses when there is no settings file yet. */
export const DEFAULT_SETTINGS: Settings = {
  taskbar: { takeOver: true, hideCompletely: false },
  theme: { id: null, auto: true },
  look: {
    mode: "system",
    accent: "theme",
    background: "theme",
    seeThrough: "none",
    size: "normal",
    corners: "round",
    particles: true,
  },
  island: { edge: "top", place: "center", dock: false, slideAway: true, hideInFullscreen: true },
  show: {
    media: true,
    battery: true,
    language: true,
    levels: true,
    hiddenIcons: true,
    status: true,
    privacy: true,
    notifications: true,
  },
  clock: { hours: "system", date: false },
  popups: { stay: "normal" },
  focus: { work: 25, shortBreak: 5, longBreak: 15 },
  launcher: { shortcut: true },
  updates: { check: true },
  lyrics: { find: false },
};

/** `settings` with `change` made, as Rust will make it. */
export function applyChange(settings: Settings, change: SettingsChange): Settings {
  switch (change.type) {
    case "takeOver":
      return { ...settings, taskbar: { ...settings.taskbar, takeOver: change.on } };
    case "hideCompletely":
      return { ...settings, taskbar: { ...settings.taskbar, hideCompletely: change.on } };
    case "theme":
      return { ...settings, theme: { id: change.id, auto: change.auto } };
    case "spot":
      return {
        ...settings,
        island: { ...settings.island, edge: change.edge, place: change.place },
      };
    case "dock":
      return { ...settings, island: { ...settings.island, dock: change.on } };
    case "slideAway":
      return { ...settings, island: { ...settings.island, slideAway: change.on } };
    case "hideInFullscreen":
      return { ...settings, island: { ...settings.island, hideInFullscreen: change.on } };
    case "show":
      return { ...settings, show: { ...settings.show, [change.item]: change.on } };
    case "shortcut":
      return { ...settings, launcher: { shortcut: change.on } };
    case "checkUpdates":
      return { ...settings, updates: { check: change.on } };
    case "lyrics":
      return { ...settings, lyrics: { find: change.on } };
    case "colorMode":
      return { ...settings, look: { ...settings.look, mode: change.mode } };
    case "accent":
      return { ...settings, look: { ...settings.look, accent: change.accent } };
    case "background":
      return { ...settings, look: { ...settings.look, background: change.background } };
    case "seeThrough":
      return { ...settings, look: { ...settings.look, seeThrough: change.amount } };
    case "size":
      return { ...settings, look: { ...settings.look, size: change.size } };
    case "corners":
      return { ...settings, look: { ...settings.look, corners: change.corners } };
    case "particles":
      return { ...settings, look: { ...settings.look, particles: change.on } };
    case "clockHours":
      return { ...settings, clock: { ...settings.clock, hours: change.hours } };
    case "clockDate":
      return { ...settings, clock: { ...settings.clock, date: change.on } };
    case "popupStay":
      return { ...settings, popups: { stay: change.stay } };
    case "focus":
      return { ...settings, focus: { ...settings.focus, [change.part]: change.minutes } };
    case "resetLook":
      return { ...settings, look: DEFAULT_SETTINGS.look, theme: DEFAULT_SETTINGS.theme };
    case "reset":
      return DEFAULT_SETTINGS;
  }
}

/** Whether the theme changes with the seasons. */
export function followsSeasons(theme: ThemeSettings): boolean {
  return theme.id === null && theme.auto;
}

/** How much longer or shorter than usual a popup stays. */
export const STAY_FACTOR: Record<PopupStay, number> = { short: 0.6, normal: 1, long: 2 };

/**
 * The settings as the settings window shows them. A change shows at once,
 * before Rust has saved it, and what Rust says in the meantime waits until
 * every change is through, so quick clicks do not flicker. A change that
 * fails goes back to what Rust has.
 */
export class SettingsModel {
  private saved: SettingsPayload = { revision: -1, settings: DEFAULT_SETTINGS };
  private shown = DEFAULT_SETTINGS;
  private pending = 0;
  private writing: Promise<void> | null = null;

  constructor(
    private readonly send: (change: SettingsChange) => Promise<void>,
    private readonly onChange: (settings: Settings) => void,
  ) {}

  /** The settings to show. */
  get current(): Settings {
    return this.shown;
  }

  /** Takes in the settings from Rust; older revisions are ignored. */
  receive(payload: SettingsPayload): void {
    if (payload.revision <= this.saved.revision) {
      return;
    }
    this.saved = payload;
    if (this.pending === 0) {
      this.show(payload.settings);
    }
  }

  /** Makes `change`. */
  async change(change: SettingsChange): Promise<void> {
    this.pending += 1;
    this.show(applyChange(this.shown, change));
    // Start the first write immediately and serialize later clicks, even after errors.
    const previous = this.writing;
    const write = async (): Promise<void> => {
      if (previous) await previous;
      await this.send(change);
    };
    let failed = false;
    const current = write().catch((err: unknown) => {
      failed = true;
      console.error("failed to change the settings", err);
    });
    this.writing = current;
    await current;
    if (this.writing === current) this.writing = null;
    this.pending -= 1;
    if (this.pending === 0 && (failed || this.saved.revision >= 0)) {
      this.show(this.saved.settings);
    }
  }

  private show(settings: Settings): void {
    this.shown = settings;
    this.onChange(settings);
  }
}

/** Calls `onPayload` with the settings now and whenever they change. */
export async function watchSettings(onPayload: (payload: SettingsPayload) => void): Promise<void> {
  if (!isTauri()) {
    return;
  }
  // Listen first so no change between the two calls is lost.
  await listen<SettingsPayload>("settings-changed", (event) => onPayload(event.payload));
  onPayload(await invoke<SettingsPayload>("settings_state"));
}

/** Asks Rust to make `change`, save it and put it into effect. */
export async function changeSettings(change: SettingsChange): Promise<void> {
  if (isTauri()) {
    await invoke("change_settings", { change });
  }
}

/** Opens the settings window, or brings it to the front. */
export function openSettings(): void {
  if (!isTauri()) {
    return;
  }
  invoke("open_settings").catch((err: unknown) => {
    console.error("failed to open the settings", err);
  });
}
