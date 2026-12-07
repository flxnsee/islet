import { icon } from "./icons";
import { animate, pop } from "./motion";
import {
  NO_SENSORS,
  type Sensor,
  type SensorApps,
  activeSensors,
  describeIndicator,
  describeStarted,
} from "./privacy";

/** The popup's pastel for each sensor. */
const TINTS: Record<Sensor, string> = {
  camera: "mint",
  microphone: "apricot",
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
 * The privacy indicator: a green dot beside the clock while the camera is
 * in use and an orange one while the microphone is, plus a popup naming
 * the app that just started.
 */
export class PrivacyView {
  private readonly dots: HTMLElement;
  private readonly root: HTMLElement;
  private readonly icon: HTMLElement;
  private readonly title: HTMLElement;
  private readonly apps: HTMLElement;
  private shown = "";
  private sensor: Sensor = "microphone";

  /** @param status where the dots go, beside the clock. */
  constructor(status: HTMLElement) {
    this.dots = element("span", "privacy-dots", status);
    this.dots.setAttribute("role", "status");
    this.dots.hidden = true;

    this.root = document.createElement("div");
    this.root.className = "pop-face";
    this.icon = element("span", "", this.root);
    this.title = element("b", "", this.root);
    this.apps = element("span", "", this.root);
    this.setApps(NO_SENSORS);
  }

  /** The popup content. */
  get element(): HTMLElement {
    return this.root;
  }

  /** The popup's tint for the sensor that started. */
  get tint(): string {
    return TINTS[this.sensor];
  }

  /** Shows a dot for each sensor in use. */
  setApps(apps: SensorApps): void {
    const sensors = activeSensors(apps);
    const key = sensors.join();
    if (key !== this.shown) {
      const before = new Set(this.shown.split(","));
      this.shown = key;
      this.dots.replaceChildren(
        ...sensors.map((sensor) => {
          const dot = document.createElement("i");
          dot.dataset.sensor = sensor;
          if (!before.has(sensor)) {
            animate(dot, [{ transform: "scale(0)" }, { transform: "none" }], pop());
          }
          return dot;
        }),
      );
    }
    this.dots.hidden = sensors.length === 0;
    this.dots.setAttribute("aria-label", describeIndicator(apps));
  }

  /** Fills the popup for the apps that just started. */
  setStarted(started: SensorApps): void {
    const look = describeStarted(started);
    this.sensor = look.sensor;
    this.icon.innerHTML = icon(look.sensor === "camera" ? "camera" : "mic");
    this.title.textContent = look.title;
    this.apps.textContent = look.apps;
  }
}
