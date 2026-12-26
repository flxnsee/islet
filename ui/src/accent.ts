import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/**
 * The accent colour: the theme's, Windows' or one of the user's own. A
 * chosen one goes over any theme, made darker or lighter where it would
 * be hard to read on the line.
 */

/** Where the accent colour comes from: a word, or a colour written `#rrggbb`. */
export type Accent = "theme" | "windows" | `#${string}`;

/** What Rust sends, as an `accent-changed` event or from `accent_state`. */
export interface AccentPayload {
  revision: number;
  /** Windows' accent colour, or `null` if Windows does not say. */
  color: string | null;
}

/** The contrast small text needs, with a little over for rounding to `#rrggbb`. */
const CONTRAST = 4.55;

/**
 * The surfaces to read on, a little harder than any built-in theme's line:
 * darker than a light one, and lighter than a dark one.
 */
const LIGHT_SURFACE = "#f1eff8";
const DARK_SURFACE = "#363548";

type Channels = [number, number, number];

/** `color`'s channels in linear light, from 0 to 1. */
function linear(color: string): Channels {
  const value = Number.parseInt(color.slice(1), 16);
  const channel = (shift: number): number => {
    const c = ((value >> shift) & 0xff) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  return [channel(16), channel(8), channel(0)];
}

function hex(channels: Channels): string {
  const digits = channels.map((c) => {
    const encoded = c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055;
    return Math.round(Math.min(Math.max(encoded, 0), 1) * 255)
      .toString(16)
      .padStart(2, "0");
  });
  return `#${digits.join("")}`;
}

function luminance([r, g, b]: Channels): number {
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** The WCAG contrast between two colours, from 1 to 21. */
export function contrast(a: string, b: string): number {
  const [x, y] = [luminance(linear(a)) + 0.05, luminance(linear(b)) + 0.05];
  return Math.max(x, y) / Math.min(x, y);
}

/** `color` as it is, or as much darker as it takes to read on a light line. */
export function onLight(color: string): string {
  const most = (luminance(linear(LIGHT_SURFACE)) + 0.05) / CONTRAST - 0.05;
  const channels = linear(color);
  const now = luminance(channels);
  return now <= most ? color : hex(channels.map((c) => (c * most) / now) as Channels);
}

/** `color` as it is, or with as much white as it takes to read on a dark line. */
export function onDark(color: string): string {
  const least = (luminance(linear(DARK_SURFACE)) + 0.05) * CONTRAST - 0.05;
  const channels = linear(color);
  const now = luminance(channels);
  const white = (least - now) / (1 - now);
  return now >= least ? color : hex(channels.map((c) => c + (1 - c) * white) as Channels);
}

/**
 * The styles that put `accent` over a theme, or `""` to leave the theme's.
 * `windows` is Windows' accent colour, if known. Important, so a theme's
 * own rules cannot win.
 */
export function accentStyles(accent: Accent, windows: string | null): string {
  const color = accent === "theme" ? null : accent === "windows" ? windows : accent;
  if (color === null) {
    return "";
  }
  const rules = (shade: string, ink: string): string => `:root {
  --accent: ${shade} !important;
  --on-accent: ${ink} !important;
  --glide: color-mix(in oklab, var(--accent) 22%, var(--surface-2)) !important;
}`;
  return `${rules(onLight(color), "#ffffff")}
@media (prefers-color-scheme: dark) {
${rules(onDark(color), "var(--surface)")}
}`;
}

/** Keeps the accent colour the settings ask for on the page. */
export class AccentView {
  private readonly sheet = new CSSStyleSheet();
  private accent: Accent = "theme";
  private windows: AccentPayload = { revision: -1, color: null };
  private styles = "";

  /** @param onStyles also gets the styles whenever they change. */
  constructor(private readonly onStyles: (styles: string) => void = () => {}) {
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, this.sheet];
  }

  /** Windows' accent colour, or `null` if it is not known. */
  get windowsColor(): string | null {
    return this.windows.color;
  }

  /** Wears the colour chosen in the settings. */
  set(accent: Accent): void {
    this.accent = accent;
    this.paint();
  }

  /** Takes in Windows' accent colour; older revisions are ignored. */
  receive(payload: AccentPayload): void {
    if (payload.revision > this.windows.revision) {
      this.windows = payload;
      this.paint();
    }
  }

  private paint(): void {
    const styles = accentStyles(this.accent, this.windows.color);
    if (styles !== this.styles) {
      this.styles = styles;
      this.sheet.replaceSync(styles);
      this.onStyles(styles);
    }
  }
}

/** Calls `onPayload` with Windows' accent colour now and whenever it changes. */
export async function watchAccent(onPayload: (payload: AccentPayload) => void): Promise<void> {
  if (!isTauri()) {
    return;
  }
  // Listen first so no change between the two calls is lost.
  await listen<AccentPayload>("accent-changed", (event) => onPayload(event.payload));
  onPayload(await invoke<AccentPayload>("accent_state"));
}
