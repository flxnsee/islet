import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** An icon an app put in the tray, as Rust sends it. */
export interface TrayIcon {
  id: number;
  /** The tooltip, which may have several lines. */
  tip: string;
  /** The picture, as a `data:` URL. */
  image: string;
}

/** What Rust sends, as a `tray-changed` event or from `tray_state`. */
export interface TrayPayload {
  revision: number;
  icons: TrayIcon[];
}

export const NO_TRAY: TrayPayload = { revision: -1, icons: [] };

/** A click on a tray icon. `double` is the second click of a double click. */
export type TrayClick = "left" | "double" | "right" | "middle";

/** The radios and the screen, as Rust sends them. `null` is not there. */
export interface QuickState {
  wifi: boolean | null;
  bluetooth: boolean | null;
  /** From 0 to 100. */
  brightness: number | null;
}

export type RadioKind = "wifi" | "bluetooth";

/** A quick setting to change. */
export type QuickCommand =
  | { type: "volume"; percent: number }
  | { type: "mute"; on: boolean }
  | { type: "brightness"; percent: number }
  | { type: "radio"; kind: RadioKind; on: boolean };

/** A Wi-Fi network in range, as Rust sends it. */
export interface WifiNetwork {
  name: string;
  /** Signal strength, from 0 to 5. */
  bars: number;
  secured: boolean;
  saved: boolean;
  connected: boolean;
}

/** Whether Windows lets Islet read notifications. */
export type NotificationAccess = "allowed" | "unasked" | "denied";

/** A notification in Windows' notification center, as Rust sends it. */
export interface Notification {
  id: number;
  appName: string;
  title: string;
  text: string;
  /** The app's icon, as a `data:` URL. */
  image: string | null;
}

export interface NotificationsPayload {
  access: NotificationAccess;
  /** The newest first. */
  list: Notification[];
}

/** Something of Windows' own the island opens. */
export type SystemTool =
  | "showDesktop"
  | "taskView"
  | "fileExplorer"
  | "taskManager"
  | "settings"
  | "wifiSettings"
  | "bluetoothSettings"
  | "soundSettings"
  | "powerSettings"
  | "notificationSettings"
  | "languageSettings";

export type PowerAction = "lock" | "sleep" | "restart" | "shutDown";

/** An installed input language, as Rust sends it. */
export interface InputChoice {
  id: number;
  /** Short code, such as "ENG". */
  code: string;
  /** Full name, such as "English (United States)". */
  name: string;
  active: boolean;
}

/** A file the user opened lately in an app. */
export interface RecentFile {
  name: string;
  path: string;
}

/** Everything of Windows the island's panels read and change. */
export interface SystemCalls {
  trayClick: (id: number, click: TrayClick) => Promise<void>;
  quickState: () => Promise<QuickState>;
  quickCommand: (command: QuickCommand) => Promise<void>;
  wifiNetworks: () => Promise<WifiNetwork[]>;
  wifiConnect: (name: string) => Promise<void>;
  /** With `ask`, Windows asks the user for access first. */
  notifications: (ask: boolean) => Promise<NotificationsPayload>;
  /** `null` dismisses all of them. */
  dismiss: (id: number | null) => Promise<void>;
  openNotification: (id: number) => Promise<void>;
  openTool: (tool: SystemTool) => Promise<void>;
  power: (action: PowerAction) => Promise<void>;
  languages: () => Promise<InputChoice[]>;
  setLanguage: (id: number) => Promise<void>;
  recentFiles: (app: string) => Promise<RecentFile[]>;
  openRecent: (path: string) => Promise<void>;
}

/** Calls Rust. Outside Tauri there is nobody to answer, so it fails. */
function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  return isTauri() ? invoke<T>(command, args) : Promise.reject(new Error("not in Tauri"));
}

/** The calls, answered by Rust. A copy, so the demo can replace them. */
export function systemCalls(): SystemCalls {
  return {
    trayClick: (id, click) => call("tray_click", { id, click }),
    quickState: () => call("quick_state"),
    quickCommand: (command) => call("quick_command", { command }),
    wifiNetworks: () => call("wifi_networks"),
    wifiConnect: (name) => call("wifi_connect", { name }),
    notifications: (ask) => call("notifications_state", { ask }),
    dismiss: (id) => call("dismiss_notification", { id }),
    openNotification: (id) => call("open_notification", { id }),
    openTool: (tool) => call("open_tool", { tool }),
    power: (action) => call("power", { action }),
    languages: () => call("input_languages"),
    setLanguage: (id) => call("set_input_language", { id }),
    recentFiles: (app) => call("recent_files", { app }),
    openRecent: (path) => call("open_recent", { path }),
  };
}

/** Logs a call that failed and does nothing else about it. */
export function logFailure(what: string): (err: unknown) => void {
  return (err) => console.error(`${what} failed`, err);
}

/**
 * Merges `payload` into `state`. The first reply can race the first
 * events, so anything older than what is known is ignored.
 */
export function applyTrayPayload(state: TrayPayload, payload: TrayPayload): TrayPayload {
  return payload.revision > state.revision ? payload : state;
}

/**
 * Calls `onChange` with the tray's icons now and whenever they change.
 * Does nothing outside Tauri.
 */
export async function watchTray(onChange: (icons: TrayIcon[]) => void): Promise<void> {
  if (!isTauri()) {
    return;
  }
  let state = NO_TRAY;
  const apply = (payload: TrayPayload): void => {
    const next = applyTrayPayload(state, payload);
    if (next !== state) {
      state = next;
      onChange(state.icons);
    }
  };

  // Listen first so no change between the two calls is lost.
  await listen<TrayPayload>("tray-changed", (event) => apply(event.payload));
  apply(await invoke<TrayPayload>("tray_state"));
}
