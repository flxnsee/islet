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
  /** Whether the app can be ended without asking it. */
  canEnd: boolean;
  /** The other apps that end with it, as they run in the same process. */
  alsoEnds: string[];
}

/** A pinned app, as Rust sends it. */
export interface PinnedApp {
  /** The same key as the app's windows get, so a running pin is one icon. */
  id: string;
  name: string;
}

/** What Rust sends, as an `apps-changed` event or from `apps_state`. */
export interface AppsPayload {
  revision: number;
  apps: RunningApp[];
  /** In the order the user chose. */
  pins: PinnedApp[];
  /** The app that just started asking for attention. */
  attention: string | null;
}

export type AppsCommand =
  | { type: "click"; app: string }
  | { type: "activate"; window: number }
  | { type: "minimize"; window: number }
  | { type: "close"; window: number }
  /** A new window of a running app, or a pinned app that is not running. */
  | { type: "launch"; app: string }
  /** Pins a running app at `index` among the pins, or at the end. */
  | { type: "pin"; app: string; index?: number }
  | { type: "unpin"; app: string }
  | { type: "movePin"; app: string; index: number };

/** What the UI knows about running apps. */
export interface AppsStatus {
  apps: RunningApp[];
  pins: PinnedApp[];
  /** Revision of the payload that set `apps`. */
  revision: number;
}

export const NO_APPS: AppsStatus = { apps: [], pins: [], revision: -1 };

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
  return { apps: payload.apps, pins: payload.pins, revision: payload.revision };
}

/** The app with key `id`, if it is still running. */
export function findApp(apps: readonly RunningApp[], id: string): RunningApp | undefined {
  return apps.find((app) => app.id === id);
}

/**
 * An icon in the island's row: a pinned app, running or not, or a running
 * app that is not pinned.
 */
export interface TaskbarItem {
  id: string;
  name: string;
  pinned: boolean;
  /** The app's windows, or `null` for a pinned app that is not running. */
  app: RunningApp | null;
}

/**
 * The row of icons, the way the taskbar lays it out: pinned apps first in
 * the order the user chose, then running apps that are not pinned in the
 * order they appeared.
 */
export function taskbarItems(
  pins: readonly PinnedApp[],
  apps: readonly RunningApp[],
): TaskbarItem[] {
  const pinned = new Set(pins.map((pin) => pin.id));
  const items: TaskbarItem[] = pins.map((pin) => {
    const app = findApp(apps, pin.id) ?? null;
    return { id: pin.id, name: app?.name ?? pin.name, pinned: true, app };
  });
  for (const app of apps) {
    if (!pinned.has(app.id)) {
      items.push({ id: app.id, name: app.name, pinned: false, app });
    }
  }
  return items;
}

/** The item with key `id`, if it is in the row. */
export function findItem(items: readonly TaskbarItem[], id: string): TaskbarItem | undefined {
  return items.find((item) => item.id === id);
}

/** The tooltip for an icon in the row. */
export function itemTooltip(item: TaskbarItem): string {
  return item.app === null ? item.name : appTooltip(item.app);
}

/**
 * What dropping the icon `id` at position `to` of the row asks for, or
 * `null` if nothing changes. Pinned apps move among the pins and never
 * past them; a running app dropped among the pins (or right after them)
 * is pinned there. Running apps that are not pinned keep the order they
 * appeared in.
 *
 * @param to the icon's position in the row after the drop, counting
 *   from 0 with the icon itself taken out.
 */
export function dropCommand(
  items: readonly TaskbarItem[],
  id: string,
  to: number,
): AppsCommand | null {
  const from = items.findIndex((item) => item.id === id);
  const item = items[from];
  if (item === undefined) {
    return null;
  }
  const pinCount = items.filter((i) => i.pinned).length;
  if (item.pinned) {
    const index = Math.min(Math.max(to, 0), pinCount - 1);
    return index === from ? null : { type: "movePin", app: id, index };
  }
  if (to < from && to <= pinCount) {
    return { type: "pin", app: id, index: Math.max(to, 0) };
  }
  return null;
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

/** What ending `app` costs, for its button to ask before it does. */
export function endQuestion(app: RunningApp): string {
  const others = app.alsoEnds;
  if (others.length === 0) {
    return "Sure? Unsaved work is lost";
  }
  return `Sure? Also ends ${others.length === 1 ? others[0] : `${others.length} other apps`}`;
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

/** How long after finding no icon for an app to look again, in milliseconds. */
export const ICON_RETRY = 30_000;

/** The shell draws one icon at a time. Keep one more in flight to hide
 * the round trip without making a blocking Rust task for every row. */
const ICON_CONCURRENCY = 2;
type IconListener = (app: string) => void;

/** Share icons between the taskbar and visible search results. */
export class IconCache {
  private readonly load: (app: string) => Promise<string | null>;
  private readonly icons = new Map<string, string | null>();
  private readonly missed = new Map<string, number>();
  private readonly queued = new Map<string, Set<IconListener>>();
  private readonly loading = new Map<string, Set<IconListener>>();
  private readonly visible = { taskbar: new Set<string>(), launcher: new Set<string>() };

  constructor(load: (app: string) => Promise<string | null>) {
    this.load = load;
  }

  /** Forget closed apps and skip requests scrolled out of view. A load
   * already in progress can still be reused if its row comes back. */
  setVisible(view: "taskbar" | "launcher", ids: string[]): void {
    this.visible[view] = new Set(ids);
    const needed = (id: string): boolean =>
      this.visible.taskbar.has(id) || this.visible.launcher.has(id);
    for (const id of this.icons.keys()) {
      if (!needed(id)) {
        this.icons.delete(id);
        this.missed.delete(id);
      }
    }
    for (const id of this.queued.keys()) {
      if (!needed(id)) this.queued.delete(id);
    }
    for (const [id, listeners] of this.loading) {
      if (!needed(id)) listeners.clear();
    }
  }

  /** The icon if loaded: a URL, null if missing, undefined if unknown. */
  get(app: string): string | null | undefined {
    return this.icons.get(app);
  }

  request(app: string, onLoad: IconListener): void {
    const missed = this.missed.get(app) ?? Number.NEGATIVE_INFINITY;
    if (typeof this.icons.get(app) === "string" || performance.now() - missed < ICON_RETRY) {
      return;
    }
    const listeners = this.loading.get(app) ?? this.queued.get(app);
    if (listeners !== undefined) {
      listeners.add(onLoad);
      return;
    }
    this.queued.set(app, new Set([onLoad]));
    this.pump();
  }

  private pump(): void {
    if (this.loading.size >= ICON_CONCURRENCY) return;
    const next = this.queued.entries().next();
    if (next.done) return;
    const [app, listeners] = next.value;
    this.queued.delete(app);
    this.loading.set(app, listeners);
    this.load(app)
      .catch((err: unknown) => {
        console.error("app_icon failed", err);
        return null;
      })
      .then((icon) => {
        this.loading.delete(app);
        this.pump();
        if (listeners.size === 0) return;
        const known = this.icons.get(app);
        this.icons.set(app, icon);
        if (icon === null) {
          this.missed.set(app, performance.now());
        } else {
          this.missed.delete(app);
        }
        if (icon !== known) {
          for (const notify of listeners) notify(app);
        }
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

/** Ends the running app `app` at once. Fails if Windows does not allow it. */
export async function endApp(app: string): Promise<void> {
  if (isTauri()) {
    await invoke("end_app", { app });
  }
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
