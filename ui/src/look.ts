import { type AccentPayload, accentColor, accentRules, accentStyles, onDark, onLight } from "./accent";
import { backgroundStyles, isDark, paletteFor } from "./background";
import type { Corners, Settings } from "./settings";

/** The look chosen in the settings, over whatever theme the island wears. */

type Look = Settings["look"];

/** How much of its usual roundness a corner keeps. */
export const ROUNDNESS: Record<Corners, number> = { round: 1, soft: 0.55, square: 0.2 };

/** The styles for what `look` changes about any theme. `windows` is Windows' accent colour. */
export function lookStyles(look: Look, windows: string | null): string {
  const color = accentColor(look.accent, windows);
  const accent =
    look.background !== "theme" && color !== null
      ? accentOn(color, look)
      : accentStyles(look.accent, windows);
  const round = ROUNDNESS[look.corners];
  const corners = round === 1 ? "" : `:root { --round: ${round} !important; }`;
  return [corners, backgroundStyles(look.background, look.seeThrough), accent].filter((part) => part !== "").join("\n");
}

/** The rules for the accent colour `color` on a background of the user's own. */
function accentOn(color: string, { background, seeThrough }: Look): string {
  const { hardest } = paletteFor(background, seeThrough);
  return isDark(background)
    ? accentRules(onDark(color, hardest), "var(--surface)")
    : accentRules(onLight(color, hardest), "#ffffff");
}

/** Keeps the look the settings ask for on the page. */
export class LookView {
  private readonly sheet = new CSSStyleSheet();
  private look: Look | null = null;
  private windows: AccentPayload = { revision: -1, color: null };
  private styles = "";

  /** @param onStyles also gets the styles that fit any theme, whenever they change. */
  constructor(private readonly onStyles: (styles: string) => void = () => {}) {
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, this.sheet];
    // A theme has another accent colour for dark mode.
    matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => this.refresh());
  }

  /** Windows' accent colour, or `null` if it is not known. */
  get windowsColor(): string | null {
    return this.windows.color;
  }

  /** Wears the look chosen in the settings. */
  set(look: Look): void {
    this.look = look;
    this.refresh();
  }

  /** Takes in Windows' accent colour; older revisions are ignored. */
  receive(payload: AccentPayload): void {
    if (payload.revision > this.windows.revision) {
      this.windows = payload;
      this.refresh();
    }
  }

  /** Works the look out again. Call this when the page wears another theme. */
  refresh(): void {
    if (this.look === null) {
      return;
    }
    const styles = lookStyles(this.look, this.windows.color);
    if (styles !== this.styles) {
      this.styles = styles;
      this.onStyles(styles);
    }
    this.sheet.replaceSync(styles);
    // The theme's accent colour was made for the theme's own background.
    if (this.look.background !== "theme" && accentColor(this.look.accent, this.windows.color) === null) {
      const themes = getComputedStyle(document.documentElement).getPropertyValue("--accent").trim();
      if (/^#[0-9a-f]{6}$/i.test(themes)) {
        this.sheet.replaceSync(`${styles}\n${accentOn(themes, this.look)}`);
      }
    }
  }
}
