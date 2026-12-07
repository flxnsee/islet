import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** A window of a running app, as Rust sends it. */
export interface AppWindow {
  id: number;
  title: string;
  minimized: boolean;
  /** The window is in front. */
  active: boolean;
  /** The window flashed for attention and has not been opened since. */
  attention: boolean;
}

/** An app with open windows, as Rust sends it. */
export interface RunningApp {
  /** Stable key for the app, such as `aumid:…` or `path:…`. */
  id: string;
  name: string;
  active: boolean;
  attention: boolean;
  /** In the order they appeared; never empty. */
  windows: AppWindow[];
}

/** What Rust sends, as an `apps-changed` event or from `apps_state`. */
export interface AppsPayload {
  revision: number;
  apps: RunningApp[];
  /** The app that just started asking for attention. */
  attention: string | null;
}

export type AppsCommand =
  | { type: "click"; app: string }
  | { type: "activate"; window: number }
  | { type: "minimize"; window: number }
  | { type: "close"; window: number };

/** What the UI knows about running apps. */
export interface AppsStatus {
  apps: RunningApp[];
  /** Revision of the payload that set `apps`. */
  revision: number;
}

export const NO_APPS: AppsStatus = { apps: [], revision: -1 };

/** How long the popup for an app asking for attention stays up. */
export const APPS_ALERT_DURATION = 5000;

/**
 * Merges `payload` into `state`. Payloads may arrive out of order (the
 * initial `apps_state` reply can race the first events), so anything older
 * than what is known is ignored and `state` is returned unchanged.
 */
export function applyAppsPayload(state: AppsStatus, payload: AppsPayload): AppsStatus {
  if (payload.revision <= state.revision) {
    return state;
  }
  return { apps: payload.apps, revision: payload.revision };
}

/** The app with key `id`, if it is still running. */
export function findApp(apps: readonly RunningApp[], id: string): RunningApp | undefined {
  return apps.find((app) => app.id === id);
}

/** The window of `app` that asks for attention, or its first window. */
export function attentionWindow(app: RunningApp): AppWindow | undefined {
  return app.windows.find((window) => window.attention) ?? app.windows[0];
}

/** Whether any app asks for attention. */
export function anyAttention(apps: readonly RunningApp[]): boolean {
  return apps.some((app) => app.attention);
}

/**
 * The tooltip for an app's icon: its name, the title of a single window
 * when it adds something, or how many windows a group has.
 */
export function appTooltip(app: RunningApp): string {
  if (app.windows.length > 1) {
    return `${app.name} · ${app.windows.length} windows`;
  }
  const title = app.windows[0]?.title.trim() ?? "";
  return title === "" || title === app.name ? app.name : `${app.name} · ${title}`;
}

/** The title to show for a window, falling back to the app's name. */
export function windowTitle(app: RunningApp, window: AppWindow): string {
  const title = window.title.trim();
  return title === "" ? app.name : title;
}

/** The line under a window's title in the app sheet. */
export function windowSubtitle(app: RunningApp, index: number): string {
  const count = app.windows.length;
  const window = app.windows[index];
  let text = count > 1 ? `${app.name} · ${index + 1} of ${count}` : app.name;
  if (window?.minimized) {
    text += " · Minimized";
  }
  return text;
}

/** Keeps `index` within the app's windows. */
export function clampWindow(app: RunningApp, index: number): number {
  return Math.min(Math.max(index, 0), app.windows.length - 1);
}

/** A stable hue from 0 to 359 for an app without an icon yet. */
export function placeholderHue(id: string): number {
  let hash = 0;
  for (let i = 0; i < id.length; i++) {
    hash = (hash * 31 + id.charCodeAt(i)) >>> 0;
  }
  return hash % 360;
}

/** The letter shown for an app without an icon yet. */
export function placeholderLetter(name: string): string {
  const letter = name.trim().charAt(0);
  return letter === "" ? "?" : letter.toUpperCase();
}

/**
 * Loads each app's icon once and keeps it. Icons stay until the UI
 * reloads; the island rarely sees more than a few dozen apps.
 */
export class IconCache {
  private readonly load: (app: string) => Promise<string | null>;
  private readonly icons = new Map<string, string | null>();
  private readonly loading = new Set<string>();

  constructor(load: (app: string) => Promise<string | null>) {
    this.load = load;
  }

  /** The icon if loaded: a URL, `null` if the app has none, `undefined` if not yet known. */
  get(app: string): string | null | undefined {
    return this.icons.get(app);
  }

  /** Starts loading the icon unless it is known or on its way; calls `onLoad` when it arrives. */
  request(app: string, onLoad: (app: string) => void): void {
    if (this.icons.has(app) || this.loading.has(app)) {
      return;
    }
    this.loading.add(app);
    this.load(app)
      .catch((err: unknown) => {
        console.error("app_icon failed", err);
        return null;
      })
      .then((icon) => {
        this.loading.delete(app);
        this.icons.set(app, icon);
        onLoad(app);
      });
  }
}

/** Asks Rust for an app's icon. Outside Tauri there are none. */
export function loadAppIcon(app: string): Promise<string | null> {
  if (!isTauri()) {
    return Promise.resolve(null);
  }
  return invoke<string | null>("app_icon", { app });
}

/**
 * Calls `onPayload` with the running apps now and with every change. Does
 * nothing outside Tauri.
 */
export async function watchApps(onPayload: (payload: AppsPayload) => void): Promise<void> {
  if (!isTauri()) {
    return;
  }
  // Listen first so no change between the two calls is lost.
  await listen<AppsPayload>("apps-changed", (event) => onPayload(event.payload));
  onPayload(await invoke<AppsPayload>("apps_state"));
}

/** Sends `command` to Rust. */
export function sendAppsCommand(command: AppsCommand): void {
  if (!isTauri()) {
    return;
  }
  invoke("apps_command", { command }).catch((err: unknown) => {
    console.error("apps_command failed", err);
  });
}
