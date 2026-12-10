import {
  type BatteryAlert,
  type BatteryReading,
  type BatteryTone,
  LOW_PERCENT,
  describeBattery,
} from "./battery";
import { batteryIcon, icon } from "./icons";

/** The pastel of the popup for each state of the battery. */
const TINTS: Record<BatteryTone, string> = {
  charging: "mint",
  low: "rose",
  normal: "lilac",
};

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
 * The battery: a small mark beside the clock, and a popup with the status
 * and charge when the charger is plugged in or out, when it is full, and
 * when it runs low. Mint on the charger, rose when low.
 */
export class BatteryView {
  private readonly root: HTMLElement;
  private readonly glyph: HTMLElement;
  private readonly label: HTMLElement;
  private readonly percent: HTMLElement;
  private readonly statusMark: HTMLElement;
  private reading: BatteryReading | null = null;
  private alert: BatteryAlert | null = null;
  private tone: BatteryTone = "normal";
  private shown = true;

  /** @param status where the battery mark goes, beside the clock. */
  constructor(status: HTMLElement) {
    this.root = document.createElement("div");
    this.root.className = "pop-face";
    this.glyph = element("span", "", this.root);
    this.label = element("b", "", this.root);
    this.percent = element("span", "", this.root);

    this.statusMark = element("span", "battery-mark", status);
    this.statusMark.hidden = true;
  }

  /** The popup content. */
  get element(): HTMLElement {
    return this.root;
  }

  /** The popup's tint for the current reading. */
  get tint(): string {
    return TINTS[this.tone];
  }

  /** Whether the mark shows beside the clock. */
  setShown(shown: boolean): void {
    this.shown = shown;
    this.render();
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
    this.statusMark.hidden = reading === null || !this.shown;
    if (reading === null) {
      return;
    }
    const { text, tone } = describeBattery(reading, this.alert);
    this.tone = tone;
    const low = !reading.pluggedIn && reading.percent <= LOW_PERCENT;
    const mark = batteryIcon(reading.percent, reading.charging, low);
    if (this.statusMark.innerHTML !== mark) {
      this.statusMark.innerHTML = mark;
    }
    const tip = `Battery ${reading.percent}%${reading.charging ? ", charging" : ""}`;
    this.statusMark.setAttribute("aria-label", tip);
    this.statusMark.dataset.tip = tip;
    const glyph = reading.pluggedIn ? icon("bolt") : mark;
    if (this.glyph.innerHTML !== glyph) {
      this.glyph.innerHTML = glyph;
    }
    setText(this.label, text);
    setText(this.percent, `${reading.percent}%`);
  }
}

function setText(el: HTMLElement, text: string): void {
  if (el.textContent !== text) {
    el.textContent = text;
  }
}
