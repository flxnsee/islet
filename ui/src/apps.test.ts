import { describe, expect, it, vi } from "vitest";
import {
  type AppWindow,
  ICON_RETRY,
  IconCache,
  NO_APPS,
  type PinnedApp,
  type RunningApp,
  type TaskbarItem,
  anyAttention,
  appTooltip,
  applyAppsPayload,
  attentionWindow,
  clampWindow,
  dropCommand,
  endQuestion,
  findItem,
  itemTooltip,
  placeholderHue,
  placeholderLetter,
  taskbarItems,
  windowSubtitle,
  windowTitle,
} from "./apps";

function win(id: number, title = "", extra: Partial<AppWindow> = {}): AppWindow {
  return { id, title, minimized: false, active: false, attention: false, ...extra };
}

function app(name: string, windows: AppWindow[]): RunningApp {
  return {
    id: `path:c:\\${name.toLowerCase()}.exe`,
    name,
    active: windows.some((w) => w.active),
    attention: windows.some((w) => w.attention),
    windows,
    canEnd: true,
    alsoEnds: [],
  };
}

describe("applyAppsPayload", () => {
  it("ignores payloads older than what is known", () => {
    const apps = [app("Editor", [win(1)])];
    const first = applyAppsPayload(NO_APPS, { revision: 2, apps, pins: [], attention: null });
    expect(first.revision).toBe(2);
    expect(first.apps).toBe(apps);
    // The initial `apps_state` reply arriving after a newer event.
    expect(applyAppsPayload(first, { revision: 1, apps: [], pins: [], attention: null })).toBe(first);
    expect(applyAppsPayload(first, { revision: 2, apps: [], pins: [], attention: null })).toBe(first);
  });

  it("starts from revision zero", () => {
    expect(applyAppsPayload(NO_APPS, { revision: 0, apps: [], pins: [], attention: null }).revision).toBe(0);
  });
});

describe("attention", () => {
  it("finds the window asking for attention", () => {
    const chat = app("Chat", [win(1), win(2, "", { attention: true })]);
    expect(attentionWindow(chat)?.id).toBe(2);
    expect(attentionWindow(app("Quiet", [win(5), win(6)]))?.id).toBe(5);
    expect(anyAttention([chat])).toBe(true);
    expect(anyAttention([app("Quiet", [win(5)])])).toBe(false);
  });
});

describe("labels", () => {
  it("adds a single window's title to the tooltip when it says more", () => {
    expect(appTooltip(app("Editor", [win(1, "notes.txt")]))).toBe("Editor · notes.txt");
    expect(appTooltip(app("Calculator", [win(1, "Calculator")]))).toBe("Calculator");
    expect(appTooltip(app("Blank", [win(1, "  ")]))).toBe("Blank");
    expect(appTooltip(app("Browser", [win(1, "a"), win(2, "b")]))).toBe("Browser · 2 windows");
  });

  it("titles untitled windows after their app", () => {
    const editor = app("Editor", [win(1, ""), win(2, "todo.md", { minimized: true })]);
    expect(windowTitle(editor, editor.windows[0] as AppWindow)).toBe("Editor");
    expect(windowTitle(editor, editor.windows[1] as AppWindow)).toBe("todo.md");
    expect(windowSubtitle(editor, 0)).toBe("Editor · 1 of 2");
    expect(windowSubtitle(editor, 1)).toBe("Editor · 2 of 2 · Minimized");
    expect(windowSubtitle(app("Solo", [win(1)]), 0)).toBe("Solo");
  });

  it("keeps the window index in range", () => {
    const editor = app("Editor", [win(1), win(2)]);
    expect(clampWindow(editor, 5)).toBe(1);
    expect(clampWindow(editor, -1)).toBe(0);
  });

  it("gives apps without icons a stable letter and hue", () => {
    expect(placeholderLetter("notepad")).toBe("N");
    expect(placeholderLetter("  ")).toBe("?");
    const hue = placeholderHue("path:c:\\a.exe");
    expect(hue).toBe(placeholderHue("path:c:\\a.exe"));
    expect(hue).toBeGreaterThanOrEqual(0);
    expect(hue).toBeLessThan(360);
  });
});

describe("IconCache", () => {
  it("loads each icon once and reports when it arrives", async () => {
    const load = vi.fn(async (id: string) => (id === "a" ? "data:a" : null));
    const cache = new IconCache(load);
    const loaded: string[] = [];
    const done = new Promise<void>((resolve) => {
      cache.request("a", (id) => {
        loaded.push(id);
        resolve();
      });
    });
      cache.request("a", () => loaded.push("launcher"));
    expect(cache.get("a")).toBeUndefined();
    await done;
    expect(cache.get("a")).toBe("data:a");
    cache.request("a", () => loaded.push("again"));
    expect(load).toHaveBeenCalledTimes(1);
    expect(loaded).toEqual(["a", "launcher"]);
  });

  it("skips stale queued and late icons while keeping shared ones until both views let go", async () => {
    const load = vi.fn(async (id: string) => `data:${id}`);
    const cache = new IconCache(load);
    const loaded = vi.fn();
    cache.setVisible("taskbar", ["a"]);
    cache.setVisible("launcher", ["a", "b", "c", "d"]);
    for (const id of ["a", "b", "c", "d"]) cache.request(id, loaded);
    expect(load).toHaveBeenCalledTimes(2);
    cache.setVisible("launcher", ["d"]);
    await new Promise((resolve) => setTimeout(resolve));
    expect(load.mock.calls.flat()).toEqual(["a", "b", "d"]);
    expect(loaded.mock.calls.flat()).toEqual(["a", "d"]);
    expect(cache.get("b")).toBeUndefined();
    cache.setVisible("launcher", []);
    expect(cache.get("d")).toBeUndefined();
    expect(cache.get("a")).toBe("data:a");
    cache.setVisible("taskbar", []);
    expect(cache.get("a")).toBeUndefined();
  });

  it("remembers apps without an icon, also after errors", async () => {
    const cache = new IconCache(async () => {
      throw new Error("no watcher");
    });
    const spy = vi.spyOn(console, "error").mockImplementation(() => {});
    await new Promise<void>((resolve) => cache.request("b", () => resolve()));
    expect(cache.get("b")).toBeNull();
    spy.mockRestore();
  });

  it("asks again for a missing icon, but only after a while", async () => {
    vi.useFakeTimers();
    const load = vi.fn<(app: string) => Promise<string | null>>(async () => null);
    const cache = new IconCache(load);
    const onLoad = vi.fn();
    const request = async (): Promise<void> => {
      cache.request("a", onLoad);
      await vi.advanceTimersByTimeAsync(0);
    };
    await request();
    await request();
    expect(load).toHaveBeenCalledTimes(1);
    expect(onLoad).toHaveBeenCalledTimes(1);

    // Still none: nothing to draw again.
    vi.advanceTimersByTime(ICON_RETRY);
    await request();
    await request();
    expect(load).toHaveBeenCalledTimes(2);
    expect(onLoad).toHaveBeenCalledTimes(1);

    load.mockResolvedValue("data:a");
    vi.advanceTimersByTime(ICON_RETRY);
    await request();
    expect(cache.get("a")).toBe("data:a");
    expect(onLoad).toHaveBeenCalledTimes(2);
    vi.advanceTimersByTime(ICON_RETRY);
    await request();
    expect(load).toHaveBeenCalledTimes(3);
    vi.useRealTimers();
  });
});

function pin(name: string): PinnedApp {
  return { id: `path:c:\\${name.toLowerCase()}.exe`, name };
}

describe("taskbarItems", () => {
  it("puts pins first in their order, then running apps that are not pinned", () => {
    const editor = app("Editor", [win(1)]);
    const browser = app("Browser", [win(2)]);
    const chat = app("Chat", [win(3)]);
    const items = taskbarItems([pin("Mail"), pin("Browser")], [editor, browser, chat]);
    expect(items.map((i) => [i.name, i.pinned, i.app?.windows.length ?? 0])).toEqual([
      ["Mail", true, 0],
      ["Browser", true, 1],
      ["Editor", false, 1],
      ["Chat", false, 1],
    ]);
    expect(findItem(items, browser.id)?.app).toBe(browser);
    expect(findItem(items, "path:c:\\nope.exe")).toBeUndefined();
  });

  it("names a running pin after its app and an idle one after the pin", () => {
    const items = taskbarItems(
      [{ id: "path:c:\\code.exe", name: "Old name" }, pin("Mail")],
      [{ ...app("Code", [win(1, "main.rs")]), name: "New name" }],
    );
    expect(items.map((i) => i.name)).toEqual(["New name", "Mail"]);
    expect(itemTooltip(items[0] as TaskbarItem)).toBe("New name · main.rs");
    expect(itemTooltip(items[1] as TaskbarItem)).toBe("Mail");
  });
});

describe("dropCommand", () => {
  // Pinned A, B, C; running D, E not pinned.
  const items = taskbarItems(
    [pin("A"), pin("B"), pin("C")],
    [app("B", [win(1)]), app("D", [win(2)]), app("E", [win(3)])],
  );
  const id = (name: string) => pin(name).id;

  it("moves pins among the pins only", () => {
    expect(dropCommand(items, id("A"), 2)).toEqual({ type: "movePin", app: id("A"), index: 2 });
    expect(dropCommand(items, id("C"), 0)).toEqual({ type: "movePin", app: id("C"), index: 0 });
    expect(dropCommand(items, id("A"), 4)).toEqual({ type: "movePin", app: id("A"), index: 2 });
    expect(dropCommand(items, id("B"), 1)).toBeNull();
    expect(dropCommand(items, id("C"), 4)).toBeNull();
  });

  it("pins a running app dropped among or right after the pins", () => {
    expect(dropCommand(items, id("D"), 1)).toEqual({ type: "pin", app: id("D"), index: 1 });
    expect(dropCommand(items, id("E"), 3)).toEqual({ type: "pin", app: id("E"), index: 3 });
    expect(dropCommand(items, id("E"), 0)).toEqual({ type: "pin", app: id("E"), index: 0 });
  });

  it("leaves running apps that are not pinned in their order", () => {
    expect(dropCommand(items, id("D"), 3)).toBeNull();
    expect(dropCommand(items, id("D"), 4)).toBeNull();
    expect(dropCommand(items, id("E"), 4)).toBeNull();
    expect(dropCommand(items, "path:c:\\nope.exe", 0)).toBeNull();
  });
});

describe("endQuestion", () => {
  it("says what ending an app costs", () => {
    const browser = app("Browser", [win(1)]);
    expect(endQuestion(browser)).toBe("Sure? Unsaved work is lost");
    expect(endQuestion({ ...browser, alsoEnds: ["Mail"] })).toBe("Sure? Also ends Mail");
    expect(endQuestion({ ...browser, alsoEnds: ["Mail", "Maps"] })).toBe("Sure? Also ends 2 other apps");
  });
});
