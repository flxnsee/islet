import { networkIcon } from "./icons";
import { type StatusPayload, describeNetwork } from "./status";

/**
 * The network mark beside the clock, as on the taskbar: Wi-Fi arcs,
 * cellular bars or a screen for a wired connection, faded without
 * internet.
 */
export class StatusView {
  private readonly network: HTMLElement;

  /** @param status where the mark goes, beside the clock. */
  constructor(status: HTMLElement) {
    this.network = document.createElement("span");
    this.network.className = "net-mark";
    this.network.hidden = true;
    status.append(this.network);
  }

  /** Shows the latest network. */
  set(status: StatusPayload): void {
    const { network } = status;
    this.network.hidden = network === null;
    if (network === null) {
      return;
    }
    const look = describeNetwork(network);
    const markup = networkIcon(look.glyph, look.level, look.limited);
    if (this.network.innerHTML !== markup) {
      this.network.innerHTML = markup;
    }
    const tip = network.connection === "offline" ? look.title : `${look.title}, ${look.state}`;
    this.network.dataset.tip = tip;
    this.network.setAttribute("aria-label", tip);
  }
}
