import type { BatteryReading } from "./battery";
import { LOW_PERCENT } from "./battery";
import { batteryIcon, networkIcon, volumeIcon } from "./icons";
import {
  NO_STATUS,
  type StatusPayload,
  type StatusTile,
  describeNetwork,
  describeSound,
  soundWaves,
  statusTiles,
} from "./status";

/** A tile of the clock's dropdown, with its glyph. */
export interface DrawnTile extends StatusTile {
  /** SVG markup. */
  icon: string;
}

function mark(className: string, parent: HTMLElement): HTMLElement {
  const el = document.createElement("span");
  el.className = className;
  el.hidden = true;
  parent.append(el);
  return el;
}

function setMarkup(el: HTMLElement, markup: string): void {
  if (el.innerHTML !== markup) {
    el.innerHTML = markup;
  }
}

/**
 * The network and sound marks beside the clock, as on the taskbar: Wi-Fi
 * arcs, cellular bars or a screen for a wired connection, faded without
 * internet, and a speaker with its waves.
 */
export class StatusView {
  private readonly network: HTMLElement;
  private readonly sound: HTMLElement;
  private status: StatusPayload = NO_STATUS;
  private shown = true;

  /** @param status where the marks go, beside the clock. */
  constructor(status: HTMLElement) {
    this.network = mark("net-mark", status);
    this.sound = mark("sound-mark", status);
  }

  /** Whether the marks show beside the clock. */
  setShown(shown: boolean): void {
    this.shown = shown;
    this.set(this.status);
  }

  /** Shows the latest network and sound. */
  set(status: StatusPayload): void {
    this.status = status;
    const { network, sound } = status;

    this.network.hidden = network === null || !this.shown;
    if (network !== null) {
      const look = describeNetwork(network);
      setMarkup(this.network, networkIcon(look.glyph, look.level, look.limited));
      const tip = network.connection === "offline" ? look.title : `${look.title}, ${look.state}`;
      this.network.dataset.tip = tip;
      this.network.setAttribute("aria-label", tip);
    }

    this.sound.hidden = sound === null || !this.shown;
    if (sound !== null) {
      setMarkup(this.sound, volumeIcon(soundWaves(sound), sound.muted));
      const tip = describeSound(sound);
      this.sound.dataset.tip = tip;
      this.sound.setAttribute("aria-label", tip);
    }
  }

  /** The tiles for the clock's dropdown, with the battery's if there is one. */
  tiles(battery: BatteryReading | null): DrawnTile[] {
    const { network, sound } = this.status;
    return statusTiles(network, sound, battery).map((tile) => {
      switch (tile.kind) {
        case "network": {
          const look = network === null ? null : describeNetwork(network);
          const icon = look === null ? "" : networkIcon(look.glyph, look.level, look.limited);
          return { ...tile, icon };
        }
        case "sound":
          return {
            ...tile,
            icon: sound === null ? "" : volumeIcon(soundWaves(sound), sound.muted),
          };
        case "battery": {
          const low = battery !== null && !battery.pluggedIn && battery.percent <= LOW_PERCENT;
          const icon =
            battery === null ? "" : batteryIcon(battery.percent, battery.charging, low);
          return { ...tile, icon };
        }
      }
    });
  }
}
