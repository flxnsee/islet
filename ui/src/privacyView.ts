import {
  NO_SENSORS,
  type Sensor,
  type SensorApps,
  activeSensors,
  describeIndicator,
  describeStarted,
} from "./privacy";

const ICONS: Record<Sensor, string> = {
  camera:
    '<svg viewBox="0 0 16 16" aria-hidden="true"><rect x="1" y="4" width="10" height="8" rx="2"/><path d="m11.5 7.2 3.5-2v5.6l-3.5-2z"/></svg>',
  microphone:
    '<svg viewBox="0 0 16 16" aria-hidden="true"><rect x="5.5" y="1" width="5" height="9" rx="2.5"/><path class="stroke" d="M3.5 7.5a4.5 4.5 0 0 0 9 0M8 12v2.5"/></svg>',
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
 * The privacy indicator: a green dot while the camera is in use and an
 * orange one while the microphone is, inside the pill whatever it shows.
 * Plus a popup in the banner shape naming the app that just started.
 *
 * CSS places the dots for the pill's state and shows the popup only while
 * the pill has `data-banner="privacy"`.
 */
export class PrivacyView {
  private readonly dots: HTMLElement;
  private readonly banner: HTMLElement;
  private readonly bannerIcon: HTMLElement;
  private readonly bannerTitle: HTMLElement;
  private readonly bannerApps: HTMLElement;
  private shown = "";

  /** @param pill the pill element; the view adds itself as a child. */
  constructor(pill: HTMLElement) {
    this.dots = element("div", "privacy-dots", pill);
    this.dots.setAttribute("role", "status");
    this.dots.hidden = true;

    this.banner = element("div", "privacy-banner", pill);
    this.banner.setAttribute("role", "status");
    const left = element("div", "privacy-banner-left", this.banner);
    this.bannerIcon = element("div", "privacy-icon", left);
    this.bannerTitle = element("span", "privacy-title", left);
    this.bannerApps = element("span", "privacy-apps", this.banner);
    this.setApps(NO_SENSORS);
  }

  /** Shows a dot for each sensor in use. */
  setApps(apps: SensorApps): void {
    const sensors = activeSensors(apps);
    const key = sensors.join();
    if (key !== this.shown) {
      this.shown = key;
      this.dots.replaceChildren(
        ...sensors.map((sensor) => {
          const dot = document.createElement("i");
          dot.dataset.sensor = sensor;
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
    this.banner.dataset.sensor = look.sensor;
    this.bannerIcon.innerHTML = ICONS[look.sensor];
    this.bannerTitle.textContent = look.title;
    this.bannerApps.textContent = look.apps;
  }
}
