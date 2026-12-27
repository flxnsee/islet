import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { READABLE, darkerOn, lighterOn } from "./color";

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

/**
 * The surfaces to read on, a little harder than any built-in theme's line:
 * darker than a light one, and lighter than a dark one.
 */
const LIGHT_SURFACE = "#f1eff8";
const DARK_SURFACE = "#363548";

/** `color` as it is, or as much darker as it takes to read on a light line. */
export function onLight(color: string, surface: string = LIGHT_SURFACE): string {
  return darkerOn(color, surface, READABLE);
}

/** `color` as it is, or with as much white as it takes to read on a dark line. */
export function onDark(color: string, surface: string = DARK_SURFACE): string {
  return lighterOn(color, surface, READABLE);
}

/** The colour `accent` stands for, or `null` for the theme's. */
export function accentColor(accent: Accent, windows: string | null): string | null {
  return accent === "theme" ? null : accent === "windows" ? windows : accent;
}

/** What makes `shade` the accent colour, with `ink` for words on it. */
export function accentRules(shade: string, ink: string): string {
  return `:root {
  --accent: ${shade} !important;
  --on-accent: ${ink} !important;
  --glide: color-mix(in oklab, var(--accent) 22%, var(--surface-2)) !important;
}`;
}

/**
 * The styles that put `accent` over a theme, or `""` to leave the theme's.
 * `windows` is Windows' accent colour, if known. Important, so a theme's
 * own rules cannot win.
 */
export function accentStyles(accent: Accent, windows: string | null): string {
  const color = accentColor(accent, windows);
  if (color === null) {
    return "";
  }
  return `${accentRules(onLight(color), "#ffffff")}
@media (prefers-color-scheme: dark) {
${accentRules(onDark(color), "var(--surface)")}
}`;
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
