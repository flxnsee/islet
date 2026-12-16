import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { IconCache } from "./apps";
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
    this.listeners.get(type)?.({ preventDefault: () => {}, ...event });
  }

  setAttribute(): void {}
  removeAttribute(): void {}
  scrollIntoView(): void {}
  focus(): void {}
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
  vi.stubGlobal("window", { addEventListener: () => {} });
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
    let finish!: (value: { pins: string[]; used: string[] }) => void;
    const view = new LauncherView(new FakeElement() as unknown as HTMLElement, {
      dropdown: dropdown as unknown as Dropdown,
      icons: new IconCache(async () => null),
      loadApps: async () => ["one", "two", "three"].map((id) => ({ id, name: id })),
      loadMemory: () => new Promise((resolve) => { finish = resolve; }),
      remember: async () => ({ pins: [], used: [] }),
      onLaunch: (id) => launched.push(id),
      onFocus: async () => {},
      onMenu: () => {},
    });
    view.toggle();
    await new Promise((resolve) => setTimeout(resolve));
    const input = dropdown.el.children[0].children[0];
    input.fire("keydown", { key: "ArrowDown" });
    finish({ pins: [], used: ["three"] });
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
      loadMemory: async () => ({ pins: [], used: [] }),
      remember: async () => ({ pins: [], used: [] }),
      onLaunch: (app) => launched.push(app),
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
      loadMemory: async () => ({ pins: [], used: [] }),
      remember: async () => ({ pins: [], used: [] }),
      onLaunch: (app) => launched.push(app),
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
      loadMemory: async () => ({ pins: ["Calendar", "Gone"], used: ["Mail", "Gone", "Browser"] }),
      remember: async (command) => {
        remembered.push(`${command.type} ${command.app}`);
        return { pins: ["Calendar"], used: ["Mail", "Browser"] };
      },
      onLaunch: (app) => launched.push(app),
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
    expect(tiles.map((tile) => tile.dataset.app)).toEqual(["Calendar"]);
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
