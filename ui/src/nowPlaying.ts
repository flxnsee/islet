import { imageHue } from "./artTint";
import { icon } from "./icons";
import type { MediaCommand, NowPlaying } from "./media";
import { morph, swapIcon } from "./motion";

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
 * The media capsule: a capsule in the line with the album art, the title
 * and a small level meter. Hovering it swaps in previous, play or pause,
 * and next. It wears the colour of the album art, and peach without one.
 *
 * It springs in when a media session appears and away when it ends. Only
 * DOM nodes whose content changed are touched, and nothing animates
 * unless music is playing.
 */
export class NowPlayingView {
  private readonly slot: HTMLElement;
  private readonly cap: HTMLElement;
  private readonly art: HTMLImageElement;
  private readonly title: HTMLElement;
  private readonly buttons: Record<"previous" | "togglePlayPause" | "next", HTMLButtonElement>;
  private readonly lyrics: HTMLButtonElement;
  private readonly onTint: (hue: number | null) => void;
  private shown = false;

  /**
   * @param slot the line's media slot.
   * @param onCommand called when a transport button is clicked.
   * @param onLyrics called when the lyrics button is clicked.
   * @param onTint called with the song's hue, or `null` for none, when the
   *   capsule takes it.
   */
  constructor(
    slot: HTMLElement,
    onCommand: (command: MediaCommand) => void,
    onLyrics: () => void = () => {},
    onTint: (hue: number | null) => void = () => {},
  ) {
    this.onTint = onTint;
    this.slot = slot;
    this.cap = document.createElement("div");
    this.cap.className = "cap live media";
    this.cap.dataset.tint = "peach";

    const face = element("div", "face", this.cap);
    const cover = element("span", "cover", face);
    this.art = element("img", "", cover);
    this.art.alt = "";
    this.art.decoding = "async";
    this.art.draggable = false;
    this.art.addEventListener("load", () => this.tint(imageHue(this.art)));
    this.title = element("span", "title", face);
    const bars = element("span", "bars", face);
    bars.setAttribute("aria-hidden", "true");
    for (let i = 0; i < 3; i++) {
      element("i", "", bars);
    }

    const controls = element("div", "face alt", this.cap);
    const button = (command: MediaCommand, label: string, svg: string): HTMLButtonElement => {
      const btn = element("button", "cbtn", controls);
      btn.type = "button";
      btn.setAttribute("aria-label", label);
      btn.innerHTML = svg;
      btn.addEventListener("click", () => onCommand(command));
      return btn;
    };
    this.buttons = {
      previous: button("previous", "Previous track", icon("previous")),
      togglePlayPause: button("togglePlayPause", "Play", icon("play")),
      next: button("next", "Next track", icon("next")),
    };
    // Only there while lyrics are turned on.
    this.lyrics = element("button", "cbtn lyrics-btn", controls);
    this.lyrics.type = "button";
    this.lyrics.innerHTML = icon("lyrics");
    this.lyrics.hidden = true;
    this.lyrics.addEventListener("click", onLyrics);
  }

  /** Shows the button that opens the lyrics, or hides it. */
  setLyrics(shown: boolean): void {
    this.lyrics.hidden = !shown;
    this.lyrics.setAttribute("aria-label", "Lyrics");
  }

  /** Whether there is media to show. */
  get active(): boolean {
    return this.shown;
  }

  render(state: NowPlaying): void {
    const session = state.session;
    this.shown = session !== null;
    if (session === null) {
      morph(this.slot, "", null);
      return;
    }

    setText(this.title, session.title || session.album || "Now playing");
    const by = session.artist || session.album;
    this.cap.dataset.tip = by === "" ? session.title : `${session.title} · ${by}`;
    if (state.artwork === null) {
      this.art.removeAttribute("src");
      this.cap.classList.remove("has-art");
      this.tint(null);
    } else if (this.art.getAttribute("src") !== state.artwork) {
      this.art.src = state.artwork;
      this.cap.classList.add("has-art");
    }

    const playing = session.status === "playing";
    this.cap.classList.toggle("playing", playing);
    const toggle = this.buttons.togglePlayPause;
    swapIcon(toggle, icon(playing ? "pause" : "play"), playing ? "Pause" : "Play");
    const { controls } = session;
    // Some apps only enable the button for the opposite state a moment late,
    // so allow the toggle while either one is enabled.
    toggle.disabled = !(controls.play || controls.pause);
    this.buttons.previous.disabled = !controls.previous;
    this.buttons.next.disabled = !controls.next;

    morph(this.slot, "media", this.cap);
  }

  /**
   * Gives the capsule the hue of the song, or its own peach for `null`.
   * Only the hue is the song's; how light the capsule is stays the
   * island's, so its text reads the same. The capsule's own transition
   * fades from one song to the next.
   */
  private tint(hue: number | null): void {
    this.onTint(hue);
    const style = this.cap.style;
    this.cap.classList.toggle("tinted", hue !== null);
    if (hue === null) {
      style.removeProperty("--p");
      style.removeProperty("--pi");
    } else {
      style.setProperty("--p", `oklch(0.88 0.08 ${hue})`);
      style.setProperty("--pi", `oklch(0.47 0.11 ${hue})`);
    }
  }
}

function setText(el: HTMLElement, text: string): void {
  if (el.textContent !== text) {
    el.textContent = text;
  }
}
