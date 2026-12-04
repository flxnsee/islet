import { type BatteryAlert, type BatteryReading, describeBattery } from "./battery";

const BOLT =
  '<svg viewBox="0 0 10 14" aria-hidden="true"><path d="M6 0 0 8h4l-1 6 7-8H6z"/></svg>';

function element<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className: string,
  parent: HTMLElement,
): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  el.className = className;
  parent.append(el);
  return el;
}

/**
 * The battery popup inside the pill's banner shape: a status label on the
 * left, the charge and a battery icon on the right.
 *
 * It only shows while the pill has `data-banner="battery"`; CSS handles
 * that, so updates while hidden just keep the content current.
 */
export class BatteryView {
  private readonly root: HTMLElement;
  private readonly label: HTMLElement;
  private readonly percent: HTMLElement;
  private readonly level: HTMLElement;
  private reading: BatteryReading | null = null;
  private alert: BatteryAlert | null = null;

  /** @param pill the pill element; the view adds itself as a child. */
  constructor(pill: HTMLElement) {
    this.root = element("div", "battery", pill);
    this.root.setAttribute("role", "status");
    this.label = element("span", "battery-label", this.root);
    const right = element("div", "battery-right", this.root);
    this.percent = element("span", "battery-percent", right);
    const icon = element("div", "battery-icon", right);
    icon.setAttribute("aria-hidden", "true");
    this.level = element("div", "battery-level", icon);
    const bolt = element("div", "battery-bolt", icon);
    bolt.innerHTML = BOLT;
  }

  /** Updates the reading, keeping the alert the popup was opened for. */
  setReading(reading: BatteryReading | null): void {
    this.reading = reading;
    this.render();
  }

  /** Sets why the popup is showing; its label follows from it. */
  setAlert(alert: BatteryAlert | null): void {
    this.alert = alert;
    this.render();
  }

  private render(): void {
    const reading = this.reading;
    if (reading === null) {
      return;
    }
    const { text, tone } = describeBattery(reading, this.alert);
    setText(this.label, text);
    setText(this.percent, `${reading.percent}%`);
    this.root.dataset.tone = tone;
    this.root.classList.toggle("is-plugged", reading.pluggedIn);
    this.level.style.width = `${reading.percent}%`;
  }
}

function setText(el: HTMLElement, text: string): void {
  if (el.textContent !== text) {
    el.textContent = text;
  }
}
