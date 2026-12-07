import {
  type Activity,
  PageDots,
  compactActivity,
  defaultPage,
  expandedPages,
  keepPage,
  movePage,
} from "./activity";
import {
  APPS_ALERT_DURATION,
  type AppsCommand,
  type AppsPayload,
  IconCache,
  NO_APPS,
  anyAttention,
  applyAppsPayload,
  loadAppIcon,
  sendAppsCommand,
  watchApps,
} from "./apps";
import { AppsView } from "./appsView";
import { Banner } from "./banner";
import { type BatteryAlert, type BatteryStatus, alertDuration, watchBattery } from "./battery";
import { BatteryView } from "./batteryView";
import { trackHitArea } from "./hitArea";
import { LEVEL_DURATION, type Level, watchLevels } from "./level";
import { LevelView } from "./levelView";
import { type MediaCommand, type NowPlaying, sendMediaCommand, watchMedia } from "./media";
import { NowPlayingView } from "./nowPlaying";
import { Pill } from "./pill";
import {
  PRIVACY_ALERT_DURATION,
  type PrivacyStatus,
  type SensorApps,
  watchPrivacy,
} from "./privacy";
import { PrivacyView } from "./privacyView";
import {
  NO_TIMER,
  TIMER_ALERT_DURATION,
  type TimerCommand,
  type TimerPayload,
  applyTimerPayload,
  sendTimerCommand,
  watchTimer,
} from "./timer";
import { TimerActivityView } from "./timerView";

/** Wheel events closer together than this move only one page. */
const WHEEL_COOLDOWN = 400;

const island = document.querySelector<HTMLDivElement>("#island");

if (island) {
  const refreshHitArea = trackHitArea(island);
  const pill = new Pill(island, refreshHitArea);
  const banner = new Banner(pill, island);
  let onMediaCommand: (command: MediaCommand) => void = sendMediaCommand;
  let onTimerCommand: (command: TimerCommand) => void = sendTimerCommand;
  let onAppsCommand: (command: AppsCommand) => void = sendAppsCommand;
  let loadIcon: (app: string) => Promise<string | null> = loadAppIcon;
  const nowPlaying = new NowPlayingView(island, (command) => onMediaCommand(command));
  const timerView = new TimerActivityView(island, (command) => {
    onTimerCommand(command);
    // A new timer shows in the collapsed pill, like any live activity.
    if (command.type.startsWith("start")) {
      pill.setState("collapsed");
    }
  });
  const appsView = new AppsView(island, {
    onCommand: (command) => onAppsCommand(command),
    // After picking a window the island gets out of the way, like a dock.
    onDone: () => {
      pill.setState("collapsed");
      refreshActivity();
    },
    icons: new IconCache((app) => loadIcon(app)),
  });
  const battery = new BatteryView(island);
  const levels = new LevelView(island);
  const privacy = new PrivacyView(island);

  let timerStatus = NO_TIMER;
  let appsStatus = NO_APPS;
  let page: Activity = "apps";

  const activities = () => ({ media: nowPlaying.active, timer: timerStatus.timer !== null });

  // `data-compact` picks what the collapsed pill shows and `data-page` the
  // expanded page; CSS reveals the matching views for the pill's state.
  const refreshActivity = (): void => {
    const active = activities();
    page = keepPage(active, page);
    const compact = compactActivity(active);
    if (compact === null) {
      delete island.dataset.compact;
    } else {
      island.dataset.compact = compact;
    }
    island.dataset.page = page;
    dots.render(expandedPages(active), page);
  };

  const dots = new PageDots(island, (next) => {
    page = next;
    refreshActivity();
  });

  // A click dismisses a popup, and otherwise opens or closes the pill. A
  // click on an app asking for attention switches to it.
  island.addEventListener("click", () => {
    if (banner.active) {
      if (banner.kind === "apps") {
        appsView.openAlert();
      }
      banner.dismiss();
      return;
    }
    if (pill.state !== "expanded") {
      page = defaultPage(activities());
      appsView.showRow();
    }
    pill.toggle();
    refreshActivity();
  });

  // Scrolling over the open pill moves between its pages.
  let wheelReady = 0;
  island.addEventListener(
    "wheel",
    (event) => {
      const delta = event.deltaY || event.deltaX;
      if (pill.state !== "expanded" || delta === 0) {
        return;
      }
      event.preventDefault();
      if (event.timeStamp < wheelReady) {
        return;
      }
      wheelReady = event.timeStamp + WHEEL_COOLDOWN;
      page = movePage(activities(), page, delta);
      refreshActivity();
    },
    { passive: false },
  );

  const showMedia = (state: NowPlaying): void => {
    const wasShowing = page === "media";
    nowPlaying.render(state);
    // The page being looked at went away, so close the pill.
    if (!nowPlaying.active && wasShowing) {
      if (banner.active) {
        banner.resumeTo("collapsed");
      } else {
        pill.setState("collapsed");
      }
    }
    refreshActivity();
  };

  const showTimer = (payload: TimerPayload): void => {
    const next = applyTimerPayload(timerStatus, payload, performance.now());
    if (next === timerStatus) {
      return;
    }
    timerStatus = next;
    timerView.setStatus(next);
    if (payload.alert !== null) {
      timerView.setAlert(payload.alert, next.timer);
      banner.show("timer", TIMER_ALERT_DURATION);
    }
    refreshActivity();
  };

  const showApps = (payload: AppsPayload): void => {
    const next = applyAppsPayload(appsStatus, payload);
    if (next === appsStatus) {
      return;
    }
    appsStatus = next;
    appsView.render(next.apps, next.pins);
    appsView.setAttention(anyAttention(next.apps));
    if (payload.attention !== null && appsView.setAlert(payload.attention)) {
      banner.show("apps", APPS_ALERT_DURATION);
    }
  };

  const showBattery = (status: BatteryStatus, alert: BatteryAlert | null): void => {
    battery.setReading(status.battery);
    if (alert !== null && status.battery !== null) {
      battery.setAlert(alert);
      banner.show("battery", alertDuration(alert));
    }
  };

  const showLevel = (level: Level): void => {
    levels.render(level);
    banner.show("level", LEVEL_DURATION);
  };

  const showPrivacy = (status: PrivacyStatus, started: SensorApps | null): void => {
    privacy.setApps(status.apps);
    if (started !== null) {
      privacy.setStarted(started);
      banner.show("privacy", PRIVACY_ALERT_DURATION);
    }
  };

  refreshActivity();

  watchApps(showApps).catch((err: unknown) => {
    console.error("failed to watch running apps", err);
  });
  watchMedia(showMedia).catch((err: unknown) => {
    console.error("failed to watch media", err);
  });
  watchTimer(showTimer).catch((err: unknown) => {
    console.error("failed to watch the timer", err);
  });
  watchBattery(showBattery).catch((err: unknown) => {
    console.error("failed to watch the battery", err);
  });
  watchLevels(showLevel).catch((err: unknown) => {
    console.error("failed to watch volume and brightness", err);
  });
  watchPrivacy(showPrivacy).catch((err: unknown) => {
    console.error("failed to watch camera and microphone use", err);
  });

  // `npm run dev`, then open http://localhost:1420/?demo to style the
  // activities in a normal browser. Removed from production builds.
  if (import.meta.env.DEV && new URLSearchParams(location.search).has("demo")) {
    void import("./appsDemo").then(({ startAppsDemo }) => {
      const demo = startAppsDemo(showApps);
      onAppsCommand = demo.onCommand;
      loadIcon = demo.loadIcon;
    });
    void import("./mediaDemo").then(({ startDemo }) => {
      onMediaCommand = startDemo(showMedia);
    });
    void import("./timerDemo").then(({ startTimerDemo }) => {
      onTimerCommand = startTimerDemo(showTimer);
    });
    void import("./batteryDemo").then(({ startBatteryDemo }) => {
      startBatteryDemo(showBattery);
    });
    void import("./levelDemo").then(({ startLevelDemo }) => {
      startLevelDemo(showLevel);
    });
    void import("./privacyDemo").then(({ startPrivacyDemo }) => {
      startPrivacyDemo(showPrivacy);
    });
  }
}
