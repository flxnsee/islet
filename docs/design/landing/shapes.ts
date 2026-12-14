/** The numbers and colours the film and its backdrop are both made of. */

export type Rgb = readonly [number, number, number];

export const clamp = (n: number): number => Math.min(Math.max(n, 0), 1);
/** How far `n` is from `from` to `to`, from 0 to 1. */
export const span = (n: number, from: number, to: number): number => clamp((n - from) / (to - from));
export const mix = (a: number, b: number, t: number): number => a + (b - a) * t;

/** A number from 0 to 1 that is always the same for `i`. */
export const noise = (i: number, salt = 0): number => {
  const n = Math.sin((i + 1) * 127.1 + salt * 311.7) * 43758.5453;
  return n - Math.floor(n);
};

export const hex = (value: string): Rgb => {
  const n = Number.parseInt(value.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
};
export const blend = (a: Rgb, b: Rgb, t: number): Rgb => {
  const k = clamp(t);
  return [mix(a[0], b[0], k), mix(a[1], b[1], k), mix(a[2], b[2], k)];
};
export const css = (c: Rgb): string => `rgb(${c.map(Math.round).join(" ")})`;
