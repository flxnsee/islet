import { type BatteryReading, LOW_PERCENT } from "./battery";
import { button, element, listRow, setMarkup } from "./dom";
import type { Dropdown } from "./dropdown";
import { batteryIcon, icon, networkIcon, volumeIcon } from "./icons";
import type { Level } from "./level";
import {
  LatestOnly,
  SliderFeedback,
  type TileLook,
  batteryTile,
  canJoin,
  wirelessOff,
  litRadios,
  networkDetail,
  radiosToRestore,
  wifiTile,
} from "./quick";
import {
  NO_STATUS,
  type StatusPayload,
  describeNetwork,
  describeSound,
  signalLevel,
  soundWaves,
} from "./status";
import {
  type QuickState,
  type RadioKind,
  type SystemCalls,
  type SystemTool,
  type WifiNetwork,
  logFailure,
} from "./system";

/** Dropdown keys: the quick settings, and the Wi-Fi networks. */
const QUICK = "quick";
const NETWORKS = "networks";

/** Listing networks also starts a search, which takes about this long. */
const SEARCH_DURATION = 3500;

const NO_QUICK: QuickState = { wifi: null, bluetooth: null, brightness: null };

/** A slider with its button and number. */
interface Slide {
  button: HTMLButtonElement;
  input: HTMLInputElement;
  set: (percent: number) => void;
}

/** A tile that shows a setting. */
interface Tile {
  root: HTMLButtonElement;
  glyph: HTMLElement;
  title: HTMLElement;
  detail: HTMLElement;
}

/** The pieces of the open quick settings. */
interface Pieces {
  wifi: Tile | null;
  bluetooth: Tile | null;
  wireless: Tile | null;
  battery: Tile | null;
  sound: Slide | null;
  brightness: Slide | null;
}

/**
 * Quick settings under the status marks: Wi-Fi, Bluetooth, the combined switch
 * and the battery as tiles, the sound and the screen's brightness as
 * sliders, and the Wi-Fi networks in range.
 *
 * Only what this PC has is shown. The tiles and sliders are changed in
 * place as readings come in, so a slider can be dragged meanwhile.
 */
export class QuickView {
  private readonly button: HTMLElement;
  private readonly dropdown: Dropdown;
  private readonly calls: SystemCalls;
  private status: StatusPayload = NO_STATUS;
  private battery: BatteryReading | null = null;
  private quick: QuickState = NO_QUICK;
  private pieces: Pieces | null = null;
  /** The radios the combined switch turned off. */
  private before: RadioKind[] = [];
  private networks: WifiNetwork[] | null = null;
  private networksFailed = false;
  private joining: string | null = null;
  private scan = 0;
  private stateRequest = 0;
  /** How many times the brightness changed, here or elsewhere. */
  private brightnessChanges = 0;
  private searchTimer: ReturnType<typeof setTimeout> | undefined;
  private anchor: HTMLElement;
  private readonly volume: LatestOnly<number>;
  private readonly screen: LatestOnly<number>;

  /** @param opener the button with the status marks. */
  constructor(opener: HTMLElement, dropdown: Dropdown, calls: SystemCalls) {
    this.button = opener;
    this.anchor = opener;
    this.dropdown = dropdown;
    this.calls = calls;
    this.volume = new LatestOnly((percent) => calls.quickCommand({ type: "volume", percent }));
    this.screen = new LatestOnly((percent) => calls.quickCommand({ type: "brightness", percent }));
    opener.addEventListener("click", () => this.toggle(opener));
  }

  /** Whether the quick settings are open, and show changes themselves. */
  get isOpen(): boolean {
    return this.dropdown.key === QUICK;
  }

  /** Whether the status marks show, and so the way in. */
  get reachable(): boolean {
    return getComputedStyle(this.button).display !== "none";
  }

  /** Opens under `anchor`, or closes. */
  toggle(anchor: HTMLElement): void {
    const key = this.dropdown.key;
    if (key === QUICK || key === NETWORKS) {
      this.dropdown.close();
      return;
    }
    this.anchor = anchor;
    this.open();
  }

  /** Shows the latest network and sound. */
  setStatus(status: StatusPayload): void {
    this.status = status;
    this.update();
  }

  setBattery(battery: BatteryReading | null): void {
    this.battery = battery;
    this.update();
  }

  /** Follows a change of the brightness made elsewhere, such as a key. */
  setLevel(level: Level): void {
    if (level.kind === "brightness" && this.quick.brightness !== null) {
      this.setBrightness(level.percent);
      this.update();
    }
  }

  private open(): void {
    this.dropdown.open(QUICK, this.anchor, this.signature(), (el) => this.fill(el), {
      onClose: () => {
        this.pieces = null;
      },
    });
    this.load();
  }

  private load(): void {
    const request = ++this.stateRequest;
    const changes = this.brightnessChanges;
    this.calls
      .quickState()
      .then((quick) => {
        if (request !== this.stateRequest) return;
        // A change in the meantime knows the brightness better.
        const { brightness } = changes === this.brightnessChanges ? quick : this.quick;
        this.quick = { ...quick, brightness };
        this.update();
      })
      .catch(logFailure("quick_state"));
  }

  private setBrightness(percent: number): void {
    this.brightnessChanges++;
    this.quick = { ...this.quick, brightness: percent };
  }

  /** What there is to show, whatever its state. */
  private signature(): string {
    const { wifi, bluetooth, brightness } = this.quick;
    return JSON.stringify([
      wifi !== null,
      bluetooth !== null,
      brightness !== null,
      this.battery !== null,
      this.status.sound !== null,
    ]);
  }

  /** Brings the open quick settings up to date. */
  private update(): void {
    if (this.isOpen) {
      this.dropdown.refresh(this.signature(), (el) => this.fill(el));
      this.draw();
    }
  }

  /* ---------- Tiles and sliders ---------- */

  private fill(el: HTMLElement): void {
    const { wifi, bluetooth, brightness } = this.quick;
    const tiles = element("div", "toggles", el);
    const pieces: Pieces = {
      wifi: null,
      bluetooth: null,
      wireless: null,
      battery: null,
      sound: null,
      brightness: null,
    };
    if (wifi !== null) {
      const tile = this.tile(tiles, "sky", () => this.setRadio("wifi", this.quick.wifi !== true));
      const more = element("span", "more", tile.root);
      more.innerHTML = icon("chevronRight");
      more.title = "Networks";
      more.setAttribute("role", "button");
      more.setAttribute("aria-label", "Wi-Fi networks");
      more.addEventListener("click", (event) => {
        event.stopPropagation();
        this.openNetworks();
      });
      pieces.wifi = tile;
    }
    if (bluetooth !== null) {
      pieces.bluetooth = this.tile(tiles, "lilac", () =>
        this.setRadio("bluetooth", this.quick.bluetooth !== true),
      );
    }
    if (wifi !== null && bluetooth !== null) {
      pieces.wireless = this.tile(tiles, "apricot", () => this.toggleWireless());
      pieces.wireless.root.classList.add("wireless");
    }
    if (this.battery !== null) {
      pieces.battery = this.tile(tiles, "mint", () => this.tool("powerSettings"));
    }
    if (tiles.childElementCount === 0) {
      tiles.remove();
    }

    if (this.status.sound !== null) {
      pieces.sound = this.slide(el, "Volume", (percent) => this.volume.push(percent));
      pieces.sound.button.addEventListener("click", () => {
        const on = this.status.sound?.muted !== true;
        this.calls.quickCommand({ type: "mute", on }).catch(logFailure("quick_command"));
      });
      pieces.sound.button.addEventListener("contextmenu", (event) => {
        event.preventDefault();
        this.tool("soundSettings");
      });
    }
    if (brightness !== null) {
      pieces.brightness = this.slide(el, "Brightness", (percent) => {
        this.setBrightness(percent);
        this.screen.push(percent);
      });
      pieces.brightness.button.innerHTML = icon("sun");
      pieces.brightness.button.disabled = true;
    }

    const actions = element("div", "actions", el);
    const sound = button("", actions);
    sound.innerHTML = `${icon("speaker")}<span>Sound</span>`;
    sound.title = "Choose what plays and records sound";
    sound.addEventListener("click", () => this.tool("soundSettings"));
    const settings = button("", actions);
    settings.innerHTML = `${icon("gear")}<span>Windows settings</span>`;
    settings.addEventListener("click", () => this.tool("settings"));

    this.pieces = pieces;
    this.draw();
  }

  /** Puts the latest readings into the tiles and sliders. */
  private draw(): void {
    const pieces = this.pieces;
    if (pieces === null) {
      return;
    }
    const { network, sound } = this.status;
    if (pieces.wifi !== null) {
      const on = this.quick.wifi === true;
      const look = network?.connection === "wifi" ? describeNetwork(network) : null;
      const glyph =
        on && look !== null
          ? networkIcon(look.glyph, look.level, look.limited)
          : networkIcon(on ? "wifi" : "offline", on ? 3 : 0, false);
      drawTile(pieces.wifi, wifiTile(on, network), glyph);
    }
    if (pieces.bluetooth !== null) {
      const on = this.quick.bluetooth === true;
      drawTile(pieces.bluetooth, { title: "Bluetooth", detail: on ? "On" : "Off", on }, icon("bluetooth"));
    }
    if (pieces.wireless !== null) {
      const active = litRadios(this.quick);
      const detail = active.length === 1
        ? (active[0] === "wifi" ? "Wi-Fi only" : "Bluetooth only")
        : (active.length === 2 ? "Both on" : "Both off");
      drawTile(pieces.wireless, { title: "Wi-Fi + Bluetooth", detail, on: active.length > 0 }, icon("sliders"));
    }
    if (pieces.battery !== null && this.battery !== null) {
      const low = !this.battery.pluggedIn && this.battery.percent <= LOW_PERCENT;
      const glyph = batteryIcon(this.battery.percent, this.battery.charging, low);
      drawTile(pieces.battery, batteryTile(this.battery), glyph);
    }
    if (pieces.sound !== null && sound !== null) {
      pieces.sound.set(sound.percent);
      setMarkup(pieces.sound.button, volumeIcon(soundWaves(sound), sound.muted));
      pieces.sound.button.title = sound.muted ? "Unmute" : "Mute";
      pieces.sound.input.setAttribute("aria-valuetext", describeSound(sound));
    }
    if (pieces.brightness !== null && this.quick.brightness !== null) {
      pieces.brightness.set(this.quick.brightness);
    }
  }

  private tile(parent: HTMLElement, tint: string, onClick: () => void): Tile {
    const root = button("toggle", parent);
    root.dataset.tint = tint;
    const glyph = element("span", "glyph", root);
    const text = element("span", "text", root);
    const title = element("b", "", text);
    const detail = element("span", "", text);
    root.addEventListener("click", onClick);
    return { root, glyph, title, detail };
  }

  private slide(parent: HTMLElement, label: string, onInput: (percent: number) => void): Slide {
    const root = element("div", "slide", parent);
    const opener = button("", root);
    const input = element("input", "", root);
    input.type = "range";
    input.min = "0";
    input.max = "100";
    input.setAttribute("aria-label", label);
    const number = element("span", "num", root);
    const show = (percent: number): void => {
      input.style.setProperty("--at", `${percent}%`);
      number.textContent = String(percent);
    };
    const feedback = new SliderFeedback((value) => {
      const percent = Math.round(value);
      input.value = String(percent);
      show(percent);
    });
    input.addEventListener("input", () => {
      feedback.edited();
      const percent = Number(input.value);
      show(percent);
      onInput(percent);
    });
    input.addEventListener("pointerdown", () => feedback.hold());
    const release = (): void => feedback.release();
    input.addEventListener("pointerup", release);
    input.addEventListener("pointercancel", release);
    input.addEventListener("lostpointercapture", release);
    return {
      button: opener,
      input,
      set: (value) => feedback.read(value),
    };
  }

  private tool(tool: SystemTool): void {
    this.dropdown.close();
    this.calls.openTool(tool).catch(logFailure("open_tool"));
  }

  /* ---------- Radios ---------- */

  private setRadio(kind: RadioKind, on: boolean): void {
    this.setRadios([kind], on);
  }

  private toggleWireless(): void {
    if (wirelessOff(this.quick)) {
      this.setRadios(radiosToRestore(this.quick, this.before), true);
    } else {
      this.before = litRadios(this.quick);
      this.setRadios(this.before, false);
    }
  }

  /** Shows the radios switched right away, then what really came of it. */
  private setRadios(kinds: RadioKind[], on: boolean): void {
    ++this.stateRequest;
    for (const kind of kinds) {
      this.quick = { ...this.quick, [kind]: on };
    }
    this.update();
    void Promise.allSettled(
      kinds.map((kind) =>
        this.calls.quickCommand({ type: "radio", kind, on }).catch(logFailure("quick_command")),
      ),
    ).then(() => this.load());
  }

  /* ---------- Wi-Fi networks ---------- */

  private openNetworks(): void {
    this.networks = null;
    this.networksFailed = false;
    this.joining = null;
    this.dropdown.open(NETWORKS, this.anchor, this.networksSignature(), (el) => this.fillNetworks(el), {
      onClose: () => {
        ++this.scan;
        clearTimeout(this.searchTimer);
      },
    });
    this.listNetworks(true);
  }

  /** Lists the networks in range; with `again`, also once the search is done. */
  private listNetworks(again: boolean): void {
    const scan = ++this.scan;
    clearTimeout(this.searchTimer);
    if (again) {
      this.searchTimer = setTimeout(() => this.listNetworks(false), SEARCH_DURATION);
    }
    if (this.dropdown.key !== NETWORKS) {
      return;
    }
    this.calls
      .wifiNetworks()
      .then((networks) => {
        if (scan !== this.scan) return;
        this.networks = networks;
        this.networksFailed = false;
      })
      .catch((err: unknown) => {
        if (scan !== this.scan) return;
        this.networksFailed = true;
        logFailure("wifi_networks")(err);
      })
      .finally(() => {
        if (scan !== this.scan) return;
        if (!again) {
          this.joining = null;
        }
        this.refreshNetworks();
      });
  }

  private networksSignature(): string {
    return JSON.stringify([this.networks, this.networksFailed, this.joining]);
  }

  private refreshNetworks(): void {
    if (this.dropdown.key === NETWORKS) {
      this.dropdown.refresh(this.networksSignature(), (el) => this.fillNetworks(el));
    }
  }

  private fillNetworks(el: HTMLElement): void {
    const head = element("div", "cap-row networks", el);
    const back = button("", head);
    back.innerHTML = icon("chevronLeft");
    back.setAttribute("aria-label", "Back");
    back.addEventListener("click", () => this.open());
    element("span", "", head).textContent = "Networks";
    const more = button("", head);
    more.textContent = "More";
    more.setAttribute("aria-label", "Windows' Wi-Fi settings");
    more.addEventListener("click", () => this.tool("wifiSettings"));

    const networks = this.networks ?? [];
    for (const network of networks) {
      const detail = this.joining === network.name ? "Connecting…" : networkDetail(network);
      const glyph = networkIcon("wifi", signalLevel(network.bars), false);
      const row = listRow(el, glyph, network.name, () => this.join(network), detail);
      row.classList.toggle("is-on", network.connected);
    }
    if (networks.length === 0) {
      const empty = element("div", "empty", el);
      empty.textContent = this.networksFailed
        ? "Windows did not list the networks. Letting apps know your location in its settings may help."
        : this.networks === null
          ? "Looking for networks…"
          : "No networks in range";
    }
  }

  private join(network: WifiNetwork): void {
    if (network.connected) {
      return;
    }
    if (!canJoin(network)) {
      this.tool("wifiSettings");
      return;
    }
    clearTimeout(this.searchTimer);
    const scan = ++this.scan;
    this.joining = network.name;
    this.refreshNetworks();
    this.calls
      .wifiConnect(network.name)
      .catch(logFailure("wifi_connect"))
      .finally(() => {
        if (scan === this.scan) this.listNetworks(true);
      });
  }
}

function drawTile(tile: Tile, look: TileLook, glyph: string): void {
  setMarkup(tile.glyph, glyph);
  tile.title.textContent = look.title;
  tile.detail.textContent = look.detail;
  tile.root.classList.toggle("is-on", look.on);
  tile.root.setAttribute("aria-pressed", String(look.on));
}
