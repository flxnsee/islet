import {
  APPS_ALERT_DURATION,
  type AppsCommand,
  type AppsPayload,
  IconCache,
  NO_APPS,
  applyAppsPayload,
  endApp,
  loadAppIcon,
  sendAppsCommand,
  watchApps,
} from "./apps";
import { watchAccent } from "./accent";
import { installAppScroll } from "./appScroll";
import { AppsView } from "./appsView";
import {
  type BatteryAlert,
  type BatteryStatus,
  alertDuration,
  watchBattery,
} from "./battery";
import { BatteryView } from "./batteryView";
import { ClockView } from "./clock";
import { Dropdown } from "./dropdown";
import { type HitShape, atBottom, edgeShape, layoutRect, SIZE_ZOOM, trackHitArea, withMargin } from "./hitArea";
import { quitIsland } from "./island";
import {
  type InstalledApp,
  loadInstalledApps,
  loadLauncherMemory,
  launchFromLauncher,
  rememberInLauncher,
  setLauncherFocus,
} from "./launcher";
import { LAUNCHER, LauncherView } from "./launcherView";
import { LEVEL_DURATION, type Level, watchLevels } from "./level";
import { LevelView } from "./levelView";
import {
  type LyricsPayload,
  NO_LYRICS,
  applyLyricsPayload,
  syncedLines,
  watchLyrics,
} from "./lyrics";
import { LYRICS_PANEL, LyricsPanel, type LyricsPanelState } from "./lyricsPanel";
import { LyricsView } from "./lyricsView";
import { LookView, ROUNDNESS } from "./look";
import {
  type MediaCommand,
  type MediaSession,
  type NowPlaying,
  sendMediaCommand,
  watchMedia,
} from "./media";
import { MediaPanel } from "./mediaPanel";
import { animate, installEasings, kick, onMotionFrame } from "./motion";
import { updateNotches } from "./notch";
import { NotificationsView } from "./notificationsView";
import { NowPlayingView } from "./nowPlaying";
import { ParticleView } from "./particleView";
import { PEEK_DURATION, peekFace, watchPeeks } from "./peek";
import { PopupSlot } from "./popup";
import { trackPreviews } from "./previews";
import {
  NO_SENSORS,
  PRIVACY_ALERT_DURATION,
  type PrivacyStatus,
  type SensorApps,
  watchPrivacy,
} from "./privacy";
import { PrivacyView } from "./privacyView";
import { QuickView } from "./quickView";
import { Rest } from "./rest";
import {
  DEFAULT_SETTINGS,
  STAY_FACTOR,
  type Settings,
  type ShowItem,
  openSettings,
  watchSettings,
} from "./settings";
import {
  NO_SHORTCUT,
  applyShortcutPayload,
  watchShortcut,
  watchShortcutPress,
} from "./shortcut";
import { StartMenu } from "./startMenu";
import { type StatusPayload, watchStatus } from "./status";
import { StatusView } from "./statusView";
import { logFailure, systemCalls, watchTray } from "./system";
import { type ThemePayload, ThemeView, loadTheme, watchDay } from "./theme";
import {
  NO_TIMER,
  TIMER_ALERT_DURATION,
  type TimerCommand,
  type TimerPayload,
  applyTimerPayload,
  sendTimerCommand,
  watchTimer,
} from "./timer";
import { TimerActivityView, alertTint } from "./timerView";
import { Tooltip } from "./tooltip";
import { TrayView } from "./trayView";
import { Tuck, coveredHitHeight, watchCover } from "./tuck";
import {
  NO_UPDATE,
  UPDATE_NOTICE_DURATION,
  UpdateNotices,
  type UpdatePayload,
  applyUpdatePayload,
  islandButton,
  runUpdate,
  updateFace,
  watchUpdate,
} from "./update";
import { WHATS_NEW_DURATION, loadWhatsNew, openReleaseNotes, whatsNewFace } from "./whatsNew";

/** Room for the line's shadow in the click-through region. */
const LINE_MARGIN = { x: 4, top: 3, bottom: 6 };

/** Room for a dropdown's shadow. */
const DROP_MARGIN = { x: 6, top: 3, bottom: 10 };

/** The radii in style.css, before the settings make them less round. */
const LINE_RADIUS = 22;
const POPUP_RADIUS = 16;
const DROP_RADIUS = 16;
const TIP_RADIUS = 8;

const byId = (id: string): HTMLElement | null => document.getElementById(id);

const line = byId("line");
const host = line?.parentElement ?? null;
const row = byId("apps");
const drop = byId("drop");
const tip = byId("tip");
const clockButton = byId("clock");
const bellButton = byId("bell");
const trayButton = byId("tray");
const langButton = byId("lang");
const statusButton = byId("status");
const startButton = byId("start");
const mediaSlot = byId("media");
const timerSlot = byId("timer");
const popupSlot = byId("popup");
const particleCanvas = byId("particles");
const lyricPill = byId("lyric");

if (
  line &&
  host &&
  row &&
  drop &&
  tip &&
  clockButton &&
  bellButton &&
  trayButton &&
  langButton &&
  statusButton &&
  startButton &&
  mediaSlot &&
  timerSlot &&
  popupSlot
) {
  installEasings();
  const theme = new ThemeView();
  const look = new LookView();
  const particles =
    particleCanvas instanceof HTMLCanvasElement ? new ParticleView(particleCanvas) : null;
  let settings = DEFAULT_SETTINGS;
  const showParticles = (): void => {
    particles?.set(settings.look.particles ? (theme.current?.particles ?? null) : null);
  };
  const wear = (chosen: ThemePayload | null): void => {
    theme.apply(chosen);
    look.refresh();
    showParticles();
  };
  // Wake particles on movement so a resting pointer lets the line go idle.
  line.addEventListener("pointermove", () => particles?.wake());

  let onAppsCommand: (command: AppsCommand) => void = sendAppsCommand;
  let onEndApp: (app: string) => Promise<void> = endApp;
  let onMediaCommand: (command: MediaCommand) => void = sendMediaCommand;
  let onTimerCommand: (command: TimerCommand) => void = sendTimerCommand;
  let loadIcon: (app: string) => Promise<string | null> = loadAppIcon;
  let loadInstalled: () => Promise<InstalledApp[]> = loadInstalledApps;
  const calls = systemCalls();

  // Only what is drawn catches the mouse: the line and the lyrics beside
  // it, an open dropdown and the tooltip, each with room for its shadow.
  // The window draws nothing else, so whatever is left out is not seen.
  const rounded = (radius: number): number => radius * ROUNDNESS[settings.look.corners];
  const lineShape = (el: HTMLElement): HitShape => {
    const bottom = atBottom();
    const shape = edgeShape(withMargin(layoutRect(el), rounded(LINE_RADIUS), LINE_MARGIN), bottom, innerHeight);
    if (!tuck.covered) {
      // Keep the region over the moving line until it reaches home.
      const lift = (host.offsetTop - host.getBoundingClientRect().top) * (bottom ? -1 : 1);
      if (lift <= 0.5) {
        return shape;
      }
      const top = Math.max(0, shape.y - lift);
      return { ...shape, y: top, height: shape.y + shape.height - top };
    }
    // Include the gap so the pointer can follow the sliver inward.
    const bounds = line.getBoundingClientRect();
    const depth = bottom ? innerHeight - bounds.top : bounds.bottom;
    const height = coveredHitHeight(depth, tuck.tucked, bottom ? LINE_MARGIN.top : LINE_MARGIN.bottom);
    return { ...shape, y: 0, height, radius: Math.min(shape.radius, height / 2) };
  };
  // The lyrics beside the line, where the page has room for them.
  // A click on them opens all the lyrics.
  const lyricsView =
    lyricPill === null
      ? null
      : new LyricsView(
          lyricPill,
          line,
          () => refreshHitArea(),
          () => lyricsPanel.update(lyricsPanelState()),
          () => lyricsPanel.toggle(lyricPill, lyricsPanelState()),
        );
  // A detached popup sits above the bottom line. While a panel occupies
  // that space, use the regular inline slot so both stay interactive.
  const placePopup = (): void => {
    const above = atBottom() && dropdown.element === null;
    if (above && popupSlot.parentElement !== host) host.append(popupSlot);
    if (!above && popupSlot.parentElement !== line) line.insertBefore(popupSlot, trayButton);
  };
  const shapes = (): HitShape[] => {
    const list = [lineShape(line)];
    // The lyrics sit in the same row, and slide away with the line.
    const lyricBox = lyricsView?.bounds ?? null;
    if (lyricBox !== null) {
      list.push(lineShape(lyricBox));
    }
    if (popupSlot.parentElement === host && popupSlot.offsetWidth > 0) {
      const box = popupSlot.getBoundingClientRect();
      list.push(edgeShape(withMargin(box, rounded(POPUP_RADIUS), LINE_MARGIN), true, innerHeight));
    }
    const open = dropdown.element;
    if (open !== null) {
      list.push(edgeShape(withMargin(layoutRect(open), rounded(DROP_RADIUS), DROP_MARGIN), atBottom(), innerHeight));
    }
    const tipBox = tooltip.bounds;
    if (tipBox !== null) {
      list.push(edgeShape({ ...tipBox, radius: rounded(TIP_RADIUS) }, atBottom(), innerHeight));
    }
    return list;
  };
  const refreshHitArea = trackHitArea(shapes, () => SIZE_ZOOM[settings.look.size]);
  // Live window thumbnails sit on the frames of the open previews.
  const refreshPreviews = trackPreviews(() => apps.previewRequests());
  const dropdown = new Dropdown(drop, line, () => {
    placePopup();
    tuck.refresh();
    rest.wake();
    refreshHitArea();
    refreshPreviews();
    // The item a dropdown opened from does not need its tooltip.
    tooltip.refresh();
  });
  const tooltip = new Tooltip(line, tip, refreshHitArea, () =>
    popupSlot.parentElement === host && popupSlot.offsetWidth > 0,
  );
  window.addEventListener("resize", () => {
    if (atBottom()) {
      tooltip.hide();
      refreshPreviews();
    }
  });

  // Notches, the hit area and the thumbnails follow the line while
  // anything in it moves.
  const follow = (): void => {
    updateNotches(line);
    lyricsView?.place();
    dropdown.follow();
    refreshHitArea();
    refreshPreviews();
  };
  onMotionFrame(follow);
  // A popup can resize both siblings. Positioning the lyrics changes
  // their width, so do that in the frame loop, outside observer delivery.
  const lineResize = new ResizeObserver(() => kick(0));
  lineResize.observe(line);
  lineResize.observe(popupSlot);
  if (lyricPill !== null) lineResize.observe(lyricPill);

  const icons = new IconCache((app) => loadIcon(app));
  installAppScroll(row, follow);
  const apps = new AppsView(row, {
    onCommand: (command) => onAppsCommand(command),
    icons,
    dropdown,
    onPreviewsChange: refreshPreviews,
    loadRecent: (app) => calls.recentFiles(app),
    onRecent: (path) => {
      calls.openRecent(path).catch(logFailure("open_recent"));
    },
    onEnd: (app) => {
      onEndApp(app.id).catch((err: unknown) => {
        logFailure("end_app")(err);
        popup.show("endFailed", apps.endFailedContent(app), "rose", APPS_ALERT_DURATION);
      });
    },
  });
  const startMenu = new StartMenu(startButton, dropdown, calls);
  const launcher = new LauncherView(startButton, {
    dropdown,
    icons,
    loadApps: () => loadInstalled(),
    loadMemory: loadLauncherMemory,
    remember: rememberInLauncher,
    onLaunch: (app) => launchFromLauncher(app, () => onAppsCommand({ type: "launch", app })),
    onFocus: setLauncherFocus,
    onMenu: () => startMenu.open(),
  });
  const quick = new QuickView(statusButton, dropdown, calls);
  const notifications = new NotificationsView(bellButton, dropdown, calls, (tool) => {
    dropdown.close();
    calls.openTool(tool).catch(logFailure("open_tool"));
  });
  let update = NO_UPDATE;
  const clock = new ClockView(clockButton, {
    dropdown,
    onTimerCommand: (command) => onTimerCommand(command),
    onQuickSettings: (anchor) => quick.toggle(anchor),
    needsQuickSettings: () => !quick.reachable,
    onSettings: openSettings,
    onQuit: quitIsland,
    update: () => islandButton(update),
    onUpdate: () => runUpdate("install"),
  });
  const seek = (positionMs: number): void => onMediaCommand({ seek: { positionMs } });
  const mediaPanel = new MediaPanel(mediaSlot, dropdown, seek);
  const lyricsPanel = new LyricsPanel({
    dropdown,
    onSeek: seek,
    onPill: (hidden) => {
      lyricsView?.setHidden(hidden);
      renderLyrics();
    },
  });
  const nowPlaying = new NowPlayingView(
    mediaSlot,
    (command) => onMediaCommand(command),
    () => lyricsPanel.toggle(mediaSlot, lyricsPanelState()),
    // The lyrics take the song's colour, as its capsule does.
    (hue) => {
      const root = document.documentElement.style;
      if (hue === null) {
        root.removeProperty("--song-p");
        root.removeProperty("--song-pi");
      } else {
        root.setProperty("--song-p", `oklch(0.88 0.08 ${hue})`);
        root.setProperty("--song-pi", `oklch(0.47 0.11 ${hue})`);
      }
    },
  );
  const timerView = new TimerActivityView(timerSlot, (command) => onTimerCommand(command));
  // The status marks, in the taskbar's order.
  const privacy = new PrivacyView(statusButton);
  const statusView = new StatusView(statusButton);
  const battery = new BatteryView(statusButton);
  // The hidden icons and the input language, before the clock.
  const tray = new TrayView(trayButton, langButton, dropdown, calls);
  const levels = new LevelView();
  /** The version "Updated to" in the line is about. */
  let updatedTo: string | null = null;
  const notices = new UpdateNotices();
  let noticeFrame = 0;
  /** The notification the peek in the line is about. */
  let peekId: number | null = null;
  // A click on a popup closes it; on an app asking for attention it also
  // switches to that app, on a peek it opens the notification's app, on
  // "Updated to" it opens the release notes, and on "Islet X is out" it
  // gets the update.
  const popup = new PopupSlot(
    popupSlot,
    (kind) => {
      if (kind === "whatsNew" && updatedTo !== null) {
        openReleaseNotes(updatedTo);
      }
      if (kind === "updateOut") {
        notices.acknowledge();
        runUpdate("install");
      }
      if (kind === "peek" && peekId !== null) {
        calls.openNotification(peekId).catch(logFailure("open_notification"));
      }
      if (kind === "apps") {
        apps.openAlert();
      }
    },
    () => {
      tuck.refresh();
      rest.wake();
      if (popupSlot.parentElement === host) {
        tooltip.hide();
        refreshHitArea();
      }
      cancelAnimationFrame(noticeFrame);
      if (popup.kind === "updateOut") {
        noticeFrame = requestAnimationFrame(() => notices.displayed());
      } else {
        notices.interrupt();
      }
      if (popup.kind !== null) {
        particles?.wake();
      } else {
        announceUpdate();
      }
    },
  );
  // An open dropdown or popup keeps the island out while a window is
  // under it.
  // The hit area follows the line frame by frame while it slides.
  const tuck = new Tuck(
    host,
    () => dropdown.element !== null || popup.kind !== null,
    () => {
      kick(700);
      follow();
    },
  );
  // Loops move while someone looks at the island, and rest otherwise.
  const rest = new Rest(host, () => dropdown.element !== null || popup.kind !== null);

  const shows = (item: ShowItem): boolean => settings.show[item];

  let covered = false;
  // Windows reports coverage only while no strip is reserved.
  const followCover = (): void =>
    tuck.setCovered(covered && settings.island.slideAway);

  let appsStatus = NO_APPS;
  let activeApp: string | null = null;

  const showApps = (payload: AppsPayload): void => {
    const next = applyAppsPayload(appsStatus, payload);
    if (next === appsStatus) {
      return;
    }
    appsStatus = next;
    apps.render(next.apps, next.pins);
    tooltip.refresh();
    // Another app came to the front, most likely from a click outside the
    // island, which the island never sees. Unless the click was in the
    // dropdown itself, or just opened it, it is time to close it. The launcher holds the
    // keyboard instead, and closes when the island loses it.
    const active = next.apps.find((app) => app.active)?.id ?? null;
    const typing = dropdown.key === LAUNCHER && document.hasFocus();
    if (active !== activeApp && !typing && dropdown.sinceTouched() > 600) {
      dropdown.close();
    }
    activeApp = active;
    if (payload.attention !== null && apps.setAlert(payload.attention)) {
      const content = apps.alertContent();
      if (content !== null) {
        popup.show("apps", content, "lilac", APPS_ALERT_DURATION);
      }
    }
  };

  let mediaState: NowPlaying | null = null;
  let mediaMoment = "";
  const renderMedia = (): void => {
    if (mediaState !== null) {
      const shown = shows("media") ? mediaState : { ...mediaState, session: null };
      nowPlaying.render(shown);
      mediaPanel.update(shown.session, shown.artwork);
    }
  };
  let lyricsPayload = NO_LYRICS;
  /** The song the lyrics are for: the one shown, while the setting is on. */
  const lyricsSession = (): MediaSession | null =>
    shows("media") && settings.lyrics.find ? (mediaState?.session ?? null) : null;
  const lyricsPanelState = (): LyricsPanelState => {
    const session = lyricsSession();
    return {
      payload: lyricsPayload,
      session,
      artwork: session === null ? null : (mediaState?.artwork ?? null),
      pillHidden: lyricsView?.hidden ?? true,
      sung: lyricsView?.lineSung ?? -2,
    };
  };
  /** The lyrics follow the song shown, while the setting is on. */
  const renderLyrics = (): void => {
    const session = lyricsSession();
    lyricsView?.setLines(syncedLines(lyricsPayload, session));
    lyricsView?.setSession(session);
    nowPlaying.setLyrics(session !== null);
    if (session === null && dropdown.key === LYRICS_PANEL) {
      dropdown.close();
    }
    lyricsPanel.update(lyricsPanelState());
  };
  const showLyrics = (payload: LyricsPayload): void => {
    const next = applyLyricsPayload(lyricsPayload, payload);
    if (next !== lyricsPayload) {
      lyricsPayload = next;
      renderLyrics();
    }
  };
  const showMedia = (state: NowPlaying): void => {
    mediaState = state;
    renderMedia();
    renderLyrics();
    // Playing, pausing or a new song is worth a moment of movement; the
    // position moving along is not.
    const session = state.session;
    const moment = session === null ? "" : `${session.status}\n${session.title}\n${session.artist}`;
    if (theme.setActive("mediaPlaying", session?.status === "playing") || moment !== mediaMoment) {
      rest.wake();
    }
    mediaMoment = moment;
    tooltip.refresh();
  };

  let timerStatus = NO_TIMER;
  const showTimer = (payload: TimerPayload): void => {
    const next = applyTimerPayload(timerStatus, payload, performance.now());
    if (next === timerStatus) {
      return;
    }
    timerStatus = next;
    timerView.setStatus(next);
    if (theme.setActive("timerRunning", next.timer?.running === true)) {
      rest.wake();
    }
    tooltip.refresh();
    if (payload.alert !== null) {
      popup.show(
        "timer",
        timerView.alertContent(payload.alert, next.timer),
        alertTint(payload.alert),
        TIMER_ALERT_DURATION,
      );
    }
  };

  const showBattery = (status: BatteryStatus, alert: BatteryAlert | null): void => {
    battery.setReading(status.battery);
    quick.setBattery(status.battery);
    if (theme.setActive("charging", status.battery?.charging === true)) {
      rest.wake();
    }
    tooltip.refresh();
    if (alert !== null && status.battery !== null && shows("battery")) {
      battery.setAlert(alert);
      popup.show("battery", battery.element, battery.tint, alertDuration(alert));
    }
  };

  const showStatus = (status: StatusPayload): void => {
    statusView.set(status);
    quick.setStatus(status);
    tray.setLanguage(status.language);
    tooltip.refresh();
  };

  const showLevel = (level: Level): void => {
    quick.setLevel(level);
    // The quick settings have sliders that show it.
    if (!shows("levels") || quick.isOpen) {
      return;
    }
    levels.render(level);
    popup.show("level", levels.element, levels.tint, LEVEL_DURATION);
  };

  let privacyStatus: PrivacyStatus | null = null;
  const renderPrivacy = (): void => {
    if (privacyStatus !== null) {
      privacy.setApps(shows("privacy") ? privacyStatus.apps : NO_SENSORS);
    }
  };
  const showPrivacy = (status: PrivacyStatus, started: SensorApps | null): void => {
    privacyStatus = status;
    renderPrivacy();
    if (started !== null && shows("privacy")) {
      privacy.setStarted(started);
      popup.show("privacy", privacy.element, privacy.tint, PRIVACY_ALERT_DURATION);
    }
  };

  // The line arrives softly, and its icons follow one after another.
  const arrive = (): void => {
    animate(
      line,
      [
        { opacity: 0, transform: "translateY(var(--arrival, -12px)) scale(0.9)", filter: "blur(6px)" },
        { opacity: 1, transform: "none", filter: "blur(0)" },
      ],
      { delay: 60, fill: "backwards" },
    );
    kick(1400);
  };
  arrive();

  // The theme can change with the date and the settings. Only the latest
  // answer counts, and the same theme stays put.
  let day = "";
  let themeRequest = 0;
  const followTheme = (): void => {
    const request = ++themeRequest;
    loadTheme(day)
      .then((chosen) => {
        if (request === themeRequest && chosen?.id !== theme.current?.id) {
          wear(chosen);
        }
      })
      .catch((err: unknown) => {
        console.error("failed to load the theme", err);
      });
  };
  watchDay((today) => {
    day = today;
    followTheme();
  });

  /** Which popup goes with which thing the line can show. */
  const POPUPS: Partial<Record<string, ShowItem>> = {
    battery: "battery",
    level: "levels",
    privacy: "privacy",
    peek: "notifications",
  };

  /** The place the line is drawn for, once the settings are known. */
  let place: string | undefined;

  const applySettings = (next: Settings): void => {
    const themeChanged = JSON.stringify(next.theme) !== JSON.stringify(settings.theme);
    const particlesChanged = next.look.particles !== settings.look.particles;
    const clockChanged = JSON.stringify(next.clock) !== JSON.stringify(settings.clock);
    settings = next;
    look.set(next.look);
    if (particlesChanged) {
      showParticles();
    }
    if (clockChanged) {
      clock.setStyle(next.clock.hours, next.clock.date);
    }
    popup.stay = STAY_FACTOR[next.popups.stay];
    if (place !== next.island.place || document.documentElement.dataset.edge !== next.island.edge) {
      document.documentElement.dataset.edge = next.island.edge;
      tooltip.hide();
      document.documentElement.dataset.place = next.island.place;
      dropdown.close();
      placePopup();
      // It arrives at its new place the way it first did.
      if (place !== undefined) {
        arrive();
      }
      place = next.island.place;
    }
    renderMedia();
    renderLyrics();
    renderPrivacy();
    battery.setShown(next.show.battery);
    statusView.setShown(next.show.status);
    tray.setShown(next.show.hiddenIcons, next.show.language);
    notifications.setShown(next.show.notifications);
    const item = popup.kind === null ? undefined : POPUPS[popup.kind];
    if (item !== undefined && !next.show[item]) {
      popup.dismiss();
    }
    followCover();
    tooltip.refresh();
    if (themeChanged) {
      followTheme();
    }
    kick(700);
  };
  let settingsRevision = -1;
  watchSettings((payload) => {
    if (payload.revision > settingsRevision) {
      settingsRevision = payload.revision;
      applySettings(payload.settings);
    }
  }).catch((err: unknown) => {
    console.error("failed to watch the settings", err);
  });

  watchAccent((payload) => look.receive(payload)).catch((err: unknown) => {
    console.error("failed to watch the accent colour", err);
  });

  watchCover((now) => {
    covered = now;
    followCover();
  }).catch((err: unknown) => {
    console.error("failed to watch windows under the island", err);
  });
  let shortcut = NO_SHORTCUT;
  watchShortcut((payload) => {
    shortcut = applyShortcutPayload(shortcut, payload);
    launcher.setShortcut(shortcut.state);
    tooltip.refresh();
  }).catch((err: unknown) => {
    console.error("failed to watch the launcher shortcut", err);
  });
  watchShortcutPress(() => launcher.toggle()).catch((err: unknown) => {
    console.error("failed to listen for the launcher shortcut", err);
  });
  watchApps(showApps).catch((err: unknown) => {
    console.error("failed to watch running apps", err);
  });
  watchMedia(showMedia).catch((err: unknown) => {
    console.error("failed to watch media", err);
  });
  watchLyrics(showLyrics).catch((err: unknown) => {
    console.error("failed to watch lyrics", err);
  });
  watchTimer(showTimer).catch((err: unknown) => {
    console.error("failed to watch the timer", err);
  });
  watchBattery(showBattery).catch((err: unknown) => {
    console.error("failed to watch the battery", err);
  });
  watchStatus(showStatus).catch((err: unknown) => {
    console.error("failed to watch the network and sound", err);
  });
  watchTray((icons) => tray.setIcons(icons)).catch((err: unknown) => {
    console.error("failed to watch the tray", err);
  });
  watchLevels(showLevel).catch((err: unknown) => {
    console.error("failed to watch volume and brightness", err);
  });
  // Wait for fullscreen to end and for any other popup to finish. Read
  // the latest state then, in case the user already started the update.
  function announceUpdate(): void {
    const notice = notices.next(update, !document.hidden && popup.kind === null);
    if (notice !== null) {
      popup.show("updateOut", updateFace(notice), "butter", UPDATE_NOTICE_DURATION);
    }
  }
  document.addEventListener("visibilitychange", () => {
    if (document.hidden && popup.kind === "updateOut") {
      popup.dismiss();
    } else {
      announceUpdate();
    }
  });
  const showUpdate = (payload: UpdatePayload): void => {
    const next = applyUpdatePayload(update, payload);
    if (next === update) {
      return;
    }
    update = next;
    clock.refresh();
    if (popup.kind === "updateOut") {
      popup.dismiss();
    } else {
      announceUpdate();
    }
  };
  watchUpdate(showUpdate).catch((err: unknown) => {
    console.error("failed to watch for updates", err);
  });
  watchPeeks((notification) => {
    notifications.markNew(notification.id);
    if (shows("notifications")) {
      peekId = notification.id;
      popup.show("peek", peekFace(notification), "sky", PEEK_DURATION);
    }
  }).catch((err: unknown) => {
    console.error("failed to watch for new notifications", err);
  });
  // Once the island has settled, say a new version just started.
  loadWhatsNew()
    .then((version) => {
      if (version !== null) {
        updatedTo = version;
        const show = (): void =>
          popup.show("whatsNew", whatsNewFace(version), "mint", WHATS_NEW_DURATION);
        setTimeout(show, 1500);
      }
    })
    .catch((err: unknown) => {
      console.error("failed to ask what is new", err);
    });
  watchPrivacy(showPrivacy).catch((err: unknown) => {
    console.error("failed to watch camera and microphone use", err);
  });

  // `npm run dev`, then open http://localhost:1420/?demo to style the
  // island in a normal browser. Removed from production builds.
  if (import.meta.env.DEV && new URLSearchParams(location.search).has("demo")) {
    document.body.classList.add("is-demo");
    let release = 0;
    // E switches edges, B goes through backgrounds, G through how much shows
    // through the line and R through corners. T pretends a window went under
    // the island, or left it, P that a notification came, U that Islet was
    // just updated, and O that a new version is out (Shift+O for a portable
    // copy).
    window.addEventListener("keydown", (event) => {
      if (event.target instanceof HTMLInputElement) {
        return;
      }
      if (event.key === "e") {
        const edge = settings.island.edge === "bottom" ? "top" : "bottom";
        applySettings({ ...settings, island: { ...settings.island, edge } });
      }
      if (event.key === "b") {
        const backgrounds = ["theme", "#f5ecdc", "#3f7fd6", "#777777", "#33233f", "#101113"] as const;
        const at = backgrounds.findIndex((background) => background === settings.look.background);
        const background = backgrounds[(at + 1) % backgrounds.length] ?? "theme";
        applySettings({ ...settings, look: { ...settings.look, background } });
      }
      if (event.key === "g") {
        const seeThrough = ({ none: "some", some: "more", more: "none" } as const)[settings.look.seeThrough];
        applySettings({ ...settings, look: { ...settings.look, seeThrough } });
      }
      if (event.key === "r") {
        const corners = ({ round: "soft", soft: "square", square: "round" } as const)[settings.look.corners];
        applySettings({ ...settings, look: { ...settings.look, corners } });
      }
      if (event.key === "t") {
        tuck.setCovered(!tuck.covered);
      }
      if (event.key === "u") {
        popup.show("whatsNew", whatsNewFace("0.3.0"), "mint", WHATS_NEW_DURATION);
      }
      if (event.key.toLowerCase() === "o" && !event.repeat) {
        showUpdate({
          revision: release,
          current: "0.2.0",
          portable: event.shiftKey,
          state: { kind: "available", version: `0.3.${release}` },
        });
        release += 1;
      }
      if (event.key === "p") {
        const notification = {
          id: 0,
          appName: "Messages",
          title: "Olena",
          text: "Are we still on for tomorrow at seven?",
          image: null,
        };
        popup.show("peek", peekFace(notification), "sky", PEEK_DURATION);
      }
    });
    void import("./appsDemo").then(({ startAppsDemo }) => {
      const demo = startAppsDemo(showApps);
      onAppsCommand = demo.onCommand;
      onEndApp = demo.endApp;
      loadIcon = demo.loadIcon;
      loadInstalled = demo.loadInstalled;
    });
    void Promise.all([import("./mediaDemo"), import("./lyricsDemo")]).then(
      ([{ startDemo }, { demoLyrics }]) => {
        // The demo songs come with made-up lyrics, so they are on.
        applySettings({ ...settings, lyrics: { find: true } });
        let revision = 0;
        onMediaCommand = startDemo((state) => {
          showMedia(state);
          revision += 1;
          showLyrics(demoLyrics(state.session, revision));
        });
      },
    );
    void import("./timerDemo").then(({ startTimerDemo }) => {
      onTimerCommand = startTimerDemo(showTimer);
    });
    void import("./batteryDemo").then(({ startBatteryDemo }) => {
      startBatteryDemo(showBattery);
    });
    void Promise.all([
      import("./levelDemo"),
      import("./statusDemo"),
      import("./systemDemo"),
    ]).then(
      ([{ startLevelDemo }, { startStatusDemo }, { startSystemDemo }]) => {
        const demo = startStatusDemo(showStatus);
        startLevelDemo((level) => {
          showLevel(level);
          demo.onLevel(level);
        });
        startSystemDemo(calls, demo, (icons) => tray.setIcons(icons));
      },
    );
    void import("./themeDemo").then(({ startThemeDemo }) => {
      startThemeDemo(wear);
    });
    void import("./privacyDemo").then(({ startPrivacyDemo }) => {
      startPrivacyDemo(showPrivacy);
    });
  }
}
