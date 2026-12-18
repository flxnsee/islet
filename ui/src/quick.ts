import type { BatteryReading } from "./battery";
import { type NetworkReading, describeNetwork } from "./status";
import type { QuickState, RadioKind, WifiNetwork } from "./system";

/** What a tile of the quick settings says. */
export interface TileLook {
  title: string;
  detail: string;
  on: boolean;
}

/** The Wi-Fi tile, naming the network it is connected to. */
export function wifiTile(on: boolean, network: NetworkReading | null): TileLook {
  if (!on) {
    return { title: "Wi-Fi", detail: "Off", on };
  }
  if (network === null || network.connection !== "wifi") {
    return { title: "Wi-Fi", detail: "Not connected", on };
  }
  const look = describeNetwork(network);
  return { title: look.title, detail: look.state, on };
}

/** The battery tile. */
export function batteryTile(battery: BatteryReading): TileLook {
  return {
    title: `${battery.percent}%`,
    detail: battery.charging ? "Charging" : battery.pluggedIn ? "Plugged in" : "On battery",
    on: battery.charging,
  };
}

const RADIOS: RadioKind[] = ["wifi", "bluetooth"];

/** The radios this PC has. */
export function knownRadios(state: QuickState): RadioKind[] {
  return RADIOS.filter((kind) => state[kind] !== null);
}

/** The radios that are on. */
export function litRadios(state: QuickState): RadioKind[] {
  return RADIOS.filter((kind) => state[kind] === true);
}

/** Whether all supported Wi-Fi and Bluetooth radios are off. */
export function wirelessOff(state: QuickState): boolean {
  return knownRadios(state).length > 0 && litRadios(state).length === 0;
}

/**
 * The radios to restore with the combined switch: those that were on
 * before it, or all of them if none is remembered.
 */
export function radiosToRestore(state: QuickState, before: RadioKind[]): RadioKind[] {
  const known = knownRadios(state);
  const back = before.filter((kind) => known.includes(kind));
  return back.length > 0 ? back : known;
}

/** The small word at the end of a network's row. */
export function networkDetail(network: WifiNetwork): string {
  if (network.connected) {
    return "Connected";
  }
  if (network.saved) {
    return "Saved";
  }
  return network.secured ? "Locked" : "Open";
}

/**
 * Whether the island can join `network`. A locked network it has never
 * joined needs a password, which is left to Windows' own settings.
 */
export function canJoin(network: WifiNetwork): boolean {
  return network.saved || !network.secured;
}

/**
 * Sends only the latest of the values it is given, one at a time, so
 * dragging a slider cannot pile up changes that take a while each.
 */
export class LatestOnly<T> {
  private readonly send: (value: T) => Promise<void>;
  private busy = false;
  private waiting: { value: T } | null = null;

  constructor(send: (value: T) => Promise<void>) {
    this.send = send;
  }

  push(value: T): void {
    if (this.busy) {
      this.waiting = { value };
      return;
    }
    this.busy = true;
    void this.send(value)
      .catch((err: unknown) => console.error("a quick setting did not change", err))
      .finally(() => {
        this.busy = false;
        const next = this.waiting;
        this.waiting = null;
        if (next !== null) {
          this.push(next.value);
        }
      });
  }
}

/** Defer device feedback during a drag and replay the last reading once it settles. */
export class SliderFeedback {
  private held = false;
  private timer?: ReturnType<typeof setTimeout>;
  private pending?: number;

  constructor(private readonly show: (value: number) => void) {}

  hold(): void {
    this.held = true;
    clearTimeout(this.timer);
    this.timer = undefined;
  }

  edited(): void {
    this.pending = undefined;
    if (!this.held) this.settle();
  }

  release(): void {
    if (!this.held) return;
    this.held = false;
    this.settle();
  }

  read(value: number): void {
    if (this.held || this.timer !== undefined) this.pending = value;
    else this.show(value);
  }

  private settle(): void {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      this.timer = undefined;
      if (this.pending !== undefined) this.show(this.pending);
      this.pending = undefined;
    }, 600);
  }
}
