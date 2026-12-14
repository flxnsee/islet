/**
 * The landing page: scrolling moves the playhead of the film, the words of
 * each scene come and go with it, and the island at the top plays along.
 */
import { monthDay, type ThemePayload } from "../../../ui/src/theme";
import { demoThemes } from "../../../ui/src/themeDemo";
import { reducedMotion } from "../../../ui/src/motion";
import {
  type Box,
  type Frame,
  type Look,
  type Marks,
  SCENES,
  SEASON_IDS,
  dialAt,
  iconAt,
  drawFilm,
  inkAt,
  ribbonEdge,
  sceneAt,
  seasonOf,
  seasonRoll,
  wordsAt,
} from "./film";
import { Playhead } from "./playhead";
import { type LandName, isLand } from "./backdrop";
import { type Rgb, css, hex, span } from "./shapes";
import { type Scene, get, startIsland } from "./island";

/** A pastel tile with a glyph, as in the brand banner. */
function tile(fill: string, ink: string, glyph: string): string {
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96" viewBox="0 0 32 32">` +
    `<rect width="32" height="32" rx="9" fill="${fill}"/>` +
    `<g fill="none" stroke="${ink}" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round">${glyph}</g></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

const scenes: Scene[] = [
  { id: "welcome", name: "Welcome", icon: tile("#e6defa", "#5a4a9e", `<rect x="7" y="12.5" width="18" height="7" rx="3.5"/>`) },
  { id: "music", name: "Music", icon: tile("#ffdcd2", "#a3503d", `<path d="M10 13v6M16 9v14M22 12v8"/>`) },
  { id: "timers", name: "Timers", icon: tile("#fff0bf", "#85640c", `<circle cx="16" cy="16" r="8"/><path d="M16 12v4l2.5 2"/>`) },
  { id: "search", name: "Search", icon: tile("#d3f1de", "#2c7550", `<circle cx="15" cy="15" r="6"/><path d="M19.5 19.5L24 24"/>`) },
  { id: "seasons", name: "Seasons", icon: tile("#d8e9f8", "#2f5f88", `<path d="M16 8v16M9 12l14 8M23 12L9 20"/>`) },
  { id: "back", name: "Going back", icon: tile("#ffe3c7", "#94551a", `<path d="M12 9l-4 4 4 4M8 13h10a5 5 0 0 1 0 10h-4"/>`) },
  { id: "download", name: "Download", icon: tile("#fbd6de", "#a33a55", `<path d="M16 8v12M11 15.5l5 5 5-5M10 25h12"/>`) },
];

const root = document.documentElement;
const body = document.body;
const canvas = get<HTMLCanvasElement>("#film");
const context = canvas.getContext("2d", { alpha: false });
const bar = get("#bar");
const line = get("#line");
const sections = [...document.querySelectorAll<HTMLElement>("main section")];
const words = sections.map((section) => section.querySelector<HTMLElement>(".words") ?? section);
const dark = matchMedia("(prefers-color-scheme: dark)");

/* ---------- The playhead ---------- */

/** Where the sections start, and how long they are, in pixels. */
let tops: number[] = [];
let lengths: number[] = [];

/** Where the page opens each scene: past its entrance, with room to play. */
const OPENS = [0, 0.08, 0.03, 0.02, 0.02, 0.1, 0];

/** The stage is as wide as the page, so it and the island share a middle. */
let stageWidth = 0;
let stageHeight = 0;
let stageScale = 1;
/** The height of the window the sections were measured with. */
let layoutHeight = 0;
/** Where the page is scrolled to, in scenes. */
let place = 0;

function layOut(): void {
  let top = 0;
  tops = [];
  lengths = [];
  for (const section of sections) {
    const length = (Number(section.dataset.length) / 100) * layoutHeight;
    section.style.height = `${length}px`;
    tops.push(top);
    lengths.push(length);
    top += length;
  }
}

/** Makes the picture as large as the window, in real pixels. */
function sizeCanvas(): void {
  stageWidth = root.clientWidth;
  stageHeight = innerHeight;
  stageScale = devicePixelRatio;
  canvas.width = Math.round(stageWidth * stageScale);
  canvas.height = Math.round(stageHeight * stageScale);
}

/** How much a phone's own bars take and give back while you scroll. */
const PHONE_BARS = 140;

/** Follows the window when its size has changed, and keeps the place in the film. */
function fitWindow(): void {
  if (root.clientWidth === stageWidth && innerHeight === stageHeight && devicePixelRatio === stageScale) {
    return;
  }
  const wider = root.clientWidth !== stageWidth;
  sizeCanvas();
  if (wider || Math.abs(innerHeight - layoutHeight) > PHONE_BARS) {
    layoutHeight = innerHeight;
    layOut();
    const whole = Math.floor(place);
    scrollTo({ top: (tops[whole] ?? 0) + (place - whole) * (lengths[whole] ?? 0), behavior: "instant" });
  }
}

/** The place in the film for where the page is scrolled to. */
function scrolledTo(): number {
  const y = Math.max(scrollY, 0);
  const last = SCENES - 1;
  for (let scene = last; scene >= 0; scene--) {
    const top = tops[scene] ?? 0;
    // The end of the page is where the last section starts, give or take
    // what rounding leaves.
    if (y >= top - 1.5) {
      return scene === last ? last : scene + Math.min(Math.max(y - top, 0) / (lengths[scene] ?? 1), 0.9999);
    }
  }
  return 0;
}

function openScene(scene: number): void {
  const y = (tops[scene] ?? 0) + (OPENS[scene] ?? 0) * (lengths[scene] ?? 0);
  // The film itself is the smooth scrolling: the playhead runs after it.
  scrollTo({ top: y });
  wake();
}

/* ---------- The themes ---------- */

const themes = new Map(demoThemes().map((theme) => [theme.id, theme]));
const schedules = import.meta.glob<{ from: string; to: string }>("../../../themes/*/theme.json", {
  eager: true,
  import: "schedule",
});

/** Days from `from` to `to`, both written `MM-DD`, give or take a leap day. */
function days(from: string, to: string): number {
  const day = (text: string): number => {
    const [month = 1, date = 1] = text.split("-").map(Number);
    return Date.UTC(2027, month - 1, date) / 86_400_000;
  };
  return (day(to) - day(from) + 365) % 365;
}

/** The theme in season today. The shortest season wins, as in Islet. */
function themeToday(): ThemePayload | null {
  const today = monthDay(new Date());
  const [id] = [...themes.keys()]
    .flatMap((id): [string, number][] => {
      const when = schedules[`../../../themes/${id}/theme.json`];
      if (when === undefined) {
        return [];
      }
      const long = days(when.from, when.to);
      return days(when.from, today) <= long ? [[id, long]] : [];
    })
    .sort((a, b) => a[1] - b[1])[0] ?? [null];
  return id === null ? null : (themes.get(id) ?? null);
}

const inSeason = themeToday();

/** The opening is drawn in the colours of the season too. */
const OPENINGS: Record<string, { light: [string, string]; dark: [string, string] }> = {
  winter: { light: ["#d6e8f9", "#234a73"], dark: ["#16202e", "#d6e8f9"] },
  spring: { light: ["#ffe1e8", "#8c2c4c"], dark: ["#2b1c26", "#ffe1e8"] },
  autumn: { light: ["#fbe2bd", "#7d3a12"], dark: ["#2a1f18", "#fbe2bd"] },
  halloween: { light: ["#2a1738", "#ffd9a8"], dark: ["#2a1738", "#ffd9a8"] },
  none: { light: ["#ebe5fb", "#46378a"], dark: ["#201e2c", "#e6defa"] },
};

let look: Look;

function readLook(): void {
  const opening = OPENINGS[inSeason?.id ?? "none"] ?? OPENINGS.none;
  const [paper, ink] = dark.matches ? opening.dark : opening.light;
  const surface = getComputedStyle(root).getPropertyValue("--surface").trim();
  look = {
    dark: dark.matches,
    surface: /^#[0-9a-f]{6}$/i.test(surface) ? hex(surface) : ([251, 250, 254] as Rgb),
    opening: { paper: hex(paper), ink: hex(ink), land: isLand(inSeason?.id ?? null) ? (inSeason?.id as LandName) : "none" },
  };
}

/* ---------- The island ---------- */

let sound = 1;
let playing = true;
/** The scenes shown in open previews, and where to draw them. */
let previews: { scene: number; context: CanvasRenderingContext2D }[] = [];

const island = startIsland({
  scenes,
  onOpen: openScene,
  onQuit: () => setRunning(false),
  onPreview: (scene, frame) => {
    const small = document.createElement("canvas");
    small.width = Math.round(frame.clientWidth * devicePixelRatio);
    small.height = Math.round(frame.clientHeight * devicePixelRatio);
    frame.append(small);
    const drawn = small.getContext("2d", { alpha: false });
    if (drawn !== null) {
      previews.push({ scene, context: drawn });
      wake();
    }
  },
  onSound: (on) => {
    playing = on;
    wake();
  },
});
island.wear(inSeason);

/* ---------- Words ---------- */

/** Splits headings into words that can rise one after another. */
const rising = words.map((box) =>
  [...box.querySelectorAll<HTMLElement>("h1, h2")].flatMap((heading) => {
    const parts: HTMLElement[] = [];
    heading.setAttribute("aria-label", (heading.textContent ?? "").replace(/\s+/g, " ").trim());
    for (const node of [...heading.childNodes]) {
      if (!(node instanceof Text)) {
        continue;
      }
      const made = node.data
        .trim()
        .split(/\s+/)
        .filter((word) => word !== "")
        .flatMap((word) => {
          const frame = document.createElement("span");
          frame.className = "w";
          frame.setAttribute("aria-hidden", "true");
          const inner = document.createElement("i");
          inner.textContent = word;
          frame.append(inner);
          parts.push(inner);
          return [frame, " "];
        });
      node.replaceWith(...made);
    }
    const seasons = heading.querySelector<HTMLElement>(".seasons");
    if (seasons !== null) {
      seasons.setAttribute("aria-hidden", "true");
      heading.setAttribute("aria-label", "It dresses for winter, spring, autumn and Halloween");
    }
    return parts;
  }),
);
/** What comes in after the heading: links and small print. */
const extras = words.map((box) => [...box.children].filter((el): el is HTMLElement => el instanceof HTMLElement && !/^H\d$/.test(el.tagName)));
const names = [...document.querySelectorAll<HTMLElement>(".seasons > span")];
const seasonBox = document.querySelector<HTMLElement>(".seasons");

const soft = (t: number): number => 1 - (1 - t) ** 4;
const hard = (t: number): number => t ** 3;

function placeWords(at: number, still: boolean): void {
  words.forEach((box, scene) => {
    const { come, go } = still ? { come: 1, go: 0 } : wordsAt(scene, at);
    const here = still ? sceneAt(at) === scene : come > 0 && go < 1;
    box.classList.toggle("is-gone", !here);
    if (!here) {
      return;
    }
    const tone = inkAt(scene, at, look);
    box.style.setProperty("--pen", css(tone.ink));
    box.style.setProperty("--paper", css(tone.paper));
    const parts = rising[scene] ?? [];
    const count = Math.max(parts.length + (scene === 4 ? 1 : 0), 1);
    const shift = (i: number): number => {
      const later = (i / count) * 0.5;
      const up = soft(span(come, later, later + 0.5));
      const off = hard(span(go, later, later + 0.5));
      return (1 - up) * 112 - off * 112;
    };
    parts.forEach((part, i) => {
      part.style.transform = `translateY(${shift(i).toFixed(2)}%)`;
    });
    if (scene === 4 && seasonBox !== null) {
      const roll = seasonRoll(at);
      const off = shift(parts.length);
      // The box is as wide as the name in it, so the sentence stays centred.
      const from = names[Math.floor(roll)]?.offsetWidth ?? 0;
      const to = names[Math.ceil(roll)]?.offsetWidth ?? from;
      seasonBox.style.width = `${(from + (to - from) * (roll % 1)).toFixed(1)}px`;
      names.forEach((name, i) => {
        name.style.transform = `translateY(${((i - roll) * 115 + off).toFixed(2)}%)`;
      });
    }
    (extras[scene] ?? []).forEach((el, i) => {
      const t = scene === 0 ? 1 - hard(span(go, 0, 0.6)) : soft(span(come, 0.45 + i * 0.06, 0.95));
      // The last button is the film's until its label is in.
      el.style.opacity = t.toFixed(3);
      el.style.translate = el.id === "get" ? "" : `0 ${((1 - t) * (scene === 0 ? -18 : 18)).toFixed(1)}px`;
    });
  });
}

/* ---------- Frames ---------- */

const box = (el: Element | null): Box => {
  const r = el?.getBoundingClientRect();
  return r === undefined ? { x: stageWidth / 2, y: 32, w: 0, h: 0 } : { x: r.left, y: r.top, w: r.width, h: r.height };
};

function readMarks(): Marks {
  const cover = line.querySelector<HTMLElement>(".cover");
  const art = box(cover);
  // The art shrinks away in the line when it drops, so go by its middle.
  const size = cover?.offsetWidth || 20;
  return {
    line: box(line),
    cover: { x: art.x + art.w / 2 - size / 2, y: art.y + art.h / 2 - size / 2, w: size, h: size },
    button: box(get("#get")),
    icons: scenes.map(({ id }) => box(line.querySelector(`.app[data-app="${id}"] .app-art`))).filter(({ w }) => w > 0),
  };
}

const images = scenes.map(({ icon }) => {
  const image = new Image();
  image.src = icon;
  return image;
});
const clock = new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" }).format(new Date());

const INTRO_HOLD = 0.55;
const INTRO_LENGTH = 1.7;

let playhead = new Playhead(0);
/** What the film shows: the playhead, or a still without motion. */
let at = 0;
let introTime = 0;
let intro = 0;
let arrived = false;
let shownPaper = "";
let time = 0;
let beat = 0;
let last = 0;
let running = false;
/** Whether the page has had a size to be laid out in. */
let settled = false;
const pointer = { x: -9999, y: -9999, force: 0 };
let pointerUntil = 0;

/** Where a preview's loop runs, for each scene. */
const LOOPS = [[0, 0], [1.1, 0.5], [2.04, 0.6], [3.02, 0.66], [4.02, 0.84], [5.3, 0.68], [5.5, 0.49]] as const;

function drawPreviews(frame: Frame): void {
  previews = previews.filter(({ context }) => context.canvas.isConnected);
  for (const { scene, context: small } of previews) {
    const { width, height } = small.canvas;
    const scale = Math.max(width / stageWidth, height / innerHeight);
    small.setTransform(scale, 0, 0, scale, (width - stageWidth * scale) / 2, (height - innerHeight * scale) / 2);
    const [from, long] = LOOPS[scene] ?? LOOPS[0];
    const loop = Math.min(((time * (scene === 4 ? 0.11 : 0.24)) % 1) * 1.15, 1);
    // A far smaller picture needs a bolder line.
    const wide = stageWidth * 0.7;
    const line = { x: (stageWidth - wide) / 2, y: innerHeight * 0.4, w: wide, h: wide * 0.07 };
    drawFilm(small, stageWidth, innerHeight, {
      ...frame,
      at: scene === 0 ? 0 : from + long * loop,
      intro: scene === 0 ? Math.min(loop * 1.25, 0.9999) : 1,
      beat: time,
      sound: 1,
      pointer: { x: 0, y: 0, force: 0 },
      marks: scene === 0 ? { ...frame.marks, line, icons: [] } : frame.marks,
    });
  }
}

function render(now: number): void {
  if (!settled || innerHeight < 1 || root.clientWidth < 1) {
    running = false;
    return;
  }
  fitWindow();
  const step = Math.min((now - last) / 1000, 0.05);
  last = now;
  const still = reducedMotion();
  const target = scrolledTo();
  place = target;

  if (still) {
    // Without motion the film is a slide show: one good frame a scene.
    const scene = sceneAt(target);
    at = [0, 1.3, 2.25, 3.69, 4, 5.3, 6][scene] ?? 0;
    if (scene === 4) {
      // Four frames here, one a season.
      at = 4.06 + 0.22 * Math.min(Math.floor((target - 4) / 0.22), 3);
    }
    time = 1.2;
    beat = 1.2;
    intro = 1;
  } else {
    time += step;
    beat += step * sound;
    if (intro < 1) {
      // Whoever scrolls on does not wait for the opening.
      introTime += step * (target > 0.02 ? 4 : 1);
      intro = span(introTime, INTRO_HOLD, INTRO_HOLD + INTRO_LENGTH);
    } else {
      playhead.step(target, step);
    }
    at = playhead.at;
  }
  sound += ((playing ? 1 : 0) - sound) * (still ? 1 : 1 - Math.exp(-7 * step));
  if (sound < 0.005) {
    sound = 0;
  }
  const near = now < pointerUntil && !still ? 1 : 0;
  pointer.force += (near - pointer.force) * (1 - Math.exp(-8 * step));

  const marks = readMarks();
  const frame: Frame = { at, time, beat, sound, intro: Math.min(intro, 1), pointer, marks, look, images, clock };
  if (context !== null) {
    const scale = devicePixelRatio;
    context.setTransform(scale, 0, 0, scale, 0, 0);
    drawFilm(context, stageWidth, stageHeight, frame);
  }
  placeWords(at, still);
  openingWords(frame);

  // The island plays its part.
  // The line shows up over the bar just before the bar is gone, so nobody
  // sees one replace the other.
  if (intro > 0.88) {
    body.classList.remove("is-arriving");
  }
  if (intro >= 1 && !arrived) {
    arrived = true;
    island.arrived();
  }
  const paper = css(inkAt(Math.min(Math.floor(at), SCENES - 1), at, look).paper);
  if (paper !== shownPaper) {
    shownPaper = paper;
    root.style.setProperty("--paper", paper);
  }
  body.classList.toggle("is-out", at > 0.16 && at < 1.9 && !still);
  body.classList.toggle("is-away", !isRunning || oldTaskbar());
  body.classList.toggle("is-quit", !isRunning);
  const season = seasonOf(at);
  island.wear(season === null ? inSeason : (themes.get(SEASON_IDS[season] ?? "") ?? null));
  island.mirrorDial(dialAt(at));
  island.setFront(sceneAt(still ? target : playhead.rest));
  root.classList.toggle("is-music", at > 0.95 && at < 1.7);
  drawPreviews(frame);

  // There is always something in the back that moves.
  running = !document.hidden && !still;
  if (running) {
    requestAnimationFrame(render);
  }
}

/** The headline is behind the bar, and the bar uncovers it on its way up. */
function openingWords(frame: Frame): void {
  const opening = get("#opening");
  if (frame.intro >= 1) {
    opening.style.clipPath = "";
    return;
  }
  const edge = ribbonEdge(stageWidth, stageHeight, frame)
    .map(([x, y]) => `${x.toFixed(1)}px ${y.toFixed(1)}px`)
    .join(", ");
  opening.style.clipPath = `polygon(${edge}, ${stageWidth}px ${innerHeight}px, 0 ${innerHeight}px)`;
}

/** Draws frames for as long as anyone can see them. */
function wake(): void {
  if (!running) {
    running = true;
    last = performance.now();
    requestAnimationFrame(render);
  }
}

/* ---------- Quitting Islet, and starting it again ---------- */

let isRunning = true;

/** Whether the film shows the old taskbar, so the island is away. */
const oldTaskbar = (): boolean => at > 4.93 && at < 5.8;

function setRunning(on: boolean): void {
  isRunning = on;
  island.closeDropdown();
  bar.classList.toggle("on", !on);
  wake();
}

function buildBar(): void {
  const row = get(".bar-apps");
  const start = document.createElement("button");
  start.type = "button";
  start.className = "bar-start";
  start.textContent = "Start Islet";
  start.addEventListener("click", () => {
    setRunning(true);
    // In the scene with the old taskbar Islet comes back in the next one.
    if (oldTaskbar()) {
      openScene(SCENES - 1);
    }
  });
  row.append(start);
  scenes.forEach(({ name, icon }, i) => {
    const button = document.createElement("button");
    button.type = "button";
    button.setAttribute("aria-label", name);
    const img = document.createElement("img");
    img.src = icon;
    img.alt = "";
    button.append(img);
    button.addEventListener("click", () => openScene(i));
    row.append(button);
  });
  get(".bar time").textContent = clock;
}

/* ---------- Starting ---------- */

/**
 * Takes its place in the film once the page has a size. In a panel that is
 * still opening it has none, and without one every scene is in one spot.
 */
function settle(): void {
  if (settled || innerHeight < 1 || root.clientWidth < 1) {
    return;
  }
  settled = true;
  layoutHeight = innerHeight;
  layOut();
  sizeCanvas();
  place = scrolledTo();
  playhead = new Playhead(place);
  at = playhead.at;
  if (at > 0.02 || reducedMotion()) {
    intro = 1;
  }
  wake();
}

buildBar();
readLook();
settle();

addEventListener("scroll", () => wake(), { passive: true });
addEventListener("resize", () => {
  settle();
  wake();
});
addEventListener(
  "pointermove",
  (event) => {
    pointer.x = event.clientX;
    pointer.y = event.clientY;
    pointerUntil = performance.now() + 1200;
  },
  { passive: true },
);
// A click on the record stops it, and starts it again.
document.addEventListener("click", (event) => {
  const on = event.target instanceof Element && event.target.closest(".host, .drop, .bar, a, button, summary") === null;
  if (on && at > 0.95 && at < 1.7) {
    island.toggleMusic();
  }
  // The icons on the film's taskbar open their scenes too.
  const icon = on && oldTaskbar() ? iconAt(event.clientX, event.clientY, stageWidth, stageHeight, scenes.length) : null;
  if (icon !== null) {
    openScene(icon);
  }
});
document.addEventListener("visibilitychange", () => wake());
dark.addEventListener("change", () => {
  readLook();
  wake();
});
get("#ending details").addEventListener("toggle", () => wake());
wake();
