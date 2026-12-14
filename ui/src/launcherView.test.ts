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
  children: FakeElement[] = [];
  readonly dataset: Record<string, string> = {};
  private readonly classes = new Set<string>();
  private readonly listeners = new Map<string, Listener>();
  readonly classList = {
    contains: (name: string): boolean => this.classes.has(name),
    toggle: (name: string, on: boolean): void => {
      if (on) {
        this.classes.add(name);
      } else {
        this.classes.delete(name);
      }
    },
  };

  append(child: FakeElement): void {
    this.children.push(child);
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

beforeEach(() => {
  vi.stubGlobal("document", { createElement: () => new FakeElement(), hasFocus: () => true });
  vi.stubGlobal("window", { addEventListener: () => {} });
  vi.stubGlobal(
    "IntersectionObserver",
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
  it("starts from the first app every time it opens", async () => {
    const { LauncherView } = await import("./launcherView");
    const dropdown = new FakeDropdown();
    const launched: string[] = [];
    const view = new LauncherView(new FakeElement() as unknown as HTMLElement, {
      dropdown: dropdown as unknown as Dropdown,
      icons: new IconCache(async () => null),
      loadApps: async () => ["Browser", "Calendar", "Mail"].map((name) => ({ id: name, name })),
      onLaunch: (app) => launched.push(app),
      onFocus: async () => {},
      onMenu: () => {},
    });
    const settle = (): Promise<void> => new Promise((resolve) => setTimeout(resolve));
    const press = (key: string): void => dropdown.el.children[0]?.children[0]?.fire("keydown", { key });
    const selected = (): string[] =>
      (dropdown.el.children[1]?.children ?? [])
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
});
