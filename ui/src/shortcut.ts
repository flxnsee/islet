import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** The launcher's shortcut, as people read it. */
export const SHORTCUT = "Alt+Space";

/** Whether the shortcut works, or another app has it (`taken`). */
export type ShortcutState = "off" | "on" | "taken";

export interface ShortcutPayload {
  revision: number;
  state: ShortcutState;
}

/** Before Rust answers. */
export const NO_SHORTCUT: ShortcutPayload = { revision: -1, state: "off" };

/** `next`, unless it is older than what is already known. */
export function applyShortcutPayload(
  current: ShortcutPayload,
  next: ShortcutPayload,
): ShortcutPayload {
  return next.revision > current.revision ? next : current;
}

/** The Start button's tooltip: names the shortcut while it works. */
export function startTip(state: ShortcutState): string {
  return state === "on" ? `Search apps (${SHORTCUT})` : "Search apps";
}

/** What the settings say under the shortcut's switch. */
export function shortcutHint(state: ShortcutState): string {
  return state === "taken"
    ? `Another app uses ${SHORTCUT}, so a click on Start opens it`
    : "From any window, without the mouse";
}

/**
 * Calls `onPayload` with whether the shortcut works, now and whenever that
 * changes.
 *
 * Returns a function that asks again. If another app had the shortcut,
 * asking also tries to get it.
 */
export async function watchShortcut(
  onPayload: (payload: ShortcutPayload) => void,
): Promise<() => Promise<void>> {
  if (!isTauri()) {
    onPayload({ revision: 0, state: "on" });
    return async () => {};
  }
  const ask = async (): Promise<void> => {
    onPayload(await invoke<ShortcutPayload>("shortcut_state"));
  };
  // Listen first so no change between the two calls is lost.
  await listen<ShortcutPayload>("shortcut-changed", (event) => onPayload(event.payload));
  await ask();
  return ask;
}

/** Calls `onPress` each time the shortcut is pressed. */
export async function watchShortcutPress(onPress: () => void): Promise<void> {
  if (isTauri()) {
    await listen("launcher-shortcut", onPress);
  }
}
