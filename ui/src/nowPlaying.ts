import type { MediaCommand, NowPlaying } from "./media";

const ICONS = {
  previous:
    '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 6h2v12H7zM20 6v12l-9-6z"/></svg>',
  play: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M8 5v14l11-7z"/></svg>',
  pause:
    '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 5h4v14H7zM13 5h4v14h-4z"/></svg>',
  next: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15 6h2v12h-2zM4 6v12l9-6z"/></svg>',
} as const;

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

function artwork(className: string, parent: HTMLElement): HTMLImageElement {
  const frame = element("div", `art ${className}`, parent);
  const img = element("img", "", frame);
  img.alt = "";
  img.decoding = "async";
  return img;
}

/**
 * The media activity inside the pill: album art and a level meter while
 * collapsed, and art, title, artist and transport buttons while expanded.
 *
 * Only DOM nodes whose content changed are touched, and nothing animates
 * unless media is playing in the collapsed pill.
 */
export class NowPlayingView {
  private readonly pill: HTMLElement;
  private readonly root: HTMLElement;
  private readonly smallArt: HTMLImageElement;
  private readonly largeArt: HTMLImageElement;
  private readonly title: HTMLElement;
  private readonly artist: HTMLElement;
  private readonly buttons: Record<"previous" | "togglePlayPause" | "next", HTMLButtonElement>;

  /**
   * @param pill the pill element; the view adds itself as its first child.
   * @param onCommand called when a transport button is clicked.
   */
  constructor(pill: HTMLElement, onCommand: (command: MediaCommand) => void) {
    this.pill = pill;
    this.root = document.createElement("div");
    this.root.className = "media";
    this.root.hidden = true;
    pill.prepend(this.root);

    const compact = element("div", "media-compact", this.root);
    this.smallArt = artwork("art-small", compact);
    const bars = element("div", "bars", compact);
    bars.setAttribute("aria-hidden", "true");
    for (let i = 0; i < 4; i++) {
      element("i", "", bars);
    }

    const full = element("div", "media-full", this.root);
    this.largeArt = artwork("art-large", full);
    const text = element("div", "media-text", full);
    this.title = element("div", "media-title", text);
    this.artist = element("div", "media-artist", text);
    const controls = element("div", "media-controls", full);

    const button = (command: MediaCommand, label: string, icon: string): HTMLButtonElement => {
      const btn = element("button", `media-button media-${command}`, controls);
      btn.type = "button";
      btn.setAttribute("aria-label", label);
      btn.innerHTML = icon;
      btn.addEventListener("click", (event) => {
        // The pill itself toggles on click; a button press must not.
        event.stopPropagation();
        onCommand(command);
      });
      return btn;
    };
    this.buttons = {
      previous: button("previous", "Previous track", ICONS.previous),
      togglePlayPause: button("togglePlayPause", "Play", ICONS.play),
      next: button("next", "Next track", ICONS.next),
    };
  }

  /** Whether there is media to show. */
  get active(): boolean {
    return !this.root.hidden;
  }

  render(state: NowPlaying): void {
    const session = state.session;
    this.root.hidden = session === null;
    if (session === null) {
      delete this.pill.dataset.media;
      return;
    }
    this.pill.dataset.media = session.status;

    setText(this.title, session.title);
    setText(this.artist, session.artist || session.album);
    this.title.title = session.title;

    for (const img of [this.smallArt, this.largeArt]) {
      setArtwork(img, state.artwork);
    }

    const playing = session.status === "playing";
    const toggle = this.buttons.togglePlayPause;
    const label = playing ? "Pause" : "Play";
    if (toggle.getAttribute("aria-label") !== label) {
      toggle.setAttribute("aria-label", label);
      toggle.innerHTML = playing ? ICONS.pause : ICONS.play;
    }
    const { controls } = session;
    // Some apps only enable the button for the opposite state a moment late,
    // so allow the toggle while either one is enabled.
    toggle.disabled = !(controls.play || controls.pause);
    this.buttons.previous.disabled = !controls.previous;
    this.buttons.next.disabled = !controls.next;
  }
}

function setText(el: HTMLElement, text: string): void {
  if (el.textContent !== text) {
    el.textContent = text;
  }
}

function setArtwork(img: HTMLImageElement, src: string | null): void {
  const frame = img.parentElement;
  if (src === null) {
    img.removeAttribute("src");
    frame?.classList.remove("has-art");
  } else if (img.getAttribute("src") !== src) {
    img.src = src;
    frame?.classList.add("has-art");
  }
}
