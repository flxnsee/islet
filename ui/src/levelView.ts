import { type Level, type LevelIcon, describeLevel } from "./level";

const SPEAKER = '<path d="M2 6h3l4-3.5v11L5 10H2z"/>';
const WAVE_1 = '<path class="wave" d="M11.5 6a3 3 0 0 1 0 4"/>';
const WAVE_2 = '<path class="wave" d="M13.5 4a6 6 0 0 1 0 8"/>';
const WAVE_3 = '<path class="wave" d="M15.5 2a9 9 0 0 1 0 12"/>';
const CROSS = '<path class="wave" d="m12 5.5 5 5m0-5-5 5"/>';
const SUN =
  '<circle cx="9" cy="8" r="3"/><path class="wave" d="M9 1.5v1.6M9 12.9v1.6M2.5 8h1.6M13.9 8h1.6M4.4 3.4l1.1 1.1M12.5 11.5l1.1 1.1M4.4 12.6l1.1-1.1M12.5 4.5l1.1-1.1"/>';

const ICONS: Record<LevelIcon, string> = {
  muted: SPEAKER + CROSS,
  volumeLow: SPEAKER + WAVE_1,
  volumeMid: SPEAKER + WAVE_1 + WAVE_2,
  volumeHigh: SPEAKER + WAVE_1 + WAVE_2 + WAVE_3,
  brightness: SUN,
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
 * The volume and brightness popup inside the pill's banner shape: an icon,
 * a level bar and the percentage.
 *
 * It only shows while the pill has `data-banner="level"`; CSS handles that.
 */
export class LevelView {
  private readonly root: HTMLElement;
  private readonly icon: HTMLElement;
  private readonly fill: HTMLElement;
  private readonly value: HTMLElement;
  private iconName: LevelIcon | null = null;

  /** @param pill the pill element; the view adds itself as a child. */
  constructor(pill: HTMLElement) {
    this.root = element("div", "level", pill);
    this.root.setAttribute("role", "status");
    this.icon = element("div", "level-icon", this.root);
    this.icon.setAttribute("aria-hidden", "true");
    const track = element("div", "level-track", this.root);
    track.setAttribute("aria-hidden", "true");
    this.fill = element("div", "level-fill", track);
    this.value = element("span", "level-value", this.root);
  }

  render(level: Level): void {
    const look = describeLevel(level);
    if (look.icon !== this.iconName) {
      this.iconName = look.icon;
      this.icon.innerHTML = `<svg viewBox="0 0 18 16">${ICONS[look.icon]}</svg>`;
    }
    this.root.dataset.kind = level.kind;
    this.root.classList.toggle("is-muted", look.icon === "muted");
    this.root.setAttribute("aria-label", look.label);
    this.fill.style.width = `${look.fill}%`;
    if (this.value.textContent !== look.text) {
      this.value.textContent = look.text;
    }
  }
}
