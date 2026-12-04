import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export interface BatteryReading {
  /** Remaining charge, from 0 to 100. */
  percent: number;
  pluggedIn: boolean;
  /** Whether it is charging right now; a full battery may be plugged in but idle. */
  charging: boolean;
}

/** Why the island pops up the battery activity. */
export type BatteryAlert = "pluggedIn" | "unplugged" | "charged" | "low" | "critical";

/** What Rust sends, as a `battery-changed` event or from `battery_state`. */
export interface BatteryPayload {
  revision: number;
  battery: BatteryReading | null;
  alert: BatteryAlert | null;
}

/** What the UI knows about the battery. */
export interface BatteryStatus {
  /** `null` if the system has no battery. */
  battery: BatteryReading | null;
  /** Revision of the payload that set `battery`. */
  revision: number;
}

export const NO_BATTERY: BatteryStatus = { battery: null, revision: -1 };

/**
 * Same level as `LOW_PERCENT` in `islet-core`: at or below it, on battery
 * power, the battery is drawn in the low colour.
 */
export const LOW_PERCENT = 20;

/**
 * Merges `payload` into `state`. Payloads may arrive out of order (the
 * initial `battery_state` reply can race the first events), so anything
 * older than what is known is ignored and `state` is returned unchanged.
 */
export function applyBatteryPayload(state: BatteryStatus, payload: BatteryPayload): BatteryStatus {
  if (payload.revision <= state.revision) {
    return state;
  }
  return { battery: payload.battery, revision: payload.revision };
}

export type BatteryTone = "charging" | "low" | "normal";

export interface BatteryLabel {
  text: string;
  tone: BatteryTone;
}

/** The text and colour the battery popup shows for `reading` and `alert`. */
export function describeBattery(reading: BatteryReading, alert: BatteryAlert | null): BatteryLabel {
  const tone: BatteryTone = reading.pluggedIn
    ? "charging"
    : reading.percent <= LOW_PERCENT
      ? "low"
      : "normal";
  return { text: alertText(reading, alert), tone };
}

function alertText(reading: BatteryReading, alert: BatteryAlert | null): string {
  switch (alert) {
    case "charged":
      return "Fully charged";
    case "low":
      return "Low battery";
    case "critical":
      return "Battery critical";
    case "unplugged":
      return "On battery";
    case "pluggedIn":
    case null:
      if (!reading.pluggedIn) {
        return "On battery";
      }
      return reading.charging ? "Charging" : "Plugged in";
  }
}

/** How long the popup for `alert` stays up, in milliseconds. Warnings stay longer. */
export function alertDuration(alert: BatteryAlert): number {
  return alert === "low" || alert === "critical" ? 5000 : 3000;
}

/**
 * Calls `onChange` with the battery now and whenever it changes, with the
 * alert when the change should pop up the island. Does nothing outside Tauri.
 */
export async function watchBattery(
  onChange: (status: BatteryStatus, alert: BatteryAlert | null) => void,
): Promise<void> {
  if (!isTauri()) {
    return;
  }
  let status = NO_BATTERY;
  const apply = (payload: BatteryPayload): void => {
    const next = applyBatteryPayload(status, payload);
    if (next !== status) {
      status = next;
      onChange(status, payload.alert);
    }
  };

  // Listen first so no change between the two calls is lost.
  await listen<BatteryPayload>("battery-changed", (event) => apply(event.payload));
  apply(await invoke<BatteryPayload>("battery_state"));
}
