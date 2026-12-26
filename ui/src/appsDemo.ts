import type { AppWindow, AppsCommand, AppsPayload, PinnedApp, RunningApp } from "./apps";
import type { InstalledApp } from "./launcher";

interface DemoApp {
  id: string;
  name: string;
  colour: string;
  windows: { id: number; title: string; minimized: boolean }[];
}

const APPS: DemoApp[] = [
  { id: "demo:files", name: "Files", colour: "#f2b233", windows: [] },
  { id: "demo:browser", name: "Browser", colour: "#3478f6", windows: [] },
  { id: "demo:chat", name: "Chat", colour: "#7d5cf0", windows: [] },
  { id: "demo:editor", name: "Editor", colour: "#2fa36b", windows: [] },
  { id: "demo:music", name: "Music", colour: "#f2555a", windows: [] },
];

/** Installed apps besides the ones above, for the launcher. */
const MORE_INSTALLED = [
  "Calculator",
  "Calendar",
  "Camera",
  "Clock",
  "Mail",
  "Maps",
  "Notepad",
  "Paint",
  "Photos",
  "Settings",
  "Terminal",
  "Visual Studio Code",
  "Weather",
];

const TITLES: Record<string, string[]> = {
  "demo:files": ["Downloads", "Pictures"],
  "demo:browser": ["News - Browser", "Docs - Browser", "Mail - Browser"],
  "demo:chat": ["Chat"],
  "demo:editor": ["notes.md - Editor"],
  "demo:music": ["Music"],
};

/** A rounded square in the app's colour with its letter, as an SVG URL. */
function demoIcon(app: DemoApp): string {
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">` +
    `<rect width="64" height="64" rx="15" fill="${app.colour}"/>` +
    `<text x="32" y="43" font-family="Segoe UI, sans-serif" font-size="30" font-weight="700" ` +
    `text-anchor="middle" fill="#fff">${app.name.charAt(0)}</text></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

/**
 * Development only: stand-in running apps, so the apps page can be styled
 * in a normal browser. `w` opens a window of a random app, `a` makes the
 * chat app ask for attention. Music and Files start pinned, and Music is
 * not running.
 *
 * Ending the editor fails, as for an app that runs as administrator.
 *
 * Returns the command handler, what ends an app, the icon loader and the installed apps
 * loader the views should use.
 */
export function startAppsDemo(send: (payload: AppsPayload) => void): {
  onCommand: (command: AppsCommand) => void;
  endApp: (app: string) => Promise<void>;
  loadIcon: (app: string) => Promise<string | null>;
  loadInstalled: () => Promise<InstalledApp[]>;
} {
  const apps = APPS.map((app) => ({ ...app, windows: [...app.windows] }));
  let nextId = 100;
  let revision = 0;
  let foreground: number | null = null;
  const attention = new Set<number>();
  const order: number[] = [];
  let pins: string[] = ["demo:music", "demo:files"];

  const open = (app: DemoApp): number => {
    const titles = TITLES[app.id] ?? [app.name];
    const id = nextId++;
    app.windows.push({ id, title: titles[app.windows.length % titles.length] ?? "", minimized: false });
    order.push(id);
    return id;
  };

  for (const id of ["demo:files", "demo:browser", "demo:browser", "demo:chat", "demo:editor"]) {
    const app = apps.find((a) => a.id === id);
    if (app !== undefined) {
      foreground = open(app);
    }
  }

  const view = (): RunningApp[] =>
    order
      .map((id) => apps.find((app) => app.windows.some((w) => w.id === id)))
      .filter((app, i, all): app is DemoApp => app !== undefined && all.indexOf(app) === i)
      .map((app) => {
        const windows: AppWindow[] = app.windows.map((w) => ({
          ...w,
          active: w.id === foreground,
          attention: attention.has(w.id),
        }));
        return {
          id: app.id,
          name: app.name,
          active: windows.some((w) => w.active),
          attention: windows.some((w) => w.attention),
          windows,
          canEnd: app.id !== "demo:files",
          alsoEnds: [],
        };
      });

  const emit = (asking: string | null = null): void => {
    revision += 1;
    const pinned: PinnedApp[] = pins
      .map((id) => apps.find((app) => app.id === id))
      .filter((app): app is DemoApp => app !== undefined)
      .map((app) => ({ id: app.id, name: app.name }));
    send({ revision, apps: view(), pins: pinned, attention: asking });
  };

  const find = (window: number) => {
    for (const app of apps) {
      const found = app.windows.find((w) => w.id === window);
      if (found !== undefined) {
        return { app, window: found };
      }
    }
    return undefined;
  };

  const activate = (window: number): void => {
    const found = find(window);
    if (found !== undefined) {
      found.window.minimized = false;
      foreground = window;
      attention.delete(window);
    }
  };

  const onCommand = (command: AppsCommand): void => {
    switch (command.type) {
      case "click": {
        const app = apps.find((a) => a.id === command.app);
        if (app === undefined) {
          return;
        }
        if (app.windows.length === 0) {
          if (pins.includes(app.id)) {
            foreground = open(app);
          }
          break;
        }
        const front = app.windows.findIndex((w) => w.id === foreground);
        if (front !== -1 && app.windows.length === 1) {
          const only = app.windows[0];
          if (only !== undefined) {
            only.minimized = true;
          }
          foreground = null;
        } else {
          const next = app.windows[(front + 1) % app.windows.length];
          if (next !== undefined) {
            activate(next.id);
          }
        }
        break;
      }
      case "activate":
        activate(command.window);
        break;
      case "minimize": {
        const found = find(command.window);
        if (found !== undefined) {
          found.window.minimized = true;
          if (foreground === command.window) {
            foreground = null;
          }
        }
        break;
      }
      case "close": {
        const found = find(command.window);
        if (found !== undefined) {
          found.app.windows = found.app.windows.filter((w) => w.id !== command.window);
          order.splice(order.indexOf(command.window), 1);
          attention.delete(command.window);
          if (foreground === command.window) {
            foreground = null;
          }
        }
        break;
      }
      case "launch": {
        const app = apps.find((a) => a.id === command.app);
        if (app !== undefined) {
          foreground = open(app);
        }
        break;
      }
      case "pin":
        if (!pins.includes(command.app)) {
          pins.splice(command.index ?? pins.length, 0, command.app);
        }
        break;
      case "unpin":
        pins = pins.filter((id) => id !== command.app);
        break;
      case "movePin": {
        const from = pins.indexOf(command.app);
        if (from !== -1) {
          pins.splice(from, 1);
          pins.splice(command.index, 0, command.app);
        }
        break;
      }
    }
    // Rust reports changes after the system's events settle.
    setTimeout(() => emit(), 80);
  };

  window.addEventListener("keydown", (event) => {
    if (event.key === "w") {
      const app = apps[Math.floor(Math.random() * apps.length)];
      if (app !== undefined) {
        foreground = open(app);
        emit();
      }
    } else if (event.key === "a") {
      const chat = apps.find((app) => app.id === "demo:chat");
      const window = chat?.windows[0];
      if (chat !== undefined && window !== undefined && foreground !== window.id) {
        attention.add(window.id);
        emit(chat.id);
      }
    }
  });

  setTimeout(() => emit(), 0);

  const loadIcon = (id: string): Promise<string | null> => {
    const app = apps.find((a) => a.id === id);
    // Icons arrive a moment later, like the first time in Rust.
    return new Promise((resolve) => {
      setTimeout(() => resolve(app === undefined ? null : demoIcon(app)), 150);
    });
  };

  const installed: InstalledApp[] = [
    ...APPS.map(({ id, name }) => ({ id, name })),
    ...MORE_INSTALLED.map((name) => ({ id: `demo:installed:${name.toLowerCase()}`, name })),
  ].sort((a, b) => a.name.localeCompare(b.name));
  // Reading the real list takes a moment; so does this.
  const loadInstalled = (): Promise<InstalledApp[]> =>
    new Promise((resolve) => setTimeout(() => resolve(installed), 120));

  const endApp = (id: string): Promise<void> => {
    if (id === "demo:editor") {
      return Promise.reject(new Error("windows did not let the app be ended"));
    }
    const app = apps.find((a) => a.id === id);
    for (const { id: window } of [...(app?.windows ?? [])]) {
      onCommand({ type: "close", window });
    }
    return Promise.resolve();
  };

  return { onCommand, endApp, loadIcon, loadInstalled };
}
