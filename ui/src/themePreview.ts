import islandStyles from "./style.css?inline";
import { icon } from "./icons";

/**
 * A small picture of the island in some theme: the island's real
 * stylesheet and the theme's own, inside a shadow root, so it looks like
 * the theme whatever the page around it wears.
 */

/** What the picture changes about the island: its size, and no window around it. */
const PICTURE = `
  :host { display: block; zoom: 0.42; pointer-events: none; color: var(--ink); }
  .host { position: static; }
  .line { max-width: none; width: 216px; gap: 4px; }
  .pip { flex: none; width: 20px; height: 20px; border-radius: 50%; }
  .hand { width: 34px; height: 9px; margin: 0 12px 0 auto; border-radius: 5px; background: var(--ink-2); }
`;

/** Pastels that stand in for apps. */
const APPS = ["#f3c77c", "#7fb2e8", "#8b8fd8"];

/** A stylesheet written for a page, made to fit a shadow root. */
export function forShadow(styles: string): string {
  return styles.replace(/:root\b/g, ":host");
}

function sheet(styles: string): CSSStyleSheet {
  const made = new CSSStyleSheet();
  made.replaceSync(styles);
  return made;
}

const islandSheet = sheet(forShadow(islandStyles));
const pictureSheet = sheet(PICTURE);
/** Shared by every picture, so they all change at once. */
const lookSheet = sheet("");

/** Puts the `styles` of the look in the settings over the theme in every picture. */
export function lookPreviews(styles: string): void {
  lookSheet.replaceSync(forShadow(styles));
}

/** The island wearing the theme with `styles`, or its own look for `""`. */
export function themePreview(styles: string): HTMLElement {
  const el = document.createElement("div");
  el.setAttribute("aria-hidden", "true");
  const root = el.attachShadow({ mode: "open" });
  root.adoptedStyleSheets = [islandSheet];
  try {
    root.adoptedStyleSheets.push(sheet(forShadow(styles)));
  } catch (err: unknown) {
    console.error("failed to draw a theme", err);
  }
  root.adoptedStyleSheets.push(lookSheet, pictureSheet);

  const host = document.createElement("div");
  host.className = "host";
  const line = document.createElement("div");
  line.className = "line";
  const start = document.createElement("span");
  start.className = "start";
  start.innerHTML = icon("start");
  line.append(start);
  for (const colour of APPS) {
    const app = document.createElement("i");
    app.className = "pip";
    app.style.background = colour;
    line.append(app);
  }
  const clock = document.createElement("i");
  clock.className = "hand";
  line.append(clock);
  host.append(line);
  root.append(host);
  return el;
}
