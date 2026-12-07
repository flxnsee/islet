import { describe, expect, it, vi } from "vitest";
import {
  type AppWindow,
  IconCache,
  NO_APPS,
  type RunningApp,
  anyAttention,
  appTooltip,
  applyAppsPayload,
  attentionWindow,
  clampWindow,
  placeholderHue,
  placeholderLetter,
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
  };
}

describe("applyAppsPayload", () => {
  it("ignores payloads older than what is known", () => {
    const apps = [app("Editor", [win(1)])];
    const first = applyAppsPayload(NO_APPS, { revision: 2, apps, attention: null });
    expect(first.revision).toBe(2);
    expect(first.apps).toBe(apps);
    // The initial `apps_state` reply arriving after a newer event.
    expect(applyAppsPayload(first, { revision: 1, apps: [], attention: null })).toBe(first);
    expect(applyAppsPayload(first, { revision: 2, apps: [], attention: null })).toBe(first);
  });

  it("starts from revision zero", () => {
    expect(applyAppsPayload(NO_APPS, { revision: 0, apps: [], attention: null }).revision).toBe(0);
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
    cache.request("a", () => loaded.push("again"));
    expect(cache.get("a")).toBeUndefined();
    await done;
    expect(cache.get("a")).toBe("data:a");
    cache.request("a", () => loaded.push("again"));
    expect(load).toHaveBeenCalledTimes(1);
    expect(loaded).toEqual(["a"]);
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
});
