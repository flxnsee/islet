/**
 * The film behind the landing page: sixty rounded rectangles and one disc
 * that never leave the stage. They are a waveform, then a dial, a grid of
 * apps, a snowflake, a flower, a whirl of leaves, a flame, the old taskbar
 * and at last the download button.
 *
 * Every frame is a pure function of the playhead and the clock, so the film
 * runs backwards as well as forwards, and the island's previews can draw
 * any scene of it at any size.
 */
import { type LandName, type View, echoes, landscape, rings, sweep, tiles } from "./backdrop";
import { type Rgb, blend, clamp, css, hex, mix, noise, span } from "./shapes";

/** How many pieces there are: one for each minute on the dial. */
export const PIECES = 60;

export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** Where things of the page are, which the film takes off from or lands on. */
export interface Marks {
  /** The island's line. */
  line: Box;
  /** The album art in it, which drops out of the line. */
  cover: Box;
  /** The download button of the last scene. */
  button: Box;
  /** The section icons in the line. */
  icons: Box[];
}

export interface Look {
  dark: boolean;
  /** The line's own colour. */
  surface: Rgb;
  /** The opening scene wears the theme in season. */
  opening: { paper: Rgb; ink: Rgb; land: LandName };
}

export interface Frame {
  /** The scene, and how far into it: 2.5 is halfway through the third. */
  at: number;
  /** Seconds, for what moves by itself. */
  time: number;
  /** Seconds of music so far: they stop when it does. */
  beat: number;
  /** From 0, paused, to 1, playing. */
  sound: number;
  /** The taskbar turning into the line, from 0 to 1, when the page opens. */
  intro: number;
  pointer: { x: number; y: number; force: number };
  marks: Marks;
  look: Look;
  images: readonly HTMLImageElement[];
  clock: string;
}

interface Piece {
  x: number;
  y: number;
  w: number;
  h: number;
  rot: number;
  /** Radius of two opposite corners, and of the other two. */
  a: number;
  b: number;
  color: Rgb;
  alpha: number;
}

const TAU = Math.PI * 2;

/* ---------- Easing ---------- */

const inOut = (t: number): number => (t < 0.5 ? 8 * t ** 4 : 1 - (-2 * t + 2) ** 4 / 2);
const out = (t: number): number => 1 - (1 - t) ** 4;
const fall = (t: number): number => t * t;
/** Leaves quickly, goes a little too far and comes back, as the island's springs do. */
const spring = (t: number): number =>
  t >= 1 ? 1 : 1 - Math.exp(-6.2 * t) * Math.cos(8.2 * t) * (1 - t ** 3);
/** Crouches, jumps a little too far, and settles. */
const leap = (t: number): number => {
  if (t < 0.16) {
    // Squared, so it starts and stops softly and leaves no crease.
    return -0.035 * Math.sin((t / 0.16) * Math.PI) ** 2;
  }
  const k = (t - 0.16) / 0.84;
  if (k < 0.6) {
    const j = k / 0.6;
    return 1.05 * (j < 0.5 ? 4 * j ** 3 : 1 - (-2 * j + 2) ** 3 / 2);
  }
  const rest = (k - 0.6) / 0.4;
  return 1 + 0.05 * Math.cos(rest * Math.PI * 1.5) * (1 - rest);
};

/* ---------- Colour: one paper and one ink per scene ---------- */

export interface Tone {
  paper: Rgb;
  ink: Rgb;
}

const tone = (paper: string, ink: string): Tone => ({ paper: hex(paper), ink: hex(ink) });

const MUSIC = tone("#ffdcd2", "#7a3425");
const TIMER = tone("#fff0bf", "#624708");
const SEARCH = tone("#d3f1de", "#1d5739");
const BACK = tone("#d3e6f8", "#28425e");
const GET = tone("#e6defa", "#46378a");
const SEASONS: readonly Tone[] = [
  tone("#d6e8f9", "#234a73"),
  tone("#ffe1e8", "#8c2c4c"),
  tone("#fbe2bd", "#7d3a12"),
  tone("#2a1738", "#ffd9a8"),
];
export const SEASON_IDS = ["winter", "spring", "autumn", "halloween"] as const;

/** When each scene starts turning into the next one. */
const TURN = [0.16, 0.66, 0.72, 0.7, 0.88, 0.56, 1] as const;
export const SCENES = TURN.length;

export interface Turning {
  from: number;
  to: number;
  /** How long it plays. */
  seconds: number;
}

/** Every stretch of the film in which one thing turns into another. */
export const TURNS: readonly Turning[] = [
  ...[1.5, 1.2, 1.3, 1.2, 1.2, 1.3].map((seconds, scene) => ({ from: scene + (TURN[scene] ?? 1), to: scene + 1, seconds })),
  // The seasons turn within their scene.
  ...[0, 1, 2].map((season) => ({
    from: 4 + (TURN[4] * (season + 0.55)) / 4,
    to: 4 + (TURN[4] * (season + 1)) / 4,
    seconds: 1,
  })),
].sort((a, b) => a.from - b.from);

/** The scene on stage: the next one once it is half way in. */
export function sceneAt(at: number): number {
  const scene = Math.min(Math.floor(at), SCENES - 1);
  return at - scene > ((TURN[scene] ?? 1) + 1) / 2 ? scene + 1 : scene;
}

const TILES = ["#c9b9f5", "#ffb9a5", "#ffdb78", "#a3cdf2", "#f6a9ba", "#ffffff"].map(hex);
const BAR = { light: hex("#c3c8d7"), dark: hex("#3a3c4a") };

/** In the dark a scene keeps its colour: the paper is its ink, put out. */
const atNight = ({ paper, ink }: Tone): Tone => ({
  paper: blend([8, 8, 12], ink, 0.42),
  ink: blend(paper, ink, 0.04),
});

/** Where the seasons are: which one, and how far into turning into the next. */
function seasonAt(progress: number): { season: number; turn: number } {
  const at = Math.min(progress * 4, 3.999);
  const season = Math.floor(at);
  return { season, turn: season === 3 ? 0 : span(at - season, 0.55, 1) };
}

/** The paper and ink of a scene. */
function toneOf(scene: number, look: Look, season = 0): Tone {
  if (scene === 0) {
    return look.opening;
  }
  const day = [MUSIC, MUSIC, TIMER, SEARCH, SEASONS[season] ?? SEASONS[0], BACK, GET][scene] ?? GET;
  // Halloween happens at night either way.
  return look.dark && !(scene === 4 && season === 3) ? atNight(day) : day;
}

/** What the words over the film are drawn in at `at`. */
export function inkAt(scene: number, at: number, look: Look): Tone {
  if (scene !== 4) {
    return toneOf(scene, look);
  }
  const { season, turn } = seasonAt(span(at - 4, 0, TURN[4]));
  const now = toneOf(4, look, season);
  const next = toneOf(4, look, Math.min(season + 1, 3));
  const t = span(turn, 0.45, 0.7);
  return { paper: blend(now.paper, next.paper, t), ink: blend(now.ink, next.ink, t) };
}

/** The season the film is in, or `null` outside that scene. */
export function seasonOf(at: number): number | null {
  if (at < 3.9 || at > 4.94) {
    return null;
  }
  const { season, turn } = seasonAt(span(at - 4, 0, TURN[4]));
  return turn > 0.5 ? season + 1 : season;
}

/** The season as the words roll: 1.5 is halfway from spring to autumn. */
export function seasonRoll(at: number): number {
  const { season, turn } = seasonAt(span(at - 4, 0, TURN[4]));
  return season + inOut(span(turn, 0.25, 0.85));
}

/** How far the words of `scene` have come in, and gone again. */
export function wordsAt(scene: number, at: number): { come: number; go: number } {
  const turn = TURN[scene] ?? 1;
  const before = TURN[scene - 1] ?? 0;
  return {
    come: scene === 0 ? 1 : span(at, scene - (1 - before) * 0.42, scene - 0.005),
    go: scene === SCENES - 1 ? 0 : span(at - scene, turn, turn + (1 - turn) * 0.34),
  };
}

/** The minutes left on the dial, in milliseconds, or `null` while there is no dial. */
export function dialAt(at: number): number | null {
  return at < 1.9 || at > 2.8 ? null : 25 * 60_000 * (1 - span(at - 2, 0.04, TURN[2] - 0.05));
}

/* ---------- Formations ---------- */

interface Stage {
  w: number;
  h: number;
  cx: number;
  cy: number;
  /** What sizes are measured in: the smaller side of the stage. */
  u: number;
  bar: number;
  frame: Frame;
}

const piece = (
  x: number,
  y: number,
  w: number,
  h: number,
  rot: number,
  color: Rgb,
  a = Math.min(w, h) / 2,
  b = a,
  alpha = 1,
): Piece => ({ x, y, w, h, rot, a, b, color, alpha });

const discRadius = ({ u }: Stage): number => u * 0.17;
const dialRadius = ({ u }: Stage): number => u * 0.31;

/** Music: one bar after another across the whole width. */
function waveHeight(s: Stage, i: number): number {
  const { time, sound, pointer } = s.frame;
  const x = ((i + 0.5) / PIECES) * s.w;
  const far = Math.abs(i + 0.5 - PIECES / 2) / (PIECES / 2);
  const beat =
    Math.abs(Math.sin(time * 2.3 + i * 0.52) * 0.6 + Math.sin(time * 3.7 - i * 0.91) * 0.4) *
    (1 - 0.72 * far ** 1.4);
  const near = pointer.force * Math.exp(-(((x - pointer.x) / (s.u * 0.13)) ** 2));
  return s.u * (0.022 + (0.44 * beat + 0.14 * near) * sound);
}

const waveWidth = (s: Stage): number => Math.min((s.w / PIECES) * 0.44, 11);
const waveColor = (s: Stage): Rgb => (s.frame.look.dark ? hex("#e79a86") : hex("#f39a82"));

function tick(s: Stage, i: number, progress: number): { w: number; h: number; color: Rgb; alpha: number } {
  // The ends of the wave meet at the top, so it fills the dial backwards.
  const order = PIECES - 1 - i;
  const left = clamp((1 - progress) * PIECES - order + 0.5);
  const long = order % 5 === 4 ? 0.066 : 0.042;
  const { ink } = toneOf(2, s.frame.look);
  return {
    w: Math.max(s.u * 0.0105, 2.5),
    h: s.u * long * mix(0.42, 1, left),
    color: blend(ink, hex("#e2961f"), left),
    alpha: mix(0.26, 1, left),
  };
}

/**
 * The wave and the dial are one line of bars, bent: straight at `bend` 0,
 * and a full circle at 1.
 */
function bent(s: Stage, i: number, bend: number, progress: number): Piece {
  const along = (i + 0.5) / PIECES - 0.5;
  const radius = dialRadius(s);
  const turn = Math.max(bend, 0.0001) * TAU;
  const length = mix(s.w, TAU * radius, out(span(bend, 0, 0.8)));
  const rho = length / turn;
  const base = s.cy + radius * bend;
  const mark = tick(s, i, progress);
  const t = inOut(span(bend, 0.1, 0.9));
  const w = mix(waveWidth(s), mark.w, t);
  return piece(
    s.cx + rho * Math.sin(turn * along),
    base - rho * (1 - Math.cos(turn * along)),
    w,
    mix(waveHeight(s, i), mark.h, t),
    -turn * along,
    blend(waveColor(s), mark.color, t),
    w / 2,
    w / 2,
    mix(1, mark.alpha, t),
  );
}

/** The apps the typed letters leave, and the one they find. */
const FOUND = 24;
const STILL = new Set([7, 16, FOUND, 35, 43, 52]);

/** Search: every installed app, until you type. */
function grid(s: Stage, i: number, progress: number): Piece {
  const columns = s.w > s.h * 0.85 ? 10 : 6;
  const rows = PIECES / columns;
  const step = Math.min((s.w * 0.86) / columns, (s.h * 0.46) / rows);
  const size = step * 0.66;
  const column = i % columns;
  const row = Math.floor(i / columns);
  const x = s.cx + (column - (columns - 1) / 2) * step;
  const y = s.cy + s.h * 0.035 + (row - (rows - 1) / 2) * step;
  const color = TILES[(column * 5 + row * 2 + (row >> 1)) % TILES.length] ?? TILES[0];
  const home = { c: FOUND % columns, r: Math.floor(FOUND / columns) };
  const away = Math.hypot(column - home.c, row - home.r) / 12;
  if (i === FOUND) {
    const grow = spring(span(progress, 0.6, 0.92));
    const big = mix(size, s.u * 0.24, grow);
    return piece(mix(x, s.cx, grow), mix(y, s.cy + s.h * 0.035, grow), big, big, 0, hex("#a3cdf2"), big * 0.28);
  }
  const typed = STILL.has(i) ? 0.6 : 0.3;
  const gone = out(span(progress, typed + away * 0.16, typed + 0.16 + away * 0.16));
  // The others stay as dots, and make room when the app grows.
  const room = spring(span(progress, 0.6, 0.92)) * s.u * 0.1;
  const push = Math.hypot(x - s.cx, y - s.cy) || 1;
  const side = mix(size, step * 0.13, gone);
  return piece(
    x + ((x - s.cx) / push) * room,
    // Less upwards, where the letters are.
    y + ((y - s.cy) / push) * room * 0.2,
    side,
    side,
    0,
    blend(color, toneOf(3, s.frame.look).ink, gone * 0.6),
    side * mix(0.28, 0.5, gone),
    undefined,
    mix(1, 0.4, gone),
  );
}

function snowflake(s: Stage, i: number): Piece {
  const arm = i % 6;
  const j = Math.floor(i / 6);
  const turn = (arm / 6) * TAU + s.frame.time * 0.14;
  const breathe = 1 + 0.03 * Math.sin(s.frame.time * 1.4 + j);
  const main = s.frame.look.dark ? hex("#e3f0ff") : hex("#4d88c8");
  const soft = s.frame.look.dark ? hex("#8fbdec") : hex("#93bee9");
  const thick = s.u * 0.021;
  if (j < 6) {
    const far = s.u * (0.045 + j * 0.054) * breathe;
    return piece(s.cx + Math.cos(turn) * far, s.cy + Math.sin(turn) * far, thick, s.u * 0.046, turn + Math.PI / 2, j % 2 === 0 ? main : soft);
  }
  const side = j % 2 === 0 ? 1 : -1;
  const outer = j >= 8;
  const from = s.u * (outer ? 0.235 : 0.145) * breathe;
  const branch = turn + side * (Math.PI / 3.4);
  const reach = s.u * (outer ? 0.048 : 0.062);
  return piece(
    s.cx + Math.cos(turn) * from + Math.cos(branch) * reach,
    s.cy + Math.sin(turn) * from + Math.sin(branch) * reach,
    thick,
    reach * 1.35,
    branch + Math.PI / 2,
    outer ? main : soft,
  );
}

function flower(s: Stage, i: number): Piece {
  const { time } = s.frame;
  if (i < 22) {
    const turn = (i / 22) * TAU + time * 0.1;
    const far = s.u * (0.25 + 0.012 * Math.sin(time * 1.6 + i * 1.7));
    return piece(s.cx + Math.cos(turn) * far, s.cy + Math.sin(turn) * far, s.u * 0.058, s.u * 0.17, turn + Math.PI / 2, i % 2 === 0 ? hex("#ffffff") : hex("#fbc3d1"));
  }
  if (i < 38) {
    const turn = ((i - 22) / 16) * TAU - time * 0.14;
    const far = s.u * 0.135;
    return piece(s.cx + Math.cos(turn) * far, s.cy + Math.sin(turn) * far, s.u * 0.046, s.u * 0.1, turn + Math.PI / 2, i % 2 === 0 ? hex("#f391ab") : hex("#f7adc0"));
  }
  const k = i - 38;
  const turn = k * 2.39996 + time * 0.2;
  const far = s.u * 0.0175 * Math.sqrt(k);
  const size = s.u * 0.03;
  return piece(s.cx + Math.cos(turn) * far, s.cy + Math.sin(turn) * far, size, size, turn, k % 3 === 0 ? hex("#f4b52e") : hex("#fbd163"));
}

const RUST = ["#d9772c", "#eaa637", "#b54f1d", "#ce5a3a", "#f0bd5c"].map(hex);

function leaves(s: Stage, i: number): Piece {
  const { time } = s.frame;
  const far = 0.07 + 0.36 * Math.sqrt(noise(i, 1));
  // The middle of a whirl turns faster than its edge.
  const turn = i * 2.39996 + time * (0.2 + 0.11 / (far + 0.1));
  const size = s.u * mix(0.045, 0.085, noise(i, 2));
  const tumble = 0.45 + 0.55 * Math.abs(Math.cos(time * 0.9 + i));
  return piece(
    s.cx + Math.cos(turn) * far * s.u * 1.12,
    s.cy + Math.sin(turn) * far * s.u * 0.86 + Math.sin(time + i) * s.u * 0.012,
    size * tumble,
    size,
    turn + i,
    RUST[i % RUST.length] ?? RUST[0],
    size * 0.9 * tumble,
    size * 0.05,
  );
}

function flame(s: Stage, i: number): Piece {
  const { time } = s.frame;
  const life = (i * 0.61803 + time * (0.3 + 0.14 * noise(i, 4))) % 1;
  const body = Math.sin(Math.PI * Math.min(1, life * 0.86 + 0.16)) ** 1.2 * (1 - life) ** 0.35;
  const lean = Math.sin(time * 2.6 + life * 5) * 0.045 * life;
  const size = s.u * (0.012 + 0.088 * (1 - life) ** 0.8) * Math.min(1, life * 9);
  const hot = blend(hex("#ffe08a"), hex("#ff9a3d"), span(life, 0.05, 0.45));
  return piece(
    s.cx + ((noise(i, 3) - 0.5) * 0.42 * body + lean) * s.u,
    s.cy + s.u * (0.27 - 0.62 * life),
    size,
    size,
    Math.PI / 4 + Math.sin(time + i) * 0.3,
    blend(hot, hex("#c8396b"), span(life, 0.45, 0.95)),
    size * 0.32,
  );
}

const season = (s: Stage, i: number, which: number): Piece =>
  ([snowflake, flower, leaves, flame][which] ?? flame)(s, i);

/** The old taskbar: the pieces side by side along the bottom edge. */
function taskbar(s: Stage, i: number): Piece {
  // A little wider than the stage, to hide its ends.
  const spill = 24;
  const w = (s.w + spill * 2) / PIECES;
  const color = s.frame.look.dark ? BAR.dark : BAR.light;
  return piece((i + 0.5) * w - spill, s.h - s.bar / 2, w + 0.8, s.bar, 0, color, 0);
}

/** A pill cut into slices, as tall as the pill is where they are. */
function slice({ x, y, w, h }: Box, i: number, color: Rgb): Piece {
  const at = ((i + 0.5) / PIECES) * w;
  const r = h / 2;
  const end = Math.min(at, w - at);
  const tall = end >= r ? h : 2 * Math.sqrt(Math.max(r * r - (r - end) ** 2, 0));
  return piece(x + at, y + r, w / PIECES + 0.8, tall, 0, color, 0);
}

/* ---------- Turning one formation into the next ---------- */

interface Turn {
  /** How much later the last piece starts than the first, from 0 to 1. */
  stagger: number;
  /** A piece's place in that order, from 0 to 1. */
  order: (i: number) => number;
  ease: (t: number) => number;
  /** How far a piece swings off the straight path, as a part of its length. */
  swing?: number;
  /** Extra turns on the way. */
  spin?: number;
}

const fromMiddle = (i: number): number => Math.abs(i + 0.5 - PIECES / 2) / (PIECES / 2);

function between(from: Piece, to: Piece, i: number, t: number, how: Turn): Piece {
  const local = clamp(t * (1 + how.stagger) - how.stagger * how.order(i));
  const k = how.ease(local);
  const plain = inOut(local);
  const swing = Math.sin(local * Math.PI) * (how.swing ?? 0) * (i % 2 === 0 ? 1 : -1);
  return {
    x: mix(from.x, to.x, k) - (to.y - from.y) * swing,
    y: mix(from.y, to.y, k) + (to.x - from.x) * swing,
    w: Math.max(mix(from.w, to.w, plain), 0),
    h: Math.max(mix(from.h, to.h, plain), 0),
    rot: mix(from.rot, to.rot, plain) + (how.spin ?? 0) * TAU * plain,
    a: Math.max(mix(from.a, to.a, plain), 0),
    b: Math.max(mix(from.b, to.b, plain), 0),
    color: blend(from.color, to.color, plain),
    alpha: mix(from.alpha, to.alpha, plain),
  };
}

const SCATTER: Turn = { stagger: 0.55, order: (i) => i / PIECES, ease: spring, swing: 0.16, spin: 0.5 };
const BLOOM: Turn = { stagger: 0.4, order: (i) => noise(i, 5), ease: spring, swing: 0.22, spin: 0.5 };
const RAIN: Turn = { stagger: 0.6, order: (i) => noise(i, 6), ease: (t) => fall(t) };
/** The middle leads and the ends follow, so the bar bends like a ribbon.
    Squared, so it is round at the top. */
const RIBBON: Turn = { stagger: 0.3, order: (i) => fromMiddle(i) ** 2, ease: leap };

/** The pieces of the film at its playhead, or none while the stage is empty. */
function pieces(s: Stage): Piece[] {
  const { at, intro, marks, look } = s.frame;
  const all = (make: (i: number) => Piece): Piece[] => Array.from({ length: PIECES }, (_, i) => make(i));
  if (intro < 1) {
    return all((i) => between(taskbar(s, i), slice(marks.line, i, look.surface), i, intro, RIBBON));
  }
  const scene = Math.min(Math.floor(at), SCENES - 1);
  const p = at - scene;
  const start = TURN[scene] ?? 1;
  const turn = scene === SCENES - 1 ? 0 : span(p, start, 1);
  switch (scene) {
    case 0: {
      // The disc lands, and the wave runs out from under it.
      const run = span(turn, 0.56, 1);
      return run === 0
        ? []
        : all((i) => {
            const full = bent(s, i, 0, 0);
            const grown = spring(clamp(run * 1.6 - fromMiddle(i) * 0.6));
            return { ...full, h: full.h * Math.max(grown, 0), alpha: clamp(grown * 4) };
          });
    }
    case 1:
      return all((i) => bent(s, i, inOut(turn), 0));
    case 2: {
      const drained = span(p, 0.04, start - 0.05);
      // It rings when the time is up.
      const ring = Math.sin(span(turn, 0, 0.4) * Math.PI * 6) * 0.06;
      return all((i) => {
        const on = bent(s, i, 1, drained);
        const dx = on.x - s.cx;
        const dy = on.y - s.cy;
        const rung = {
          ...on,
          x: s.cx + dx * Math.cos(ring) - dy * Math.sin(ring),
          y: s.cy + dx * Math.sin(ring) + dy * Math.cos(ring),
          rot: on.rot + ring,
        };
        return between(rung, grid(s, i, 0), i, turn, SCATTER);
      });
    }
    case 3:
      return all((i) => between(grid(s, i, span(p, 0.02, start)), snowflake(s, i), i, turn, BLOOM));
    case 4: {
      const now = seasonAt(span(p, 0, start));
      return all((i) =>
        turn > 0
          ? between(flame(s, i), taskbar(s, i), i, turn, RAIN)
          : now.turn === 0
            ? season(s, i, now.season)
            : between(season(s, i, now.season), season(s, i, now.season + 1), i, now.turn, BLOOM),
      );
    }
    case 5:
      return all((i) => between(taskbar(s, i), slice(marks.button, i, toneOf(6, look).ink), i, turn, RIBBON));
    default:
      return all((i) => slice(marks.button, i, toneOf(6, look).ink));
  }
}

/* ---------- Drawing ---------- */

const FONT = `"Segoe UI Variable Display", "Segoe UI", system-ui, sans-serif`;

function paper(ctx: CanvasRenderingContext2D, s: Stage): void {
  const { at, look } = s.frame;
  const scene = Math.min(Math.floor(at), SCENES - 1);
  const p = at - scene;
  const start = TURN[scene] ?? 1;
  let now = toneOf(scene, look);
  let next: Tone | null = null;
  let wipe = 0;
  let x = s.cx;
  let y = s.cy;
  if (scene === 4) {
    const { season, turn } = seasonAt(span(p, 0, start));
    now = toneOf(4, look, season);
    next = turn > 0 ? toneOf(4, look, season + 1) : null;
    wipe = span(turn, 0.25, 0.95);
  }
  if (p > start && scene < SCENES - 1) {
    next = toneOf(scene + 1, look);
    // The first one spreads from where the disc hits.
    wipe = scene === 0 ? span(p, start + (1 - start) * 0.54, 1) : span(p, start + (1 - start) * 0.2, 1);
    if (scene === 4) {
      y = s.h;
    } else if (scene === 5) {
      x = s.frame.marks.button.x + s.frame.marks.button.w / 2;
      y = s.frame.marks.button.y + s.frame.marks.button.h / 2;
    }
  }
  const which = scene === 4 ? seasonAt(span(p, 0, start)).season : 0;
  const radius = inOut(wipe) * Math.hypot(s.w, s.h);
  // The next one covers all of it before the circle is done.
  const covered = next !== null && radius > Math.hypot(Math.max(x, s.w - x), Math.max(y, s.h - y));
  if (!covered) {
    wallpaper(ctx, s, scene, now.paper, which);
  }
  if (next !== null && radius > 0) {
    ctx.save();
    ctx.beginPath();
    ctx.arc(x, y, radius, 0, TAU);
    ctx.clip();
    if (scene === 4 && p <= start) {
      wallpaper(ctx, s, 4, next.paper, which + 1);
    } else {
      wallpaper(ctx, s, scene + 1, next.paper, 0);
    }
    ctx.restore();
  }
}

/** The paper of one scene, with what is on it. */
function wallpaper(ctx: CanvasRenderingContext2D, s: Stage, scene: number, paper: Rgb, which: number): void {
  const { at, time, beat, look, marks } = s.frame;
  const view: View = { ctx, w: s.w, h: s.h, cx: s.cx, cy: s.cy, u: s.u, time, dark: look.dark, paper };
  ctx.fillStyle = css(paper);
  ctx.fillRect(0, 0, s.w, s.h);
  switch (scene) {
    case 0:
      // The sun is low, clear of the headline, and sets as you leave.
      landscape(view, look.opening.land, 0.86 + at * 0.1, 0.82, 0.3 - at * 0.25);
      break;
    case 1:
      rings(view, beat);
      break;
    case 2:
      sweep(view, 1 - span(at - 2, 0.04, TURN[2] - 0.05));
      break;
    case 3:
      tiles(view, span(at - 3, 0.02, TURN[3]));
      break;
    case 4: {
      // A year goes by, and the sun crosses the sky once: quickly past the
      // middle, where the flower and the leaves are.
      const year = span(at - 4, 0, TURN[4]);
      // On a phone there is only room above them.
      const high = s.w < s.h ? 0.74 : 0.56;
      const across = mix(year, inOut(span(year, 0.34, 0.58)), 0.8);
      landscape(view, SEASON_IDS[which] ?? "winter", year, mix(0.13, 0.87, across), high + 0.2 * Math.sin(across * Math.PI));
      break;
    }
    case 5:
      landscape(view, "desktop", 0.2 + (at - 5) * 0.3, 0.16, 0.74);
      break;
    default:
      echoes(view, marks.button, [GET, SEASONS[0], SEARCH, TIMER, MUSIC, SEASONS[1]].map((each) => (look.dark ? atNight(each ?? GET) : (each ?? GET)).paper));
  }
}

/** The album art: drops out of the line, lands, plays, and makes way for the time. */
function disc(ctx: CanvasRenderingContext2D, s: Stage): void {
  const { at, beat, marks } = s.frame;
  if (at <= TURN[0] || at >= 2) {
    return;
  }
  const { cover } = marks;
  const full = discRadius(s);
  let x = s.cx;
  let y = s.cy;
  let r = full;
  let squash = 0;
  if (at < 1) {
    const turn = span(at, TURN[0], 1);
    const drop = span(turn, 0, 0.56);
    x = mix(cover.x + cover.w / 2, s.cx, inOut(drop));
    y = mix(cover.y + cover.h / 2, s.cy, fall(drop));
    r = mix(cover.w / 2, full, fall(drop));
    // Long while it falls, flat when it hits, then it settles.
    const rest = span(turn, 0.56, 1);
    squash = rest === 0 ? -0.16 * drop * Math.sin(drop * Math.PI * 0.5) : 0.3 * Math.exp(-4.5 * rest) * Math.cos(rest * 15) * (1 - rest);
  } else {
    r = full * (1 - inOut(span(at - 1, TURN[1], TURN[1] + 0.2)));
  }
  if (r < 0.5) {
    return;
  }
  ctx.save();
  ctx.translate(x, y);
  ctx.scale(1 + squash, 1 - squash);
  ctx.rotate(at * 5 + beat * 0.8);
  const art = ctx.createLinearGradient(-r * 0.7, -r * 0.8, r * 0.7, r * 0.8);
  art.addColorStop(0, "#ffd0b5");
  art.addColorStop(0.55, "#f6a6b8");
  art.addColorStop(1, "#c9b6f2");
  ctx.fillStyle = art;
  ctx.beginPath();
  ctx.arc(0, 0, r, 0, TAU);
  ctx.fill();
  // Grooves that do not go all the way round, so you see it turn.
  ctx.lineCap = "round";
  ctx.strokeStyle = "rgb(255 255 255 / 55%)";
  ctx.lineWidth = Math.max(r * 0.028, 0.5);
  for (const [far, from, long] of [
    [0.84, 0.3, 1.5],
    [0.84, 3.5, 0.9],
    [0.68, 1.2, 2.1],
    [0.52, 4, 1.4],
    [0.52, 0.6, 0.6],
  ] as const) {
    ctx.beginPath();
    ctx.arc(0, 0, r * far, from, from + long);
    ctx.stroke();
  }
  ctx.fillStyle = css(toneOf(1, s.frame.look).paper);
  ctx.beginPath();
  ctx.arc(0, 0, r * 0.2, 0, TAU);
  ctx.fill();
  ctx.restore();
}

function words(
  ctx: CanvasRenderingContext2D,
  text: string,
  x: number,
  y: number,
  size: number,
  color: Rgb,
  scale: number,
  alpha: number,
): void {
  if (scale <= 0.01 || alpha <= 0.01) {
    return;
  }
  ctx.save();
  ctx.translate(x, y);
  ctx.scale(scale, scale);
  ctx.globalAlpha = alpha;
  ctx.font = `600 ${size}px ${FONT}`;
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.fillStyle = css(color);
  ctx.fillText(text, 0, 0);
  ctx.restore();
}

/** The time left, in the middle of the dial. Digits keep their places. */
function digits(ctx: CanvasRenderingContext2D, s: Stage): void {
  const { at } = s.frame;
  const left = dialAt(Math.min(Math.max(at, 2), 2.7));
  const come = spring(span(at, 1.86, 2));
  const go = inOut(span(at - 2, TURN[2], TURN[2] + 0.07));
  if (at < 1.86 || go === 1 || left === null) {
    return;
  }
  const seconds = Math.ceil(left / 1000);
  const text = `${String(Math.floor(seconds / 60)).padStart(2, "0")}:${String(seconds % 60).padStart(2, "0")}`;
  const size = s.u * 0.135;
  const step = size * 0.58;
  [...text].forEach((digit, i) => {
    const x = s.cx + (i - 2) * step + (i === 2 ? 0 : i < 2 ? size * 0.11 : -size * 0.11);
    words(ctx, digit, x, s.cy - (digit === ":" ? size * 0.07 : 0), size, toneOf(2, s.frame.look).ink, come * (1 - go), clamp(come * 2));
  });
}

/** What is typed, and the picture on the app it finds. */
function query(ctx: CanvasRenderingContext2D, s: Stage, tile: Piece | undefined): void {
  const { at, time } = s.frame;
  const scene = at - 3;
  if (scene < -0.1 || scene > 0.84) {
    return;
  }
  const progress = span(scene, 0.02, TURN[3]);
  const { ink } = toneOf(3, s.frame.look);
  const gone = span(scene, TURN[3], TURN[3] + 0.06);
  const size = s.u * 0.085;
  const text = progress < 0.3 ? "" : progress < 0.6 ? "p" : "ph";
  const y = s.h * 0.175 + 8;
  ctx.save();
  ctx.globalAlpha = span(scene, -0.1, 0) * (1 - gone);
  ctx.font = `600 ${size}px ${FONT}`;
  ctx.textAlign = "left";
  ctx.textBaseline = "middle";
  ctx.fillStyle = css(ink);
  const wide = ctx.measureText(text).width;
  ctx.fillText(text, s.cx - wide / 2, y);
  if (time % 1.1 < 0.65) {
    ctx.beginPath();
    ctx.roundRect(s.cx + wide / 2 + size * 0.08, y - size * 0.46, Math.max(size * 0.06, 1), size * 0.92, size * 0.03);
    ctx.fill();
  }
  ctx.restore();

  // The picture is on the tile, wherever the tile goes.
  const grown = spring(span(progress, 0.68, 0.95)) * (1 - inOut(span(scene, TURN[3] + 0.04, TURN[3] + 0.12)));
  if (grown > 0.01 && tile !== undefined) {
    ctx.save();
    ctx.translate(tile.x, tile.y);
    ctx.rotate(tile.rot);
    ctx.scale(tile.w * grown, tile.h * grown);
    ctx.beginPath();
    ctx.roundRect(-0.5, -0.5, 1, 1, 0.28);
    ctx.clip();
    ctx.fillStyle = "#fff6d8";
    ctx.beginPath();
    ctx.arc(0.17, -0.17, 0.11, 0, TAU);
    ctx.fill();
    ctx.lineJoin = "round";
    for (const [color, x0, peak, x1] of [
      ["#6fa8dc", -0.1, -0.02, 0.62],
      ["#3f7ab5", -0.62, -0.12, 0.3],
    ] as const) {
      ctx.fillStyle = color;
      ctx.beginPath();
      ctx.moveTo(x0, 0.55);
      ctx.lineTo((x0 + x1) / 2, peak);
      ctx.lineTo(x1, 0.55);
      ctx.fill();
    }
    ctx.restore();
  }
}

const barHeight = (h: number): number => Math.min(52, h * 0.1);
const iconStep = (w: number, count: number): number => Math.min(46, w / (count + 2));

/** The icon on the old taskbar under a point of the stage, if there is one. */
export function iconAt(x: number, y: number, w: number, h: number, count: number): number | null {
  const icon = Math.round((x - w / 2) / iconStep(w, count) + (count - 1) / 2);
  return y > h - barHeight(h) && icon >= 0 && icon < count ? icon : null;
}

/** The section icons, riding on the taskbar: the pieces carry them. */
function riders(ctx: CanvasRenderingContext2D, s: Stage, list: readonly Piece[]): void {
  const { at, intro, images, marks, clock } = s.frame;
  const opening = intro < 1;
  const show = opening ? 1 : at >= 4.9 && at < 6 ? span(at, 4.97, 5) * (1 - span(at - 5, TURN[5], TURN[5] + 0.09)) : 0;
  if (show === 0 || list.length === 0) {
    return;
  }
  const step = iconStep(s.w, images.length);
  images.forEach((image, i) => {
    const from = s.cx + (i - (images.length - 1) / 2) * step;
    const mark = marks.icons[i];
    const lead = opening ? clamp(leap(clamp(intro * 1.15 - 0.1))) : 0;
    const x = opening && mark !== undefined ? mix(from, mark.x + mark.w / 2, lead) : from;
    // Whichever slice is under it has its height.
    const under = list.reduce((a, b) => (Math.abs(b.x - x) < Math.abs(a.x - x) ? b : a));
    const pop = opening ? 1 : spring(clamp(show * 1.6 - i * 0.08));
    const size = mix(25, mark?.w || 22, lead) * pop;
    if (image.complete && size > 0.5) {
      ctx.drawImage(image, x - size / 2, under.y - size / 2, size, size);
    }
  });
  const ink: Rgb = s.frame.look.dark ? [237, 237, 240] : [43, 43, 48];
  if (s.w > 620) {
    words(ctx, clock, s.w - 46, s.h - s.bar / 2, 12.5, ink, 1, opening ? 1 - span(intro, 0.05, 0.2) : show);
  }
}

/** Whether the pieces are one thing now: the bar, the line, the button, or on the way. */
const isRibbon = ({ intro, at }: Frame): boolean => intro < 1 || at >= 5;

/** Draws the pieces as one soft band through all of them. */
function ribbon(ctx: CanvasRenderingContext2D, list: readonly Piece[]): void {
  const first = list[0];
  const last = list.at(-1);
  if (first === undefined || last === undefined) {
    return;
  }
  const upper: [number, number][] = [];
  const lower: [number, number][] = [];
  list.forEach((part, i) => {
    const before = list[i - 1] ?? part;
    const after = list[i + 1] ?? part;
    // As thick across a slope as it is on the level.
    const along = Math.hypot(after.x - before.x, after.y - before.y) || 1;
    const nx = (-(after.y - before.y) / along) * (part.h / 2);
    const ny = ((after.x - before.x) / along) * (part.h / 2);
    upper.push([part.x - nx, part.y - ny]);
    lower.push([part.x + nx, part.y + ny]);
  });
  // The round ends close in a tip half a piece further.
  upper.unshift([first.x - first.w / 2, first.y]);
  upper.push([last.x + last.w / 2, last.y]);
  const wide = last.x - first.x || 1;
  const fill = ctx.createLinearGradient(first.x, 0, last.x, 0);
  for (let i = 0; i < list.length; i += 4) {
    const part = list[i] ?? first;
    fill.addColorStop(clamp((part.x - first.x) / wide), css(part.color));
  }
  fill.addColorStop(1, css(last.color));
  ctx.fillStyle = fill;
  ctx.beginPath();
  for (const [x, y] of [...upper, ...lower.reverse()]) {
    ctx.lineTo(x, y);
  }
  ctx.fill();
}

/** Draws one frame on a stage `w` by `h`. */
export function drawFilm(ctx: CanvasRenderingContext2D, w: number, h: number, frame: Frame): void {
  const s: Stage = {
    w,
    h,
    cx: w / 2,
    cy: h * 0.43,
    u: Math.min(w * 1.08, h * 0.92),
    bar: barHeight(h),
    frame,
  };
  paper(ctx, s);
  const list = pieces(s);
  const { pointer, at, intro } = frame;
  // A bar and a button are one thing, so the pointer does not part them.
  const loose = intro >= 1 && at > 1 && at < 4.9 ? pointer.force : 0;
  // At the very end the page's own button has taken its place.
  if (isRibbon(frame) && at < SCENES - 1) {
    ribbon(ctx, list);
  }
  for (const part of isRibbon(frame) ? [] : list) {
    if (part.alpha <= 0.004 || part.w < 0.1 || part.h < 0.1) {
      continue;
    }
    const dx = part.x - pointer.x;
    const dy = part.y - pointer.y;
    const far = Math.hypot(dx, dy) || 1;
    const push = loose * Math.exp(-((far / (s.u * 0.13)) ** 2)) * s.u * 0.05;
    ctx.save();
    ctx.globalAlpha = clamp(part.alpha);
    ctx.fillStyle = css(part.color);
    ctx.translate(part.x + (dx / far) * push, part.y + (dy / far) * push);
    ctx.rotate(part.rot);
    ctx.beginPath();
    const most = Math.min(part.w, part.h);
    const a = Math.min(part.a, most);
    const b = Math.min(part.b, most - a);
    ctx.roundRect(-part.w / 2, -part.h / 2, part.w, part.h, [a, b, a, b]);
    ctx.fill();
    ctx.restore();
  }
  disc(ctx, s);
  digits(ctx, s);
  query(ctx, s, list[FOUND]);
  riders(ctx, s, list);
}

/** The lower edge of the bar on its way up, for uncovering the headline behind it. */
export function ribbonEdge(w: number, h: number, frame: Frame): [number, number][] {
  const s: Stage = { w, h, cx: w / 2, cy: 0, u: 0, bar: barHeight(h), frame };
  const list = pieces(s);
  const first = list[0];
  const last = list.at(-1);
  return first === undefined || last === undefined
    ? []
    : [[0, first.y], ...list.map(({ x, y }): [number, number] => [x, y]), [w, last.y]];
}
