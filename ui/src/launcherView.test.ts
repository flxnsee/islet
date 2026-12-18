import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { IconCache } from "./apps";
import type { LauncherMemoryCommand } from "./launcher";
import type { Dropdown, DropdownOptions } from "./dropdown";

type Listener = (event: unknown) => void;

/** As much of an element as the launcher uses. */
class FakeElement {
  className = "";
  textContent = "";
  innerHTML = "";
  value = "";
  scrollTop = 0;
  hidden = false;
  clientHeight = 340;
  readonly style = { setProperty: () => {} };
  parent: FakeElement | null = null;
  children: FakeElement[] = [];
  readonly dataset: Record<string, string> = {};
  private readonly classes = new Set<string>();
  private readonly listeners = new Map<string, Listener>();
  readonly classList = {
    contains: (name: string): boolean => this.classes.has(name),
    add: (name: string): void => this.classList.toggle(name, true),
    remove: (name: string): void => this.classList.toggle(name, false),
    toggle: (name: string, on: boolean): void => {
      if (on) {
        this.classes.add(name);
      } else {
        this.classes.delete(name);
      }
    },
  };

  get parentElement() { return this.parent; }

  append(child: FakeElement): void {
    child.parent = this;
    this.children.push(child);
  }

  remove(): void {
    if (this.parent !== null) {
      this.parent.children = this.parent.children.filter((child) => child !== this);
    }
  }

  querySelector(selector: string): FakeElement | null {
    return this.children.find((child) => `.${child.className}` === selector) ?? null;
  }

  replaceChildren(): void {
    this.children = [];
  }

  /** The launcher only asks for its rows. */
  querySelectorAll(): FakeElement[] {
    return this.children.filter((child) => child.className === "li");
  }

  addEventListener(type: string, listener: Listener): void {
    this.listeners.set(type, listener);
  }

  fire(type: string, event: object = {}): void {
    this.listeners.get(type)?.({ type, preventDefault: () => {}, stopPropagation: () => {}, ...event });
  }

  setAttribute(): void {}
  removeAttribute(): void {}
  scrollIntoView(): void {}
  focused = false;
  focus(): void { this.focused = true; }
  captured: number | null = null;
  setPointerCapture(id: number): void { this.captured = id; }
  getBoundingClientRect(): object { return { left: 0, top: 0, right: 60, bottom: 60 }; }
}

/** A dropdown that only keeps what it was opened with. */
class FakeDropdown {
  key: string | null = null;
  el = new FakeElement();
  private options: DropdownOptions = {};

  open(
    key: string,
    _anchor: unknown,
    _signature: string,
    fill: (el: HTMLElement) => void,
    options: DropdownOptions,
  ): void {
    this.key = key;
    this.el = new FakeElement();
    this.options = options;
    fill(this.el as unknown as HTMLElement);
  }

  close(): void {
    this.key = null;
    this.options.onClose?.();
  }
}

/** The list of results in the open launcher. */
function results(dropdown: FakeDropdown): FakeElement {
  const list = dropdown.el.children.find((child) => child.className === "results");
  if (list === undefined) {
    throw new Error("the launcher has no results");
  }
  return list;
}

beforeEach(() => {
  vi.stubGlobal("document", { createElement: () => new FakeElement(), hasFocus: () => true });
  vi.stubGlobal("window", new EventTarget());
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe(): void {}
      disconnect(): void {}
    },
  );
  vi.stubGlobal("matchMedia", () => ({ matches: true }));
  vi.stubGlobal("CSS", { supports: () => false });
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("LauncherView", () => {
  it("keeps the chosen app when late history inserts a section above it", async () => {
    const { LauncherView } = await import("./launcherView");
    const dropdown = new FakeDropdown();
    const launched: string[] = [];
    let initial = true;
    let finish!: (value: { pins: string[]; hidden: string[]; used: string[] }) => void;
    const view = new LauncherView(new FakeElement() as unknown as HTMLElement, {
      dropdown: dropdown as unknown as Dropdown,
      icons: new IconCache(async () => null),
      loadApps: async () => ["one", "two", "three"].map((id) => ({ id, name: id })),
      loadMemory: async () => {
        if (initial) return { pins: [], hidden: [], used: [] };
        return new Promise((resolve) => { finish = resolve; });
      },
      remember: async () => ({ pins: [], hidden: [], used: [] }),
      onLaunch: async (id) => { launched.push(id); },
      onFocus: async () => {},
      onMenu: () => {},
    });
    view.toggle();
    await settle();
    initial = false;
    view.toggle();
    view.toggle();
    await new Promise((resolve) => setTimeout(resolve));
    const input = dropdown.el.children[0].children[0];
    input.fire("keydown", { key: "ArrowDown" });
    finish({ pins: [], hidden: [], used: ["three"] });
    await new Promise((resolve) => setTimeout(resolve));
    input.fire("keydown", { key: "Enter" });
    expect(launched).toEqual(["two"]);
  });

  it("keeps a small window of rows and supports wrapping across the whole catalogue", async () => {
    const { LauncherView } = await import("./launcherView");
    const dropdown = new FakeDropdown();
    const launched: string[] = [];
    const view = new LauncherView(new FakeElement() as unknown as HTMLElement, {
      dropdown: dropdown as unknown as Dropdown,
      icons: new IconCache(async (id) => `data:${id}`),
      loadApps: async () => Array.from({ length: 1000 }, (_, i) => ({ id: String(i), name: String(i) })),
      loadMemory: async () => ({ pins: [], hidden: [], used: [] }),
      remember: async () => ({ pins: [], hidden: [], used: [] }),
      onLaunch: async (app) => { launched.push(app); },
      onFocus: async () => {},
      onMenu: () => {},
    });
    view.toggle();
    await new Promise((resolve) => setTimeout(resolve));
    const list = results(dropdown);
    const input = dropdown.el.children[0].children[0];
    const rows = (): string[] => list.querySelectorAll().map((row) => row.dataset.app);
    expect(rows()).toHaveLength(13);
    list.scrollTop = 34 * 500;
    list.fire("scroll");
    expect(rows()).toContain("500");
    expect(rows()).not.toContain("10");
    expect(rows()).toHaveLength(17);
    input.fire("keydown", { key: "ArrowUp" });
    expect(rows()).toContain("999");
    input.fire("keydown", { key: "Enter" });
    expect(launched).toEqual(["999"]);
  });

  it("starts from the first app every time it opens", async () => {
    const { LauncherView } = await import("./launcherView");
    const dropdown = new FakeDropdown();
    const launched: string[] = [];
    const view = new LauncherView(new FakeElement() as unknown as HTMLElement, {
      dropdown: dropdown as unknown as Dropdown,
      icons: new IconCache(async () => null),
      loadApps: async () => ["Browser", "Calendar", "Mail"].map((name) => ({ id: name, name })),
      loadMemory: async () => ({ pins: [], hidden: [], used: [] }),
      remember: async () => ({ pins: [], hidden: [], used: [] }),
      onLaunch: async (app) => { launched.push(app); },
      onFocus: async () => {},
      onMenu: () => {},
    });
    const settle = (): Promise<void> => new Promise((resolve) => setTimeout(resolve));
    const press = (key: string): void => dropdown.el.children[0]?.children[0]?.fire("keydown", { key });
    const selected = (): string[] =>
      results(dropdown).children
        .filter((row) => row.classList.contains("is-selected"))
        .map((row) => row.dataset.app ?? "");

    view.toggle();
    await settle();
    expect(selected()).toEqual(["Browser"]);
    press("ArrowDown");
    press("ArrowDown");
    expect(selected()).toEqual(["Mail"]);
    view.toggle();

    view.toggle();
    await settle();
    expect(selected()).toEqual(["Browser"]);
    press("Enter");
    expect(launched).toEqual(["Browser"]);
  });

  it("shows the pins and lists the most used first until you type", async () => {
    const { LauncherView } = await import("./launcherView");
    const dropdown = new FakeDropdown();
    const launched: string[] = [];
    const remembered: string[] = [];
    const view = new LauncherView(new FakeElement() as unknown as HTMLElement, {
      dropdown: dropdown as unknown as Dropdown,
      icons: new IconCache(async () => null),
      loadApps: async () => ["Browser", "Calendar", "Mail"].map((name) => ({ id: name, name })),
      loadMemory: async () => ({ pins: ["Calendar", "Gone"], hidden: [], used: ["Mail", "Gone", "Browser"] }),
      remember: async (command) => {
        if (command.type === "setHidden") throw new Error("unexpected visibility change");
        remembered.push(`${command.type} ${command.app}`);
        return { pins: ["Calendar"], hidden: [], used: ["Mail", "Browser"] };
      },
      onLaunch: async (app) => { launched.push(app); },
      onFocus: async () => {},
      onMenu: () => {},
    });
    const settle = (): Promise<void> => new Promise((resolve) => setTimeout(resolve));
    const lines = (): string[] =>
      results(dropdown).children.flatMap((child) =>
        child.className === "results-head" ? [`# ${child.textContent}`] : (child.dataset.app ?? []),
      );
    const pinned = (): FakeElement | undefined =>
      dropdown.el.children.find((child) => child.className === "pinned");

    view.toggle();
    await settle();
    expect(lines()).toEqual(["# Most used", "# All apps", "Mail", "Browser", "Browser", "Calendar", "Mail"]);
    const tiles = pinned()?.children[1]?.children ?? [];
    expect(tiles.map((tile) => tile.dataset.app)).toEqual(["Calendar", undefined]);
    expect(tiles[1].className).toBe("tile unavailable");
    expect(pinned()?.hidden).toBe(false);

    const input = dropdown.el.children[0].children[0];
    input.value = "b";
    input.fire("input");
    expect(lines()).toEqual(["Browser"]);
    expect(pinned()?.hidden).toBe(true);

    input.fire("keydown", { key: "Enter" });
    await settle();
    expect(launched).toEqual(["Browser"]);
    expect(remembered).toEqual(["launched Browser"]);
  });
});

const settle = () => new Promise<void>((resolve) => setTimeout(resolve));

async function openLauncher(
  pins: string[] = [],
  launch = async () => {},
  beforeSave = async () => {},
  loadApps = async () => ["one", "two"].map((id) => ({ id, name: id })),
) {
  const { LauncherView } = await import("./launcherView");
  let hidden: string[] = [];
  const { applyPins, applyHidden } = await import("./launcher");
  const dropdown = new FakeDropdown();
  const saved: LauncherMemoryCommand[] = [];
  const view = new LauncherView(new FakeElement() as unknown as HTMLElement, {
    dropdown: dropdown as unknown as Dropdown,
    icons: new IconCache(async () => null),
    loadApps,
    loadMemory: async () => ({ pins, hidden, used: [] }),
    remember: async (command) => {
      saved.push(command);
      await beforeSave();
      if (command.type === "setHidden") hidden = applyHidden(hidden, command.apps, command.hidden);
      pins = applyPins(pins, command);
      return { pins, hidden, used: [] };
    },
    onLaunch: launch,
    onFocus: async () => {},
    onMenu: () => {},
  });
  view.toggle();
  await settle();
  const tiles = () => dropdown.el.children[1].children[1]?.children ?? [];
  const pin = (index: number) => results(dropdown).querySelectorAll()[index].querySelector(".x")?.fire("click");
  return { dropdown, input: dropdown.el.children[0].children[0], tiles, pin, saved };
}

it("returns focus to the search field after pinning or unpinning", async () => {
  const { input, tiles, pin } = await openLauncher();
  input.focused = false;
  pin(0);
  expect(input.focused).toBe(true);
  input.focused = false;
  tiles()[0].querySelector(".x")?.fire("click");
  expect(input.focused).toBe(true);
  await settle();
});

it("captures the press before any motion and cancels a lost or released pointer", async () => {
  const { tiles, saved } = await openLauncher(["one", "two"]);
  const tile = tiles()[0];
  const down = { pointerId: 1, button: 0, buttons: 1, clientX: 1, clientY: 5 };
  tile.fire("pointerdown", down);
  expect(tile.captured).toBe(1);
  tile.fire("lostpointercapture", down);
  tile.fire("pointermove", { ...down, clientX: 40 });
  expect(tile.classList.contains("dragging")).toBe(false);
  tile.fire("pointerdown", down);
  tile.fire("pointermove", { ...down, clientX: 40, buttons: 0 });
  expect(tile.classList.contains("dragging")).toBe(false);
  expect(saved).toHaveLength(0);
});

it("lets the user free a pin slot even when all 24 apps are unavailable", async () => {
  const { tiles, pin, saved } = await openLauncher(Array.from({ length: 24 }, (_, i) => "gone" + i));
  expect(tiles()).toHaveLength(24);
  expect(saved).toHaveLength(0);
  tiles()[0].fire("click");
  pin(0);
  await settle();
  expect(tiles()).toHaveLength(24);
  expect(tiles()[0].dataset.app).toBe("one");
  expect(saved[0]).toEqual({ type: "unpin", app: "gone0" });
});

it("does not count an unsuccessful launch", async () => {
  const error = vi.spyOn(console, "error").mockImplementation(() => {});
  try {
    const { input, saved, dropdown } = await openLauncher([], async () => { throw new Error("removed"); });
    input.value = "one";
    input.fire("input");
    input.fire("keydown", { key: "Enter" });
    await settle();
    expect(saved).toHaveLength(0);
    expect(error).toHaveBeenCalledOnce();
    expect(input.value).toBe("one");
    expect(input.focused).toBe(true);
    expect(dropdown.el.querySelector(".launch-error")?.hidden).toBe(false);
    expect(dropdown.key).not.toBeNull();
  } finally {
    error.mockRestore();
  }
});

it("orders pin writes and ignores a late snapshot during a second edit", async () => {
  let finish!: () => void;
  const wait = new Promise<void>((resolve) => { finish = resolve; });
  const { tiles, pin, saved } = await openLauncher([], undefined, () => wait);
  pin(0);
  pin(1);
  await settle();
  expect(saved).toHaveLength(1);
  expect(tiles().map((el) => el.dataset.app)).toEqual(["one", "two"]);
  finish();
  await settle();
  expect(saved).toHaveLength(2);
  expect(tiles().map((el) => el.dataset.app)).toEqual(["one", "two"]);
});

it("can retry a failed catalogue read without reopening the launcher", async () => {
  const error = vi.spyOn(console, "error").mockImplementation(() => {});
  try {
    const load = vi.fn().mockRejectedValueOnce(new Error("offline"))
      .mockResolvedValueOnce([{ id: "one", name: "One" }]);
    const { dropdown } = await openLauncher([], undefined, undefined, load);
    const list = results(dropdown);
    expect(list.querySelector(".empty")?.textContent).toContain("Could not load");
    list.querySelector(".empty")?.querySelector(".retry")?.fire("click");
    await settle();
    expect(list.querySelectorAll()[0]?.dataset.app).toBe("one");
  } finally {
    error.mockRestore();
  }
});

it("closes on Escape outside search, except during composition", async () => {
  const { dropdown } = await openLauncher();
  const escape = (isComposing: boolean) =>
    window.dispatchEvent(Object.assign(new Event("keydown"), { key: "Escape", isComposing }));
  escape(true);
  expect(dropdown.key).not.toBeNull();
  escape(false);
  expect(dropdown.key).toBeNull();
});

it("hides across searches in one batch and restores pins without launching", async () => {
  const launch = vi.fn(async () => {});
  const { dropdown, input, tiles, saved } = await openLauncher(["one"], launch);
  const rows = () => results(dropdown).querySelectorAll();
  const action = (name: string) => dropdown.el.querySelector(".actions")?.querySelector(name)?.fire("click");
  tiles()[0].fire("contextmenu");
  dropdown.el.querySelector(".hide-apps")?.fire("click");
  input.value = "two";
  input.fire("input");
  input.fire("keydown", { key: "Enter" });
  action(".apply-visibility");
  await settle();
  expect(saved).toEqual([{ type: "setHidden", apps: ["one", "two"], hidden: true }]);
  expect(tiles()).toHaveLength(0);
  expect(rows()).toHaveLength(0);
  input.value = "one";
  input.fire("input");
  expect(rows()).toHaveLength(0);
  action(".hidden-apps");
  expect(rows()).toHaveLength(2);
  rows()[0].fire("click");
  action(".apply-visibility");
  await settle();
  expect(tiles()).toHaveLength(1);
  expect(rows().map((row) => row.dataset.app)).toEqual(["one"]);
  expect(launch).not.toHaveBeenCalled();
});

it("cancels a pending selection on Escape", async () => {
  const { dropdown, input, saved } = await openLauncher();
  results(dropdown).querySelectorAll()[1].fire("contextmenu");
  dropdown.el.querySelector(".hide-apps")?.fire("click");
  input.fire("keydown", { key: "Escape" });
  expect(dropdown.el.querySelector(".actions")?.querySelector(".hidden-apps")).toBeTruthy();
  expect(saved).toEqual([]);
});
