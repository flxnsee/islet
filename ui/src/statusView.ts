import { networkIcon, volumeIcon } from "./icons";
import { type StatusPayload, describeNetwork, describeSound, soundWaves } from "./status";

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

  /** @param status where the marks go, beside the clock. */
  constructor(status: HTMLElement) {
    this.network = mark("net-mark", status);
    this.sound = mark("sound-mark", status);
  }

  /** Shows the latest network and sound. */
  set(status: StatusPayload): void {
    const { network, sound } = status;

    this.network.hidden = network === null;
    if (network !== null) {
      const look = describeNetwork(network);
      setMarkup(this.network, networkIcon(look.glyph, look.level, look.limited));
      const tip = network.connection === "offline" ? look.title : `${look.title}, ${look.state}`;
      this.network.dataset.tip = tip;
      this.network.setAttribute("aria-label", tip);
    }

    this.sound.hidden = sound === null;
    if (sound !== null) {
      setMarkup(this.sound, volumeIcon(soundWaves(sound), sound.muted));
      const tip = describeSound(sound);
      this.sound.dataset.tip = tip;
      this.sound.setAttribute("aria-label", tip);
    }
  }

}
