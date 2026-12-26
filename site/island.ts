/**
 * The island on the landing page: the real one, its views from `ui/src`
 * wired up as in `main.ts`, with this page standing in for Windows. The
 * scenes of the page are its apps, so switching, previews and search work.
 */
import {
  type AppsCommand,
  IconCache,
  NO_APPS,
  type PinnedApp,
  type RunningApp,
  applyAppsPayload,
} from "../ui/src/apps";
import { AppsView } from "../ui/src/appsView";
import { BatteryView } from "../ui/src/batteryView";
import { ClockView } from "../ui/src/clock";
import { Dropdown } from "../ui/src/dropdown";
import { loadLauncherMemory, rememberInLauncher } from "../ui/src/launcher";
import { LauncherView } from "../ui/src/launcherView";
import type { MediaCommand } from "../ui/src/media";
import { installEasings, kick, onMotionFrame } from "../ui/src/motion";
import { updateNotches } from "../ui/src/notch";
import { NotificationsView } from "../ui/src/notificationsView";
import { NowPlayingView } from "../ui/src/nowPlaying";
import { ParticleView } from "../ui/src/particleView";
import { PEEK_DURATION, peekFace } from "../ui/src/peek";
import { PopupSlot } from "../ui/src/popup";
import { QuickView } from "../ui/src/quickView";
import { StartMenu } from "../ui/src/startMenu";
import type { InputLanguage, SoundReading } from "../ui/src/status";
import { LANGUAGES } from "../ui/src/statusDemo";
import { StatusView } from "../ui/src/statusView";
import { systemCalls } from "../ui/src/system";
import { startSystemDemo } from "../ui/src/systemDemo";
import { type ThemePayload, ThemeView } from "../ui/src/theme";
import {
  NO_TIMER,
  type PomodoroPhase,
  TIMER_ALERT_DURATION,
  type TimerAlert,
  type TimerCommand,
  type TimerView,
  applyTimerPayload,
} from "../ui/src/timer";
import { TimerActivityView, alertTint } from "../ui/src/timerView";
import { Tooltip } from "../ui/src/tooltip";
import { TrayView } from "../ui/src/trayView";


export function get<T extends HTMLElement = HTMLElement>(selector: string): T {
  const el = document.querySelector<T>(selector);
  if (el === null) {
    throw new Error(`the page has no ${selector}`);
  }
  return el;
}

/** A scene of the page, as an app. */
export interface Scene {
  id: string;
  name: string;
  icon: string;
}

export interface IslandOptions {
  scenes: readonly Scene[];
  onOpen: (scene: number) => void;
  onQuit: () => void;
  /** Shows the scene's live picture in `frame` while a preview is open. */
  onPreview: (scene: number, frame: HTMLElement) => void;
  onSound: (playing: boolean) => void;
}

export interface Island {
  /** Marks the scene on the page as the app in front. */
  setFront: (scene: number) => void;
  wear: (theme: ThemePayload | null) => void;
  toggleMusic: () => void;
  /** Shows the dial's time in the line too, or takes it away. */
  mirrorDial: (left: number | null) => void;
  closeDropdown: () => void;
  /** The line arrived. */
  arrived: () => void;
}

export function startIsland(options: IslandOptions): Island {
  installEasings();
  const theme = new ThemeView();
  const particles = new ParticleView(get<HTMLCanvasElement>("#particles"));

  const line = get("#line");
  const drop = get("#drop");
  const sceneOf = (id: string): Scene | undefined => options.scenes.find((scene) => scene.id === id);

  const dropdown = new Dropdown(drop, line, () => tooltip.refresh());
  const tooltip = new Tooltip(line, get("#tip"), () => {});
  const follow = (): void => updateNotches(line);
  line.addEventListener("pointermove", () => particles.wake());
  onMotionFrame(follow);
  new ResizeObserver(follow).observe(line);

  const calls = systemCalls();
  const icons = new IconCache((id) => Promise.resolve(sceneOf(id)?.icon ?? null));
  const apps = new AppsView(get("#apps"), {
    onCommand: (command) => onAppsCommand(command),
    icons,
    dropdown,
    onPreviewsChange: () => {},
    loadRecent: () => Promise.resolve([]),
    onRecent: () => {},
    onEnd: () => {},
  });
  const startMenu = new StartMenu(get("#start"), dropdown, calls);
  new LauncherView(get("#start"), {
    dropdown,
    icons,
    loadApps: () => Promise.resolve(options.scenes.map(({ id, name }) => ({ id, name }))),
    loadMemory: loadLauncherMemory,
    remember: rememberInLauncher,
    onLaunch: async (app) => { onAppsCommand({ type: "launch", app }); },
    onFocus: () => Promise.resolve(),
    onMenu: () => startMenu.open(),
  });
  const quick = new QuickView(get("#status"), dropdown, calls);
  new NotificationsView(get("#bell"), dropdown, calls, () => onlyInTheApp());
  new ClockView(get("#clock"), {
    dropdown,
    onTimerCommand: (command) => timerCommand(command),
    onQuickSettings: (anchor) => quick.toggle(anchor),
    needsQuickSettings: () => !quick.reachable,
    onSettings: () => onlyInTheApp(),
    onQuit: options.onQuit,
    update: () => null,
    onUpdate: () => {},
  });
  const nowPlaying = new NowPlayingView(get("#media"), (command) => mediaCommand(command));
  const timerView = new TimerActivityView(get("#timer"), (command) => timerCommand(command));
  const statusView = new StatusView(get("#status"));
  const battery = new BatteryView(get("#status"));
  const tray = new TrayView(get("#tray"), get("#lang"), dropdown, calls);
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

  /* ---------- Scenes as running apps ---------- */

  const closed = new Set<string>();
  let pins = options.scenes.map(({ id }) => id);
  let front = 0;
  let shown = NO_APPS;

  function renderApps(): void {
    const running: RunningApp[] = options.scenes.flatMap(({ id, name }, i) => {
      if (closed.has(id)) {
        return [];
      }
      const active = i === front;
      const window = { id: i, title: name, minimized: false, active, attention: false };
      return [{ id, name, active, attention: false, windows: [window], canEnd: false, alsoEnds: [] }];
    });
    const pinned: PinnedApp[] = pins.flatMap((id) => {
      const scene = sceneOf(id);
      return scene === undefined ? [] : [{ id, name: scene.name }];
    });
    shown = applyAppsPayload(shown, { revision: shown.revision + 1, apps: running, pins: pinned, attention: null });
    apps.render(shown.apps, shown.pins);
    tooltip.refresh();
  }

  function open(scene: number): void {
    const id = options.scenes[scene]?.id;
    if (id !== undefined) {
      closed.delete(id);
      renderApps();
      options.onOpen(scene);
    }
  }

  function onAppsCommand(command: AppsCommand): void {
    switch (command.type) {
      case "activate":
        open(command.window);
        return;
      case "minimize":
        return;
      case "close":
        closed.add(options.scenes[command.window]?.id ?? "");
        break;
      case "click":
      case "launch":
        open(options.scenes.findIndex(({ id }) => id === command.app));
        return;
      case "pin":
        pins.splice(command.index ?? pins.length, 0, command.app);
        break;
      case "unpin":
        pins = pins.filter((id) => id !== command.app);
        break;
      case "movePin":
        pins = pins.filter((id) => id !== command.app);
        pins.splice(command.index, 0, command.app);
        break;
    }
    renderApps();
  }

  // Windows draws live pictures of windows into the previews. Here the page
  // draws the scene.
  new MutationObserver(() => {
    for (const frame of drop.querySelectorAll<HTMLElement>(".thumb[data-window]:not(:has(canvas))")) {
      options.onPreview(Number(frame.dataset.window), frame);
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
        controls: { play: !playing, pause: playing, next: true, previous: true, seek: false },
        timeline: null,
      },
      artwork: null,
      revision: 0,
      artworkRevision: 0,
    });
    theme.setActive("mediaPlaying", playing);
    options.onSound(playing);
    tooltip.refresh();
  }

  function mediaCommand(command: MediaCommand): void {
    if (typeof command === "object") {
      return;
    }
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
  /** Whether the timer in the line is the dial of the film, not the visitor's. */
  let mirrored = false;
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
    mirrored = false;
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

  /** The minutes the dial counts down. */
  const DIAL = 25 * MINUTE;
  let lastSecond = -1;

  function mirrorDial(left: number | null): void {
    if (left === null) {
      if (mirrored) {
        mirrored = false;
        timer = null;
        showTimer();
      }
      return;
    }
    const second = Math.ceil(left / 1000);
    if ((timer !== null && !mirrored) || (mirrored && second === lastSecond)) {
      return;
    }
    mirrored = true;
    lastSecond = second;
    timer = { mode: "countdown", running: false, elapsedMs: DIAL - left, durationMs: DIAL, phase: null, round: null, rounds: null };
    showTimer();
  }

  /* ---------- Sound, language and panels ---------- */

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

  const charge = { percent: 64, pluggedIn: false, charging: false };
  battery.setReading(charge);
  quick.setBattery(charge);
  showStatus();
  renderApps();

  return {
    setFront: (scene) => {
      if (scene !== front) {
        front = scene;
        renderApps();
      }
    },
    wear: (look) => {
      if ((look?.id ?? null) !== (theme.current?.id ?? null)) {
        theme.apply(look);
        particles.set(look?.particles ?? null);
      }
    },
    toggleMusic: () => mediaCommand("togglePlayPause"),
    mirrorDial,
    closeDropdown: () => dropdown.close(),
    arrived: () => {
      showMedia();
      kick(1400);
      setTimeout(() => {
        if (popup.kind === null) {
          say("Hello", innerWidth > 620 ? "scroll, or click anything up here" : "scroll down", "sky", 3500);
        }
      }, 1500);
    },
  };
}
