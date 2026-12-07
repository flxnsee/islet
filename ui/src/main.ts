import {
  type AppsCommand,
  type AppsPayload,
  IconCache,
  NO_APPS,
  applyAppsPayload,
  loadAppIcon,
  sendAppsCommand,
  watchApps,
} from "./apps";
import { AppsView } from "./appsView";
import { ClockView } from "./clock";
import { Dropdown } from "./dropdown";
import { type HitShape, layoutRect, trackHitArea, withMargin } from "./hitArea";
import { animate, installEasings, kick, onMotionFrame } from "./motion";
import { updateNotches } from "./notch";
import { type TimerCommand, sendTimerCommand } from "./timer";
import { Tooltip } from "./tooltip";

/** Room for the line's shadow in the click-through region. */
const LINE_MARGIN = { x: 4, top: 3, bottom: 6 };

/** Room for a dropdown's shadow. */
const DROP_MARGIN = { x: 6, top: 3, bottom: 10 };

const LINE_RADIUS = 22;
const DROP_RADIUS = 16;
const TIP_RADIUS = 8;

const byId = (id: string): HTMLElement | null => document.getElementById(id);

const line = byId("line");
const row = byId("apps");
const drop = byId("drop");
const tip = byId("tip");
const clockButton = byId("clock");

if (line && row && drop && tip && clockButton) {
  installEasings();

  let onAppsCommand: (command: AppsCommand) => void = sendAppsCommand;
  let onTimerCommand: (command: TimerCommand) => void = sendTimerCommand;
  let loadIcon: (app: string) => Promise<string | null> = loadAppIcon;

  // Only what is drawn catches the mouse: the line, an open dropdown and
  // the tooltip, each with room for its shadow.
  const shapes = (): HitShape[] => {
    const list = [withMargin(layoutRect(line), LINE_RADIUS, LINE_MARGIN)];
    const open = dropdown.element;
    if (open !== null) {
      list.push(withMargin(layoutRect(open), DROP_RADIUS, DROP_MARGIN));
    }
    if (tooltip.visible) {
      const rect = tooltip.element.getBoundingClientRect();
      list.push({ x: rect.x, y: rect.y, width: rect.width, height: rect.height, radius: TIP_RADIUS });
    }
    return list;
  };
  const refreshHitArea = trackHitArea(shapes);
  const dropdown = new Dropdown(drop, line, refreshHitArea);
  const tooltip = new Tooltip(line, tip, refreshHitArea);

  // Notches and the hit area follow the line while anything in it moves.
  const follow = (): void => {
    updateNotches(line);
    refreshHitArea();
  };
  onMotionFrame(follow);
  new ResizeObserver(follow).observe(line);

  const apps = new AppsView(row, {
    onCommand: (command) => onAppsCommand(command),
    icons: new IconCache((app) => loadIcon(app)),
    dropdown,
  });
  new ClockView(clockButton, dropdown, (command) => onTimerCommand(command));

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
    // dropdown itself, it is time to close it.
    const active = next.apps.find((app) => app.active)?.id ?? null;
    if (active !== activeApp && dropdown.sinceTouched() > 600) {
      dropdown.close();
    }
    activeApp = active;
  };

  // The line arrives softly, and its icons follow one after another.
  animate(
    line,
    [
      { opacity: 0, transform: "translateY(-12px) scale(0.9)", filter: "blur(6px)" },
      { opacity: 1, transform: "none", filter: "blur(0)" },
    ],
    { delay: 60, fill: "backwards" },
  );
  kick(1400);

  watchApps(showApps).catch((err: unknown) => {
    console.error("failed to watch running apps", err);
  });

  // `npm run dev`, then open http://localhost:1420/?demo to style the
  // island in a normal browser. Removed from production builds.
  if (import.meta.env.DEV && new URLSearchParams(location.search).has("demo")) {
    document.body.classList.add("is-demo");
    void import("./appsDemo").then(({ startAppsDemo }) => {
      const demo = startAppsDemo(showApps);
      onAppsCommand = demo.onCommand;
      loadIcon = demo.loadIcon;
    });
    void import("./timerDemo").then(({ startTimerDemo }) => {
      onTimerCommand = startTimerDemo(() => {});
    });
  }
}
