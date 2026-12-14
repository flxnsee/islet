/**
 * The landing page prototype. The island at the top is the real one: the
 * views in `ui/src`, wired up as in `main.ts`, with this page standing in
 * for Windows. The sections of the page are its apps, so switching,
 * closing, previews and search all do something here.
 */
import {
  type AppsCommand,
  IconCache,
  NO_APPS,
  type PinnedApp,
  type RunningApp,
  applyAppsPayload,
} from "../../../ui/src/apps";
import { AppsView } from "../../../ui/src/appsView";
import { type BatteryReading, alertDuration } from "../../../ui/src/battery";
import { BatteryView } from "../../../ui/src/batteryView";
import { ClockView } from "../../../ui/src/clock";
import { Dropdown } from "../../../ui/src/dropdown";
import { LauncherView } from "../../../ui/src/launcherView";
import { LEVEL_DURATION } from "../../../ui/src/level";
import { LevelView } from "../../../ui/src/levelView";
import type { MediaCommand } from "../../../ui/src/media";
import { animate, installEasings, kick, onMotionFrame, reducedMotion } from "../../../ui/src/motion";
import { updateNotches } from "../../../ui/src/notch";
import { NotificationsView } from "../../../ui/src/notificationsView";
import { NowPlayingView } from "../../../ui/src/nowPlaying";
import { ParticleView } from "../../../ui/src/particleView";
import { ParticleField, particleAlpha, particleX } from "../../../ui/src/particles";
import { PEEK_DURATION, peekFace } from "../../../ui/src/peek";
import { PopupSlot } from "../../../ui/src/popup";
import { NO_SENSORS, PRIVACY_ALERT_DURATION } from "../../../ui/src/privacy";
import { PrivacyView } from "../../../ui/src/privacyView";
import { QuickView } from "../../../ui/src/quickView";
import { StartMenu } from "../../../ui/src/startMenu";
import type { InputLanguage, SoundReading } from "../../../ui/src/status";
import { LANGUAGES } from "../../../ui/src/statusDemo";
import { StatusView } from "../../../ui/src/statusView";
import { systemCalls } from "../../../ui/src/system";
import { startSystemDemo } from "../../../ui/src/systemDemo";
import { type ThemePayload, ThemeView } from "../../../ui/src/theme";
import { demoThemes } from "../../../ui/src/themeDemo";
import {
  NO_TIMER,
  type PomodoroPhase,
  TIMER_ALERT_DURATION,
  type TimerAlert,
  type TimerCommand,
  type TimerView,
  applyTimerPayload,
} from "../../../ui/src/timer";
import { TimerActivityView, alertTint } from "../../../ui/src/timerView";
import { Tooltip } from "../../../ui/src/tooltip";
import { TrayView } from "../../../ui/src/trayView";

function get<T extends HTMLElement = HTMLElement>(selector: string): T {
  const el = document.querySelector<T>(selector);
  if (el === null) {
    throw new Error(`the page has no ${selector}`);
  }
  return el;
}

const body = document.body;
const line = get("#line");
const drop = get("#drop");
const bar = get("#bar");

/* ---------- The sections, as apps ---------- */

interface Section {
  id: string;
  name: string;
  el: HTMLElement;
  icon: string;
  /** Closed sections fold away, and their icon brings them back. */
  running: boolean;
  minimized: boolean;
}

/** A pastel tile with a glyph, as in the brand banner. */
function tile(fill: string, ink: string, glyph: string): string {
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32">` +
    `<rect width="32" height="32" rx="9" fill="${fill}"/>` +
    `<g fill="none" stroke="${ink}" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round">${glyph}</g></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

const section = (id: string, name: string, selector: string, icon: string): Section => ({
  id,
  name,
  el: get(selector),
  icon,
  running: true,
  minimized: false,
});

const sections: Section[] = [
  section("welcome", "Welcome", "#welcome", tile("#e6defa", "#5a4a9e", `<rect x="7" y="12.5" width="18" height="7" rx="3.5"/>`)),
  section("live", "Live activities", "#live", tile("#ffdcd2", "#a3503d", `<path d="M10 13v6M16 9v14M22 12v8"/>`)),
  section("apps", "Apps and search", "#apps-section", tile("#d3f1de", "#2c7550", `<rect x="9" y="9" width="14" height="14" rx="4"/>`)),
  section("seasons", "Seasons", "#seasons", tile("#fff0bf", "#85640c", `<circle cx="16" cy="16" r="4"/><path d="M16 7v1M16 24v1M7 16h1M24 16h1"/>`)),
  section("questions", "Going back", "#questions", tile("#d8e9f8", "#2f5f88", `<path d="M12 9l-4 4 4 4M8 13h10a5 5 0 0 1 0 10h-4"/>`)),
  section("download", "Download", "#download", tile("#fbd6de", "#a33a55", `<path d="M16 8v12M11 15.5l5 5 5-5M10 25h12"/>`)),
];

const byId = (id: string): Section | undefined => sections.find((s) => s.id === id);

/* ---------- The island ---------- */

installEasings();
const theme = new ThemeView();
const particles = new ParticleView(get<HTMLCanvasElement>("#particles"));
line.addEventListener("pointermove", () => particles.wake());

const dropdown = new Dropdown(drop, line, () => tooltip.refresh());
const tooltip = new Tooltip(line, get("#tip"), () => {});
const follow = (): void => updateNotches(line);
onMotionFrame(follow);
new ResizeObserver(follow).observe(line);

const calls = systemCalls();
const icons = new IconCache((id) => Promise.resolve(byId(id)?.icon ?? null));
const apps = new AppsView(get("#apps"), {
  onCommand: (command) => onAppsCommand(command),
  icons,
  dropdown,
  onPreviewsChange: () => {},
  loadRecent: () => Promise.resolve([]),
  onRecent: () => {},
});
const startMenu = new StartMenu(get("#start"), dropdown, calls);
const launcher = new LauncherView(get("#start"), {
  dropdown,
  icons,
  loadApps: () => Promise.resolve(sections.map(({ id, name }) => ({ id, name }))),
  onLaunch: (app) => onAppsCommand({ type: "launch", app }),
  onFocus: () => Promise.resolve(),
  onMenu: () => startMenu.open(),
});
const quick = new QuickView(get("#status"), dropdown, calls);
const notifications = new NotificationsView(calls, () => onlyInTheApp(), () => dropdown.close());
new ClockView(get("#clock"), {
  dropdown,
  onTimerCommand: (command) => timerCommand(command),
  notifications,
  onQuickSettings: (anchor) => quick.toggle(anchor),
  needsQuickSettings: () => !quick.reachable,
  onSettings: () => onlyInTheApp(),
  onQuit: () => setRunning(false),
  update: () => null,
  onUpdate: () => {},
});
const nowPlaying = new NowPlayingView(get("#media"), (command) => mediaCommand(command));
const timerView = new TimerActivityView(get("#timer"), (command) => timerCommand(command));
const privacy = new PrivacyView(get("#status"));
const statusView = new StatusView(get("#status"));
const battery = new BatteryView(get("#status"));
const tray = new TrayView(get("#tray"), get("#lang"), dropdown, calls);
const levels = new LevelView();
const popup = new PopupSlot(
  get("#popup"),
  () => {},
  () => particles.wake(),
);

const say = (title: string, text: string, tint = "sky", duration = PEEK_DURATION): void => {
  popup.show("peek", peekFace({ id: 0, appName: "Islet", title, text, image: null }), tint, duration);
};

/** For what would leave the island: there is no Windows behind this page. */
function onlyInTheApp(): void {
  dropdown.close();
  say("Not on this page", "that part needs the real Islet", "butter", 4000);
}

/* ---------- Sections open, close and scroll like windows ---------- */

let pins = sections.map((s) => s.id);
let front = "welcome";
let revision = 0;
let shown = NO_APPS;

function renderApps(): void {
  const running: RunningApp[] = sections
    .filter((s) => s.running)
    .map((s) => {
      const active = s.id === front && !s.minimized;
      const window = { id: sections.indexOf(s), title: s.name, minimized: s.minimized, active, attention: false };
      return { id: s.id, name: s.name, active, attention: false, windows: [window] };
    });
  const pinned: PinnedApp[] = pins.flatMap((id) => {
    const s = byId(id);
    return s === undefined ? [] : [{ id, name: s.name }];
  });
  revision += 1;
  shown = applyAppsPayload(shown, { revision, apps: running, pins: pinned, attention: null });
  apps.render(shown.apps, shown.pins);
  tooltip.refresh();
}

function tearStrip(): void {
  const stubs = sections.map((s) => s.el).filter((el) => el.classList.contains("stub") && !el.hidden);
  for (const s of sections) {
    s.el.classList.toggle("is-first", s.el === stubs[0]);
    s.el.classList.toggle("is-last", s.el === stubs.at(-1));
  }
}

function goTo(s: Section): void {
  const opening = s.el.hidden;
  s.running = true;
  s.minimized = false;
  s.el.hidden = false;
  tearStrip();
  if (opening) {
    animate(s.el, [{ opacity: 0, transform: "scale(0.97)" }, { opacity: 1, transform: "none" }]);
  }
  front = s.id;
  renderApps();
  s.el.scrollIntoView({ block: "start" });
}

function putAway(s: Section, running: boolean): void {
  s.running = running;
  s.minimized = running;
  s.el.hidden = true;
  tearStrip();
  findFront();
  renderApps();
}

function onAppsCommand(command: AppsCommand): void {
  if (command.type === "activate" || command.type === "minimize" || command.type === "close") {
    const s = sections[command.window];
    if (s === undefined) {
      return;
    }
    if (command.type === "activate") {
      goTo(s);
    } else {
      putAway(s, command.type === "minimize");
    }
    return;
  }
  const s = byId(command.app);
  if (s === undefined) {
    return;
  }
  switch (command.type) {
    case "click":
    case "launch":
      goTo(s);
      return;
    case "pin":
      pins.splice(command.index ?? pins.length, 0, s.id);
      break;
    case "unpin":
      pins = pins.filter((id) => id !== s.id);
      break;
    case "movePin":
      pins = pins.filter((id) => id !== s.id);
      pins.splice(command.index, 0, s.id);
      break;
  }
  renderApps();
}

/** The section in front is the one across the middle of the window. */
function findFront(): boolean {
  const middle = innerHeight * 0.45;
  const open = sections.filter((s) => !s.el.hidden);
  const at = open.filter((s) => s.el.getBoundingClientRect().top <= middle).at(-1) ?? open[0];
  const next = at?.id ?? "";
  if (next === front) {
    return false;
  }
  front = next;
  return true;
}

addEventListener(
  "scroll",
  () => {
    weather.wake();
    if (findFront()) {
      renderApps();
    }
  },
  { passive: true },
);

// Windows draws live pictures of windows into the previews. Here each
// preview gets a small copy of its section.
new MutationObserver(() => {
  for (const thumb of drop.querySelectorAll<HTMLElement>(".thumb[data-window]:not(:has(.mini))")) {
    const s = sections[Number(thumb.dataset.window)];
    if (s === undefined || s.el.hidden) {
      continue;
    }
    const copy = s.el.cloneNode(true) as HTMLElement;
    for (const el of [copy, ...copy.querySelectorAll("[id]")]) {
      el.removeAttribute("id");
    }
    const width = s.el.offsetWidth;
    const mini = document.createElement("main");
    mini.className = "mini";
    mini.inert = true;
    mini.setAttribute("aria-hidden", "true");
    mini.style.width = `${width}px`;
    mini.style.transform = `scale(${thumb.clientWidth / width})`;
    mini.append(copy);
    thumb.append(mini);
  }
}).observe(drop, { childList: true });

/* ---------- Music ---------- */

const SONGS = ["Snow on the Roof", "Paper Lanterns", "Slow Tide"].map((title) => ({
  title,
  artist: "The Small Hours",
}));
let song = 0;
let playing = true;

function showMedia(): void {
  const { title, artist } = SONGS[song] ?? { title: "", artist: "" };
  nowPlaying.render({
    session: {
      title,
      artist,
      album: "",
      status: playing ? "playing" : "paused",
      controls: { play: !playing, pause: playing, next: true, previous: true },
    },
    artwork: null,
    revision: 0,
    artworkRevision: 0,
  });
  theme.setActive("mediaPlaying", playing);
  tooltip.refresh();
}

function mediaCommand(command: MediaCommand): void {
  if (command === "next" || command === "previous") {
    song = (song + (command === "next" ? 1 : SONGS.length - 1)) % SONGS.length;
    playing = true;
  } else {
    playing = command === "togglePlayPause" ? !playing : command === "play";
  }
  showMedia();
}

/* ---------- Timers ---------- */

const MINUTE = 60_000;
const PHASES: Record<PomodoroPhase, number> = {
  focus: 25 * MINUTE,
  shortBreak: 5 * MINUTE,
  longBreak: 15 * MINUTE,
};
const ROUNDS = 4;

let timer: TimerView | null = null;
let timerSince = 0;
let timerStatus = NO_TIMER;
let timerEnd: ReturnType<typeof setTimeout> | undefined;

function phase(next: PomodoroPhase, round: number): TimerView {
  return { mode: "pomodoro", running: true, elapsedMs: 0, durationMs: PHASES[next], phase: next, round, rounds: ROUNDS };
}

function nextPhase({ phase: now, round }: TimerView): TimerView {
  const at = round ?? 1;
  if (now === "focus") {
    return phase(at >= ROUNDS ? "longBreak" : "shortBreak", at);
  }
  return phase("focus", now === "shortBreak" ? at + 1 : 1);
}

function showTimer(alert: TimerAlert | null = null): void {
  clearTimeout(timerEnd);
  timerSince = performance.now();
  timerStatus = applyTimerPayload(timerStatus, { revision: timerStatus.revision + 1, timer, alert }, timerSince);
  timerView.setStatus(timerStatus);
  theme.setActive("timerRunning", timer?.running === true);
  tooltip.refresh();
  if (alert !== null) {
    popup.show("timer", timerView.alertContent(alert, timer), alertTint(alert), TIMER_ALERT_DURATION);
  }
  if (timer?.running && timer.durationMs !== null) {
    timerEnd = setTimeout(() => {
      timer = timer?.mode === "pomodoro" ? nextPhase(timer) : null;
      showTimer(timer?.phase ?? "finished");
    }, timer.durationMs - timer.elapsedMs);
  }
}

function timerCommand(command: TimerCommand): void {
  const fresh = { elapsedMs: 0, running: true, phase: null, round: null, rounds: null };
  switch (command.type) {
    case "startCountdown":
      timer = { ...fresh, mode: "countdown", durationMs: command.seconds * 1000 };
      break;
    case "startStopwatch":
      timer = { ...fresh, mode: "stopwatch", durationMs: null };
      break;
    case "startPomodoro":
      timer = phase("focus", 1);
      break;
    case "skip":
      timer = timer?.mode === "pomodoro" ? nextPhase(timer) : timer;
      break;
    case "cancel":
      timer = null;
      break;
    default:
      if (timer !== null) {
        const counted = timer.running ? performance.now() - timerSince : 0;
        const running = command.type === "togglePause" ? !timer.running : command.type === "resume";
        timer = { ...timer, elapsedMs: timer.elapsedMs + counted, running };
      }
  }
  showTimer();
}

/* ---------- Battery, sound and calls ---------- */

let sound: SoundReading = { percent: 40, muted: false };
let language: InputLanguage | null = LANGUAGES[0] ?? null;
let statusRevision = 0;

function showStatus(): void {
  statusRevision += 1;
  const status = {
    revision: statusRevision,
    network: { connection: "wifi" as const, internet: true, bars: 5, name: "Lighthouse" },
    sound,
    language,
  };
  statusView.set(status);
  quick.setStatus(status);
  tray.setLanguage(language);
  tooltip.refresh();
}

let power: BatteryReading = { percent: 64, pluggedIn: false, charging: false };

function plug(): void {
  const pluggedIn = !power.pluggedIn;
  power = { ...power, pluggedIn, charging: pluggedIn };
  showBattery();
  const alert = pluggedIn ? "pluggedIn" : "unplugged";
  battery.setAlert(alert);
  popup.show("battery", battery.element, battery.tint, alertDuration(alert));
}

function showBattery(): void {
  battery.setReading(power);
  quick.setBattery(power);
  theme.setActive("charging", power.charging);
}

function louder(): void {
  sound = { percent: sound.percent >= 100 ? 10 : Math.min(sound.percent + 10, 100), muted: false };
  showStatus();
  const level = { kind: "volume" as const, ...sound };
  quick.setLevel(level);
  levels.render(level);
  popup.show("level", levels.element, levels.tint, LEVEL_DURATION);
}

let onCall = false;

function call(): void {
  onCall = !onCall;
  const using = onCall ? { camera: [], microphone: ["Discord"] } : NO_SENSORS;
  privacy.setApps(using);
  if (onCall) {
    privacy.setStarted(using);
    popup.show("privacy", privacy.element, privacy.tint, PRIVACY_ALERT_DURATION);
  } else if (popup.kind === "privacy") {
    popup.dismiss();
  }
}

startSystemDemo(
  calls,
  {
    setSound: (change) => {
      sound = { ...sound, ...change };
      showStatus();
    },
    setLanguage: (code) => {
      language = LANGUAGES.find((entry) => entry?.code === code) ?? null;
      showStatus();
    },
    onLevel: () => {},
  },
  (list) => tray.setIcons(list),
);
for (const name of ["trayClick", "openTool", "power", "openNotification"] as const) {
  calls[name] = () => {
    onlyInTheApp();
    return Promise.resolve();
  };
}

/* ---------- Buttons in the page ---------- */

const MESSAGES = [
  ["Olena", "Are we still on for tomorrow at seven?"],
  ["Marko", "The photos from Sunday are up"],
  ["Calendar", "Dentist in an hour"],
] as const;
let message = 0;

const ACTIONS: Record<string, (button: HTMLElement) => void> = {
  charge: (button) => {
    plug();
    button.textContent = power.pluggedIn ? "Unplug the charger" : "Plug in the charger";
  },
  volume: louder,
  message: () => {
    const [title, text] = MESSAGES[message++ % MESSAGES.length] ?? MESSAGES[0];
    say(title, text);
  },
  focus: () => timerCommand({ type: "startPomodoro" }),
  skip: () => mediaCommand("next"),
  call: (button) => {
    call();
    button.textContent = onCall ? "Leave the call" : "Join a call";
  },
  search: () => launcher.toggle(),
  quick: () => quick.toggle(quick.reachable ? get("#status") : get("#clock")),
};

document.addEventListener("click", (event) => {
  const button = event.target instanceof Element ? event.target.closest<HTMLElement>("[data-do]") : null;
  const action = ACTIONS[button?.dataset.do ?? ""];
  if (button !== null && action !== undefined) {
    // They all happen on the island, so it has to be there.
    setRunning(true);
    action(button);
  }
});

/* ---------- The year ---------- */

const LOOKS: Record<string, { tint: string; light: string }> = {
  winter: { tint: "sky", light: "#bcd7f2" },
  spring: { tint: "mint", light: "#bfe6c9" },
  autumn: { tint: "apricot", light: "#f3c78f" },
  halloween: { tint: "plum", light: "#8a5aa8" },
};
const OWN = { tint: "lilac", light: "#ddd3f6" };

interface Season {
  theme: ThemePayload;
  /** Days of the year; a season can run across the new year. */
  from: number;
  to: number;
}

const YEAR = 2027; // Any year without a leap day.
const dayOf = (monthDay: string): number => {
  const [month = 1, day = 1] = monthDay.split("-").map(Number);
  return Math.round((Date.UTC(YEAR, month - 1, day) - Date.UTC(YEAR, 0, 0)) / 86_400_000);
};

const schedules = import.meta.glob<{ from: string; to: string }>("../../../themes/*/theme.json", {
  eager: true,
  import: "schedule",
});
const seasons: Season[] = demoThemes().flatMap((look) => {
  const schedule = schedules[`../../../themes/${look.id}/theme.json`];
  return schedule === undefined
    ? []
    : [{ theme: look, from: dayOf(schedule.from), to: dayOf(schedule.to) }];
});
const length = ({ from, to }: Season): number => (to - from + 365) % 365;

/** The season `day` is in. The shortest wins, so Halloween interrupts autumn. */
function seasonOn(day: number): Season | undefined {
  return seasons
    .filter(({ from, to }) => (from <= to ? day >= from && day <= to : day >= from || day <= to))
    .sort((a, b) => length(a) - length(b))[0];
}

const slider = get<HTMLInputElement>("#day");
const dayDate = get("#day-date");
const dayTheme = get("#day-theme");
const looks = get(".looks");
const monthDay = new Intl.DateTimeFormat("en", { day: "numeric", month: "long", timeZone: "UTC" });
const dateOn = (day: number): string => monthDay.format(new Date(Date.UTC(YEAR, 0, day)));

const now = new Date();
const today = dayOf(`${now.getMonth() + 1}-${Math.min(now.getDate(), now.getMonth() === 1 ? 28 : 31)}`);

function setDay(day: number): void {
  slider.value = String(day);
  const look = seasonOn(day)?.theme ?? null;
  const name = look?.name ?? "Islet’s own look";
  dayDate.textContent = dateOn(day);
  dayTheme.textContent = day === today ? `${name}, today` : name;
  slider.setAttribute("aria-valuetext", `${dateOn(day)}, ${name}`);
  if ((look?.id ?? null) !== (theme.current?.id ?? null)) {
    theme.apply(look);
    particles.set(look?.particles ?? null);
    weather.set(look);
  }
  for (const button of looks.querySelectorAll<HTMLElement>("button")) {
    button.setAttribute("aria-pressed", String(button.dataset.look === (look?.id ?? "")));
  }
}

function buildYear(): void {
  // One hard-edged stripe per run of days with the same look.
  const stops: string[] = [];
  const at = (day: number): string => `calc(13px + (100% - 26px) * ${((day - 1) / 364).toFixed(4)})`;
  let start = 1;
  for (let day = 2; day <= 366; day++) {
    const id = seasonOn(start)?.theme.id;
    if (day === 366 || seasonOn(day)?.theme.id !== id) {
      const colour = (id === undefined ? OWN : LOOKS[id])?.light ?? OWN.light;
      stops.push(`${colour} ${start === 1 ? "0" : at(start)} ${day === 366 ? "100%" : at(day)}`);
      start = day;
    }
  }
  slider.style.setProperty("--seasons", `linear-gradient(to right, ${stops.join(", ")})`);

  const months = get(".months");
  for (let month = 0; month < 12; month++) {
    const label = document.createElement("span");
    label.textContent = new Intl.DateTimeFormat("en", { month: "short", timeZone: "UTC" }).format(
      Date.UTC(YEAR, month, 1),
    );
    label.style.left = `${((dayOf(`${month + 1}-1`) - 1) / 364) * 100}%`;
    months.append(label);
  }

  const add = (id: string, name: string, day: number): void => {
    const button = document.createElement("button");
    button.type = "button";
    button.dataset.look = id;
    button.dataset.tint = (LOOKS[id] ?? OWN).tint;
    button.textContent = name;
    button.addEventListener("click", () => setDay(day));
    looks.append(button);
  };
  for (const id of ["winter", "spring", "autumn", "halloween"]) {
    const season = seasons.find((s) => s.theme.id === id);
    if (season !== undefined) {
      add(id, season.theme.name, id === "halloween" ? season.to : ((season.from + 13) % 365) + 1);
    }
  }
  add("", "Islet’s own look", dayOf("07-15"));
  slider.addEventListener("input", () => setDay(Number(slider.value)));
}

/* ---------- Weather: the theme's particles over the whole desktop ---------- */

/** How long after the last thing the visitor did the weather keeps going. */
const WEATHER_CALM = 9_000;

const weather = (() => {
  const canvas = get<HTMLCanvasElement>("#weather");
  const context = canvas.getContext("2d");
  const dark = matchMedia("(prefers-color-scheme: dark)");
  let field: ParticleField | null = null;
  let kind = "snow";
  let awakeUntil = 0;
  let last = 0;
  let running = false;

  const size = (): void => {
    const scale = devicePixelRatio;
    canvas.width = Math.round(innerWidth * scale);
    canvas.height = Math.round(innerHeight * scale);
    // Drawn twice as large as in the line.
    field?.setSize(innerWidth / 2, innerHeight / 2);
  };

  const draw = (): void => {
    if (context === null || field === null) {
      return;
    }
    const scale = devicePixelRatio * 2;
    context.setTransform(scale, 0, 0, scale, 0, 0);
    context.clearRect(0, 0, innerWidth, innerHeight);
    // On the pale wallpaper snow is white; in the line it has to be blue.
    const tones = kind === "snow" ? ["#ffffff"] : dark.matches ? field.style.dark : field.style.light;
    for (const particle of field.particles) {
      context.globalAlpha = particleAlpha(particle, innerHeight / 2);
      context.fillStyle = tones[particle.tone % tones.length] ?? "#fff";
      context.save();
      context.translate(particleX(particle), particle.y);
      context.rotate(particle.angle);
      context.beginPath();
      const flat = kind === "petals" || kind === "leaves";
      context.ellipse(0, 0, particle.size, particle.size * (flat ? 0.5 : 1), 0, 0, Math.PI * 2);
      context.fill();
      context.restore();
    }
  };

  const frame = (time: number): void => {
    const seconds = (time - last) / 1000;
    last = time;
    const awake = time < awakeUntil;
    canvas.classList.toggle("on", awake);
    field?.step(seconds, true);
    draw();
    // After it has faded out, nothing runs until the visitor is back.
    running = field !== null && !document.hidden && time < awakeUntil + 1300;
    if (running) {
      requestAnimationFrame(frame);
    }
  };

  const wake = (): void => {
    if (field === null || reducedMotion()) {
      return;
    }
    awakeUntil = performance.now() + WEATHER_CALM;
    if (!running) {
      running = true;
      last = performance.now();
      requestAnimationFrame(frame);
    }
  };

  addEventListener("resize", size);
  addEventListener("pointermove", wake, { passive: true });
  size();

  return {
    wake,
    set(look: ThemePayload | null): void {
      field = look?.particles ? new ParticleField(look.particles) : null;
      kind = look?.particles?.type ?? "snow";
      context?.reset();
      size();
      // It has been snowing for a while when the page opens.
      for (let i = 0; i < 1600; i++) {
        field?.step(0.05, true);
      }
      wake();
    },
  };
})();

/* ---------- Islet and the old taskbar take turns ---------- */

let isRunning = false;

function setRunning(on: boolean): void {
  if (on === isRunning) {
    return;
  }
  isRunning = on;
  dropdown.close();
  body.classList.toggle("is-off", !on);
  bar.classList.toggle("on", !on);
  bar.classList.add("can-start");
  const button = get("#power");
  button.setAttribute("aria-checked", String(on));
  get("#power span").textContent = on ? "Islet is running" : "Islet is off";
  if (on) {
    animate(
      line,
      [
        { opacity: 0, transform: "translateY(-12px) scale(0.9)", filter: "blur(6px)" },
        { opacity: 1, transform: "none", filter: "blur(0)" },
      ],
      { delay: 60, fill: "backwards" },
    );
    kick(1400);
  }
}

function buildBar(): void {
  const row = get(".bar-apps");
  const start = document.createElement("button");
  start.type = "button";
  start.className = "bar-start";
  start.textContent = "Start Islet";
  start.addEventListener("click", () => setRunning(true));
  row.append(start);
  for (const s of sections) {
    const button = document.createElement("button");
    button.type = "button";
    button.setAttribute("aria-label", s.name);
    const img = document.createElement("img");
    img.src = s.icon;
    img.alt = "";
    button.append(img);
    button.addEventListener("click", () => goTo(s));
    row.append(button);
  }
  get(".bar time").textContent = new Intl.DateTimeFormat(undefined, {
    hour: "numeric",
    minute: "2-digit",
  }).format(now);

  // While Islet runs, the taskbar is only hidden: the bottom edge has it.
  let leaving: ReturnType<typeof setTimeout> | undefined;
  document.documentElement.addEventListener("pointerleave", () => {
    leaving = setTimeout(() => bar.classList.toggle("on", !isRunning), 900);
  });
  document.addEventListener("pointermove", (event) => {
    clearTimeout(leaving);
    if (!isRunning || event.pointerType === "touch") {
      return;
    }
    if (event.clientY >= innerHeight - 3) {
      bar.classList.add("on");
    } else if (event.clientY < innerHeight - 60) {
      bar.classList.remove("on");
    }
  });
}

/* ---------- Arriving ---------- */

buildYear();
buildBar();
tearStrip();
setDay(today);
showBattery();
showStatus();
get("#power").addEventListener("click", () => setRunning(!isRunning));

const takeOver = (): void => {
  setRunning(true);
  findFront();
  renderApps();
  showMedia();
};
if (reducedMotion()) {
  takeOver();
} else {
  // The taskbar everyone knows is there first. Then it leaves.
  bar.classList.add("on");
  setTimeout(takeOver, 1100);
  setTimeout(() => {
    if (isRunning && popup.kind === null) {
      say("Hello", innerWidth > 620 ? "click anything up here" : "tap away");
    }
  }, 3200);
}
