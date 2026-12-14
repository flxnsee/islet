/**
 * What is behind the film: each scene has a wallpaper of its own, made of
 * the same flat rounded shapes, a few tones apart so the words stay easy to
 * read. Like the film, it depends only on the place and the time.
 */
import { type Rgb, blend, css, hex, mix, noise, span } from "./shapes";

export interface View {
  ctx: CanvasRenderingContext2D;
  w: number;
  h: number;
  /** The middle of the scene's figure. */
  cx: number;
  cy: number;
  /** What sizes are measured in. */
  u: number;
  time: number;
  dark: boolean;
  /** The colour everything here is a tone of. */
  paper: Rgb;
}

const TAU = Math.PI * 2;
const WHITE: Rgb = [255, 255, 255];

/** In the dark a colour is only a glow on the paper. */
const on = ({ paper, dark }: View, color: Rgb, day: number, night: number): Rgb =>
  blend(paper, color, dark ? night : day);

/** A pastel with its colour brought out: at night a pale one is only grey. */
const rich = ([r, g, b]: Rgb): Rgb => [255 * (r / 255) ** 4, 255 * (g / 255) ** 4, 255 * (b / 255) ** 4];

function dot(ctx: CanvasRenderingContext2D, x: number, y: number, r: number): void {
  ctx.beginPath();
  ctx.arc(x, y, Math.max(r, 0), 0, TAU);
  ctx.fill();
}

/* ---------- Landscapes: the opening, the seasons and the old desktop ---------- */

interface Land {
  /** The hills, from the far one to the near one. */
  hills: readonly [Rgb, Rgb, Rgb];
  /** The sun, or the moon. */
  sun: Rgb;
  falls: "snow" | "petals" | "leaves" | "stars" | "clouds";
  /** What falls, or floats. */
  bits: readonly Rgb[];
  /** Already a night, so the colours are used as they are. */
  night?: boolean;
}

const land = (hills: [string, string, string], sun: string, falls: Land["falls"], bits: string[], night = false): Land => ({
  hills: [hex(hills[0]), hex(hills[1]), hex(hills[2])],
  sun: hex(sun),
  falls,
  bits: bits.map(hex),
  night,
});

const LANDS = {
  winter: land(["#e4f0fc", "#eff6fd", "#fbfdff"], "#fdf6e3", "snow", ["#ffffff"]),
  spring: land(["#e3efcf", "#d3e8bd", "#c3dfab"], "#fff3cf", "petals", ["#fbc3d1", "#ffffff", "#f7adc0"]),
  autumn: land(["#f8d3a0", "#f4c488", "#efb573"], "#fff0cf", "leaves", ["#e7a05a", "#d98a4c", "#efbd62"]),
  halloween: land(["#36204a", "#22122f", "#150a1f"], "#5a3a68", "stars", ["#ffd9a8", "#c9a6e8"], true),
  none: land(["#fbdfe6", "#fdd6cb", "#fde6b4"], "#fff3cf", "petals", ["#ffffff", "#c9b9f5"]),
  desktop: land(["#d9ebc4", "#c8e2ae", "#b7d89a"], "#fff6d8", "clouds", ["#ffffff"]),
} satisfies Record<string, Land>;

export type LandName = keyof typeof LANDS;
export const isLand = (name: string | null): name is LandName => name !== null && name in LANDS;

/** One hill: a slow wave from side to side, filled down to the bottom. */
function hill({ ctx, w, h, time }: View, layer: number, travel: number): void {
  const top = h * (0.76 + layer * 0.075);
  const tall = h * (0.05 - layer * 0.008);
  // The near ones pass faster than the far ones.
  const phase = layer * 2.1 + time * 0.035 * (layer + 1) + travel * (0.8 + layer * 0.7);
  const wide = Math.max(w, h * 1.1);
  ctx.beginPath();
  ctx.moveTo(0, h);
  for (let i = 0; i <= 48; i++) {
    const x = (i / 48) * w;
    const k = (x / wide) * TAU;
    ctx.lineTo(x, top - tall * (Math.sin(k * 0.9 + phase) + 0.35 * Math.sin(k * 1.9 - phase * 0.6)));
  }
  ctx.lineTo(w, h);
  ctx.fill();
}

function falling(view: View, { falls, bits }: Land): void {
  const { ctx, w, h, u, time, dark } = view;
  const many = Math.round((falls === "snow" ? 54 : falls === "stars" ? 46 : 20) * Math.min(1, 0.45 + w / 2400));
  for (let i = 0; i < many; i++) {
    const color = bits[i % bits.length] ?? WHITE;
    const size = u * mix(0.35, 1, noise(i, 12));
    if (falls === "stars") {
      ctx.globalAlpha = 0.2 + 0.5 * Math.abs(Math.sin(time * 0.6 + i * 1.9));
      ctx.fillStyle = css(color);
      dot(ctx, noise(i, 10) * w, noise(i, 11) * h * 0.74, size * 0.0038);
      continue;
    }
    const speed = falls === "snow" ? 0.028 : 0.022;
    const down = (noise(i, 11) + time * speed * mix(0.6, 1.3, noise(i, 13))) % 1;
    const x = ((noise(i, 10) + time * 0.006 + 0.015 * Math.sin(time * 0.7 + i)) % 1) * w;
    const y = mix(-0.04, 1.04, down) * h;
    ctx.globalAlpha = dark ? 0.3 : falls === "snow" ? 0.9 : 0.62;
    ctx.fillStyle = css(color);
    if (falls === "snow") {
      dot(ctx, x, y, size * 0.0075);
      continue;
    }
    const long = size * 0.03;
    ctx.save();
    ctx.translate(x, y);
    ctx.rotate(time * 0.5 + i * 2);
    ctx.scale(0.35 + 0.65 * Math.abs(Math.cos(time * 0.8 + i)), 1);
    ctx.beginPath();
    ctx.roundRect(-long * 0.3, -long / 2, long * 0.6, long, falls === "leaves" ? [long * 0.5, 0, long * 0.5, 0] : long * 0.3);
    ctx.fill();
    ctx.restore();
  }
  ctx.globalAlpha = 1;
}

/** Clouds are pills, like everything else here. */
function clouds(view: View): void {
  const { ctx, w, h, u, time } = view;
  ctx.fillStyle = css(on(view, WHITE, 0.6, 0.07));
  for (let i = 0; i < 4; i++) {
    const long = u * mix(0.2, 0.34, noise(i, 21));
    const thick = long * 0.23;
    const x = ((i * 0.27 + 0.1 * noise(i, 20) + time * 0.006 * (1 + (i % 2))) % 1) * (w + long * 2) - long;
    // High up, where they leave the words alone.
    const y = h * (0.14 + 0.2 * noise(i, 22));
    ctx.beginPath();
    ctx.roundRect(x - long / 2, y, long, thick, thick / 2);
    ctx.fill();
    dot(ctx, x + long * 0.06, y + thick * 0.1, thick * 0.82);
    dot(ctx, x - long * 0.2, y + thick * 0.28, thick * 0.55);
  }
}

/**
 * A landscape. `travel` moves the hills past. The sun is `across` the page,
 * from 0 to 1, and `up` from the bottom of it.
 */
export function landscape(view: View, name: LandName, travel: number, across: number, up: number): void {
  const { ctx, w, h, u } = view;
  const scene: Land = LANDS[name];
  const tone = (color: Rgb, night: number): string => css(scene.night ? color : on(view, color, 1, night));
  ctx.fillStyle = tone(scene.sun, 0.62);
  dot(ctx, w * across, h * (1 - up), u * 0.12);
  if (scene.falls === "clouds") {
    clouds(view);
  } else if (scene.falls === "stars") {
    falling(view, scene);
  }
  scene.hills.forEach((color, layer) => {
    ctx.fillStyle = tone(view.dark && !scene.night ? rich(color) : color, 0.13 + layer * 0.06);
    hill(view, layer, travel * 3);
  });
  if (scene.falls !== "clouds" && scene.falls !== "stars") {
    falling(view, scene);
  }
}

/* ---------- The other scenes ---------- */

/** Music: sound goes out from the record in rings. */
export function rings(view: View, beat: number): void {
  const { ctx, cx, cy, w, h, u } = view;
  const step = u * 0.15;
  const flow = beat * 0.42;
  const reach = Math.hypot(w, h) / 2 + step;
  const color = hex("#f58f77");
  for (let k = Math.ceil(reach / step); k >= 0; k--) {
    const r = (k + (flow % 1)) * step;
    // A ring keeps its tone all the way out, and fades into the paper.
    const deep = (k - Math.floor(flow)) % 2 === 0 ? 1 : 0.35;
    const strength = deep * (1 - span(r, u * 0.1, reach) * 0.85);
    ctx.fillStyle = css(on(view, color, 0.3 * strength, 0.2 * strength));
    dot(ctx, cx, cy, r);
  }
}

/** The timer: the whole page is the dial, and the time left is its colour. */
export function sweep(view: View, left: number): void {
  if (left <= 0) {
    return;
  }
  const { ctx, cx, cy, w, h } = view;
  ctx.fillStyle = css(on(view, hex("#ffd35c"), 0.5, 0.17));
  ctx.beginPath();
  ctx.moveTo(cx, cy);
  ctx.arc(cx, cy, Math.hypot(w, h), -TAU / 4, -TAU / 4 + TAU * Math.min(left, 0.99999));
  ctx.fill();
}

/** Search: every letter puts away more of the apps in the back as well. */
export function tiles(view: View, typed: number): void {
  const { ctx, cx, cy, w, h, u, time } = view;
  const step = u * 0.3;
  const drift = time * 0.035;
  const whole = Math.floor(drift);
  const columns = Math.ceil(w / step / 2) + 2;
  const rows = Math.ceil(h / step / 2) + 2;
  const colors = ["#8fd9ad", "#ffffff", "#b9e6f2", "#fdeeb0"].map(hex);
  for (let row = -rows; row <= rows; row++) {
    for (let column = -columns; column <= columns; column++) {
      // The tiles keep their colours while they drift over the edge.
      const id = Math.abs((column - whole) * 31 + (row - whole) * 57 + 4000);
      const first = noise(id, 31) < 0.5;
      const away = Math.hypot(column, row) / (columns + rows);
      const gone = first ? span(typed, 0.3 + away * 0.2, 0.5 + away * 0.2) : span(typed, 0.6 + away * 0.2, 0.8 + away * 0.2);
      const size = step * 0.8 * (1 - gone ** 2);
      if (size < 1) {
        continue;
      }
      const x = cx + (column + (drift % 1)) * step;
      const y = cy + (row + (drift % 1)) * step;
      ctx.fillStyle = css(on(view, colors[id % colors.length] ?? WHITE, 0.36, 0.07));
      ctx.beginPath();
      ctx.roundRect(x - size / 2, y - size / 2, size, size, size * 0.28);
      ctx.fill();
    }
  }
}

/** The end: the button sends out every colour the page has been. */
export function echoes(view: View, from: { x: number; y: number; w: number; h: number }, colors: readonly Rgb[]): void {
  const { ctx, w, h, u, time } = view;
  const step = u * 0.125;
  const flow = time * 0.1;
  const many = Math.ceil(Math.hypot(w, h) / 2 / step) + 1;
  for (let k = many; k >= 0; k--) {
    const out = (k + (flow % 1)) * step;
    const which = (((k - Math.floor(flow)) % colors.length) + colors.length) % colors.length;
    // A new one comes out from under the button in the colour of the paper.
    ctx.fillStyle = css(blend(view.paper, colors[which] ?? WHITE, span(out, 0, step * 1.5)));
    ctx.beginPath();
    ctx.roundRect(from.x - out, from.y - out, from.w + out * 2, from.h + out * 2, from.h / 2 + out);
    ctx.fill();
  }
}
