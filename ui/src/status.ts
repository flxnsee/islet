import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { BatteryReading } from "./battery";

/** How the PC reaches the network. */
export type Connection = "offline" | "wifi" | "ethernet" | "cellular" | "other";

/** The network connection, as Rust sends it. */
export interface NetworkReading {
  connection: Connection;
  /** Whether it reaches the internet, not only the local network. */
  internet: boolean;
  /** Signal strength of a wireless connection, from 0 to 5. */
  bars: number | null;
  /** The network's name, such as the Wi-Fi network. */
  name: string | null;
}

/** The master volume, as Rust sends it. */
export interface SoundReading {
  /** From 0 to 100. */
  percent: number;
  muted: boolean;
}

/** The input language of the window in front, as Rust sends it. */
export interface InputLanguage {
  /** Short code, such as "ENG". */
  code: string;
  /** Full name, such as "English (United States)". */
  name: string;
}

/** What Rust sends, as a `status-changed` event or from `status_state`. */
export interface StatusPayload {
  revision: number;
  /** `null` until the network is first read. */
  network: NetworkReading | null;
  /** `null` without an output device. */
  sound: SoundReading | null;
  /** `null` while only one keyboard layout is installed. */
  language: InputLanguage | null;
}

export const NO_STATUS: StatusPayload = { revision: -1, network: null, sound: null, language: null };

/** A Windows panel the island can open. */
export type ShellPanel = "quickSettings" | "notifications" | "hiddenIcons" | "inputSwitcher";

/** Most signal bars Windows reports, as `MAX_BARS` in `islet-core`. */
const MAX_BARS = 5;

/**
 * Merges `payload` into `state`. The initial `status_state` reply can race
 * the first events, so anything older than what is known is ignored and
 * `state` is returned unchanged.
 */
export function applyStatusPayload(state: StatusPayload, payload: StatusPayload): StatusPayload {
  return payload.revision > state.revision ? payload : state;
}

/** How the network mark looks. */
export interface NetworkLook {
  /** Which glyph to draw. */
  glyph: "wifi" | "cellular" | "wired" | "offline";
  /** Signal level for the wireless glyphs, from 0 to 3. */
  level: number;
  /** Drawn faded with a small warning when there is no internet. */
  limited: boolean;
  /** Short state, such as "Connected". */
  state: string;
  /** The network's name, or what kind it is. */
  title: string;
}

/** Turns 0 to 5 signal bars into the 0 to 3 arcs the Wi-Fi glyph has. */
export function signalLevel(bars: number | null): number {
  if (bars === null) {
    return 3;
  }
  const clamped = Math.min(Math.max(bars, 0), MAX_BARS);
  return Math.round((clamped / MAX_BARS) * 3);
}

const KIND_NAMES: Record<Connection, string> = {
  offline: "Not connected",
  wifi: "Wi-Fi",
  ethernet: "Ethernet",
  cellular: "Cellular",
  other: "Network",
};

/** Picks the glyph and words for `network`. */
export function describeNetwork(network: NetworkReading): NetworkLook {
  if (network.connection === "offline") {
    return { glyph: "offline", level: 0, limited: true, state: "No internet", title: "Not connected" };
  }
  const glyph =
    network.connection === "wifi" ? "wifi" : network.connection === "cellular" ? "cellular" : "wired";
  return {
    glyph,
    level: signalLevel(network.bars),
    limited: !network.internet,
    state: network.internet ? "Connected" : "No internet",
    title: network.name ?? KIND_NAMES[network.connection],
  };
}

/** Sound waves for the speaker glyph, from 0 to 3, as the volume popup draws them. */
export function soundWaves(sound: SoundReading): number {
  if (sound.muted || sound.percent <= 0) {
    return 0;
  }
  if (sound.percent < 34) {
    return 1;
  }
  return sound.percent < 67 ? 2 : 3;
}

/** The sound as words, such as "Volume 40%" or "Muted". */
export function describeSound(sound: SoundReading): string {
  return sound.muted ? "Muted" : `Volume ${Math.round(sound.percent)}%`;
}

/** One tile of the clock's dropdown. */
export interface StatusTile {
  kind: "network" | "sound" | "battery";
  /** Big text, such as the network name or "40%". */
  title: string;
  /** Small text under it. */
  detail: string;
}

/** The tiles the clock's dropdown shows, leaving out what is not known. */
export function statusTiles(
  network: NetworkReading | null,
  sound: SoundReading | null,
  battery: BatteryReading | null,
): StatusTile[] {
  const tiles: StatusTile[] = [];
  if (network !== null) {
    const look = describeNetwork(network);
    tiles.push({ kind: "network", title: look.title, detail: look.state });
  }
  if (sound !== null) {
    tiles.push({
      kind: "sound",
      title: sound.muted ? "Muted" : `${Math.round(sound.percent)}%`,
      detail: "Sound",
    });
  }
  if (battery !== null) {
    tiles.push({
      kind: "battery",
      title: `${battery.percent}%`,
      detail: battery.charging ? "Charging" : battery.pluggedIn ? "Plugged in" : "Battery",
    });
  }
  return tiles;
}

/**
 * Calls `onChange` with the network, sound and input language now and
 * whenever they change. Does nothing outside Tauri.
 */
export async function watchStatus(onChange: (status: StatusPayload) => void): Promise<void> {
  if (!isTauri()) {
    return;
  }
  let status = NO_STATUS;
  const apply = (payload: StatusPayload): void => {
    const next = applyStatusPayload(status, payload);
    if (next !== status) {
      status = next;
      onChange(status);
    }
  };

  // Listen first so no change between the two calls is lost.
  await listen<StatusPayload>("status-changed", (event) => apply(event.payload));
  apply(await invoke<StatusPayload>("status_state"));
}

/** Opens a Windows panel, such as quick settings. */
export function openPanel(panel: ShellPanel): void {
  if (!isTauri()) {
    return;
  }
  invoke("open_panel", { panel }).catch((err: unknown) => {
    console.error("open_panel failed", err);
  });
}
