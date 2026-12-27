/** Colours written `#rrggbb`, and how well they read on each other. */

export type Channels = [number, number, number];

/** `color`'s channels in linear light, from 0 to 1. */
export function linear(color: string): Channels {
  const value = Number.parseInt(color.slice(1), 16);
  const channel = (shift: number): number => {
    const c = ((value >> shift) & 0xff) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  return [channel(16), channel(8), channel(0)];
}

/** Writes `channels` as `#rrggbb`, each kept from 0 to 1. */
export function hex(channels: Channels): string {
  const digits = channels.map((c) => {
    const encoded = c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055;
    return Math.round(Math.min(Math.max(encoded, 0), 1) * 255)
      .toString(16)
      .padStart(2, "0");
  });
  return `#${digits.join("")}`;
}

/** The WCAG luminance, from 0 for black to 1 for white. */
export function luminance([r, g, b]: Channels): number {
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** The WCAG contrast between two colours, from 1 to 21. */
export function contrast(a: string, b: string): number {
  const [x, y] = [luminance(linear(a)) + 0.05, luminance(linear(b)) + 0.05];
  return Math.max(x, y) / Math.min(x, y);
}

/** The contrast small text needs, with a little over for rounding to `#rrggbb`. */
export const READABLE = 4.55;

/** `color` as it is, or as much darker as it takes for `ratio` on `surface`. */
export function darkerOn(color: string, surface: string, ratio: number): string {
  const most = Math.max((luminance(linear(surface)) + 0.05) / ratio - 0.05, 0);
  const channels = linear(color);
  const now = luminance(channels);
  return now <= most ? color : hex(channels.map((c) => (c * most) / now) as Channels);
}

/** `color` as it is, or with as much white as it takes for `ratio` on `surface`. */
export function lighterOn(color: string, surface: string, ratio: number): string {
  const least = Math.min((luminance(linear(surface)) + 0.05) * ratio - 0.05, 1);
  const channels = linear(color);
  const now = luminance(channels);
  const white = (least - now) / (1 - now);
  return now >= least ? color : hex(channels.map((c) => c + (1 - c) * white) as Channels);
}

/** What `color` looks like over `behind` when only `percent` of it is there. */
export function over(color: string, behind: string, percent: number): string {
  const [a, b] = [color, behind].map((c) => Number.parseInt(c.slice(1), 16)) as [number, number];
  const channel = (shift: number): string =>
    Math.round((((a >> shift) & 0xff) * percent + ((b >> shift) & 0xff) * (100 - percent)) / 100)
      .toString(16)
      .padStart(2, "0");
  return `#${channel(16)}${channel(8)}${channel(0)}`;
}
