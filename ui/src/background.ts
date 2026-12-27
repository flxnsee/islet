import { READABLE, contrast, darkerOn, lighterOn, linear, luminance, over } from "./color";

/**
 * The background: the theme's or a colour of the user's own, and how much
 * of what is behind the line shows through it. A colour is worn exactly as
 * picked, and what is written on it is made to fit.
 */

/** Where the background comes from: a word, or a colour written `#rrggbb`. */
export type Background = "theme" | `#${string}`;

/** How much of what is behind the line shows through it. */
export type SeeThrough = "none" | "some" | "more";

/** How much of the line's own colour is left, in percent. */
export const SOLID: Record<SeeThrough, number> = { none: 100, some: 85, more: 70 };

/** Below this luminance white reads better than black. Rust picks light or dark by the same. */
const MIDDLE = 0.179;

/** The contrast of names and the time, where the background allows it. */
const CLEAR = 10;
/** The contrast of small marks that only decorate. */
const FAINT = 2.2;
/** The contrast between the background and what lights up on it. */
const STEP = 1.15;
/** The lightest a dark capsule can be mixed from and keep its words readable. */
const DARK_TINT = "#363548";

/** Whether white is easier to read on `color` than black. */
export function isDark(color: string): boolean {
  return luminance(linear(color)) < MIDDLE;
}

/** Everything drawn on a background of the user's own. */
export interface Palette {
  surface: string;
  surface2: string;
  ink: string;
  ink2: string;
  ink3: string;
  /** What dark mode mixes its capsules from. */
  tint: string;
  /** How much of the line's colour is left, in percent. */
  solid: number;
  /** The one of its surfaces that is hardest to read on. */
  hardest: string;
}

/** Works out what goes with the background `color`. */
export function paletteFor(color: string, seeThrough: SeeThrough): Palette {
  const dark = isDark(color);
  /** The lightest or darkest the ink can get. */
  const end = dark ? "#ffffff" : "#000000";
  const toInk = dark ? lighterOn : darkerOn;
  const fromInk = dark ? darkerOn : lighterOn;

  // What lights up comes a step closer to the ink, unless that would leave
  // too little between the two: then it goes the other way.
  const closer = toInk(color, color, STEP);
  const surface2 = contrast(end, closer) < READABLE ? fromInk(color, color, STEP) : closer;

  // The worst that can be behind the line is a window as light as its text,
  // or as dark. Less of it shows where that would make the text unreadable.
  let solid = SOLID[seeThrough];
  while (solid < 100 && contrast(end, over(color, end, solid)) < READABLE) {
    solid += 1;
  }

  const hardest = [surface2, over(color, end, solid)].reduce(
    (worst, next) => (contrast(end, next) < contrast(end, worst) ? next : worst),
    color,
  );
  return {
    surface: color,
    surface2,
    ink: toInk(color, hardest, CLEAR),
    ink2: toInk(color, hardest, READABLE),
    ink3: toInk(color, color, FAINT),
    tint: dark && luminance(linear(color)) > luminance(linear(DARK_TINT)) ? darkerOn(color, DARK_TINT, 1) : color,
    solid,
    hardest,
  };
}

/** Lets what is behind the line show through, with its fainter marks nearer to the ink. */
function seeThroughRules(solid: number): string {
  if (solid >= 100) {
    return "";
  }
  return `:root { --solid: ${solid}% !important; }
.line > :is(.tray, .lang, .bell, .status), .line .clock .day { color: color-mix(in oklab, var(--ink-2) 25%, var(--ink)); }
.line > .start { color: color-mix(in oklab, var(--accent) 40%, var(--ink)); }
.line .run { background: color-mix(in oklab, var(--ink-3) 40%, var(--ink)); }`;
}

/**
 * The styles that put the background over a theme, or `""` to leave the
 * line as the theme made it. Important, so a theme's own rules cannot win.
 */
export function backgroundStyles(background: Background, seeThrough: SeeThrough): string {
  if (background === "theme") {
    return seeThroughRules(SOLID[seeThrough]);
  }
  const { surface, surface2, ink, ink2, ink3, tint, solid } = paletteFor(background, seeThrough);
  return `:root {
  --surface: ${surface} !important;
  --surface-2: ${surface2} !important;
  --ink: ${ink} !important;
  --ink-2: ${ink2} !important;
  --ink-3: ${ink3} !important;
  --tint-base: ${tint} !important;
  --glide: color-mix(in oklab, var(--accent) 22%, var(--surface-2)) !important;
}
${seeThroughRules(solid)}`;
}
