import { LANGUAGES, type StatusDemo } from "./statusDemo";
import type { Notification, QuickState, SystemCalls, TrayIcon, WifiNetwork } from "./system";

const COLOURS = ["#f3a6b6", "#8fc7e8", "#9fd8b4", "#f2c879", "#b9a6ee", "#f0a884"];

/** A rounded square, as an SVG URL. */
function dot(index: number): string {
  const colour = COLOURS[index % COLOURS.length];
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32">` +
    `<rect x="2" y="2" width="28" height="28" rx="9" fill="${colour}"/></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

const NETWORKS: WifiNetwork[] = [
  { name: "Lighthouse", bars: 5, secured: true, saved: true, connected: true },
  { name: "Cafe Guest", bars: 3, secured: false, saved: true, connected: false },
  { name: "Neighbour 5G", bars: 2, secured: true, saved: false, connected: false },
  { name: "Library", bars: 1, secured: false, saved: false, connected: false },
];

/** Answers `value` after a moment, as Windows does. */
function later<T>(value: T, delay = 60): Promise<T> {
  return new Promise((resolve) => setTimeout(() => resolve(value), delay));
}

/**
 * Development only: stands in for Windows behind the island's panels, so
 * they can be styled in a normal browser. Replaces the functions in
 * `calls`; what would leave the island is logged instead.
 */
export function startSystemDemo(
  calls: SystemCalls,
  status: StatusDemo,
  showTray: (icons: TrayIcon[]) => void,
): void {
  let quick: QuickState = { wifi: true, bluetooth: false, brightness: 80 };
  let language = "ENG";
  let notes: Notification[] = [
    ["Olena", "Are we still on for tomorrow at seven?"],
    ["Build finished", "All 214 checks passed."],
    ["Calendar", "Dentist in an hour, on the other side of the river, so leave a little early."],
    ["Update ready", ""],
  ].map(([title = "", text = ""], i) => ({ id: i, appName: "Demo", title, text, image: dot(i) }));

  const log =
    (what: string) =>
    (...args: unknown[]): Promise<void> => {
      console.info(what, ...args);
      return Promise.resolve();
    };

  const demo: SystemCalls = {
    trayClick: log("tray click"),
    quickState: () => later(quick),
    quickCommand: (command) => {
      switch (command.type) {
        case "volume":
          status.setSound({ percent: command.percent, muted: false });
          break;
        case "mute":
          status.setSound({ muted: command.on });
          break;
        case "brightness":
          quick = { ...quick, brightness: command.percent };
          break;
        case "radio":
          quick = { ...quick, [command.kind]: command.on };
          break;
      }
      return later(undefined);
    },
    wifiNetworks: () => later(NETWORKS, 600),
    wifiConnect: (name) => {
      for (const network of NETWORKS) {
        network.connected = network.name === name;
      }
      return later(undefined);
    },
    notifications: () => later({ access: "allowed", list: notes }),
    dismiss: (id) => {
      notes = id === null ? [] : notes.filter((note) => note.id !== id);
      return later(undefined);
    },
    openNotification: log("open notification"),
    openTool: log("open tool"),
    power: log("power"),
    languages: () =>
      later(
        LANGUAGES.flatMap((entry, id) =>
          entry === null ? [] : [{ id, ...entry, active: entry.code === language }],
        ),
      ),
    setLanguage: (id) => {
      language = LANGUAGES[id]?.code ?? language;
      status.setLanguage(language);
      return later(undefined);
    },
    recentFiles: (app) =>
      later(
        app === "demo:files"
          ? ["Budget 2026.xlsx", "Trip plan.docx"].map((name) => ({ name, path: name }))
          : [],
      ),
    openRecent: log("open recent"),
  };
  Object.assign(calls, demo);
  showTray(COLOURS.map((_, i) => ({ id: i, tip: `Demo app ${i + 1}`, image: dot(i) })));
}
