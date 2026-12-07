import { icon, volumeIcon } from "./icons";
import { type Level, type LevelIcon, describeLevel } from "./level";
import { roll } from "./motion";

const ICONS: Record<LevelIcon, string> = {
  muted: volumeIcon(0, true),
  volumeLow: volumeIcon(1, false),
  volumeMid: volumeIcon(2, false),
  volumeHigh: volumeIcon(3, false),
  brightness: icon("sun"),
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
 * The volume and brightness popup: an icon, a bar that springs to the new
 * level and a number that rolls. Sky blue for volume, butter for
 * brightness.
 */
export class LevelView {
  private readonly root: HTMLElement;
  private readonly icon: HTMLElement;
  private readonly fill: HTMLElement;
  private readonly value: HTMLElement;
  private iconName: LevelIcon | null = null;
  private kind: Level["kind"] = "volume";

  constructor() {
    this.root = document.createElement("div");
    this.root.className = "pop-face level";
    this.icon = element("span", "level-icon", this.root);
    const track = element("span", "level-track", this.root);
    track.setAttribute("aria-hidden", "true");
    this.fill = element("i", "", track);
    this.value = element("span", "num roll", this.root);
  }

  /** The popup content. */
  get element(): HTMLElement {
    return this.root;
  }

  /** The popup's tint for the last level shown. */
  get tint(): string {
    return this.kind === "brightness" ? "butter" : "sky";
  }

  render(level: Level): void {
    const look = describeLevel(level);
    this.kind = level.kind;
    if (look.icon !== this.iconName) {
      this.iconName = look.icon;
      this.icon.innerHTML = ICONS[look.icon];
    }
    this.root.classList.toggle("is-muted", look.icon === "muted");
    this.root.setAttribute("aria-label", look.label);
    this.fill.style.width = `${look.fill}%`;
    roll(this.value, look.text);
  }
}
