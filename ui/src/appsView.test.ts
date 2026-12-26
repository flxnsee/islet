import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { type AppsCommand, IconCache, type RunningApp } from "./apps";
import type { Dropdown } from "./dropdown";
import type { Keyed } from "./motion";

type Listener = (event: unknown) => void;

/** As much of an element as the app row uses. */
class FakeElement {
  className = "";
  textContent = "";
  innerHTML = "";
  offsetLeft = 0;
  offsetWidth = 34;
  children: FakeElement[] = [];
  readonly dataset: Record<string, string> = {};
  readonly style = { setProperty: (): void => {} };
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
    add: (name: string): void => this.classList.toggle(name, true),
    remove: (name: string): void => this.classList.toggle(name, false),
  };

  append(child: FakeElement): void {
    this.children.push(child);
  }

  replaceChildren(): void {
    this.children = [];
  }

  querySelector(selector: string): FakeElement | null {
    return this.children.find((child) => `.${child.className}` === selector) ?? null;
  }

  /** The row only asks for its icons. */
  querySelectorAll(): FakeElement[] {
    return this.children.filter((child) => child.className === "app");
  }

  addEventListener(type: string, listener: Listener): void {
    this.listeners.set(type, listener);
  }

  fire(type: string, event: object = {}): void {
    this.listeners.get(type)?.({ button: 0, pointerId: 1, clientX: 0, ...event });
  }

  setAttribute(): void {}
  setPointerCapture(): void {}
  releasePointerCapture(): void {}

  hasPointerCapture(): boolean {
    return false;
  }
}

// Shows the items without moving anything.
vi.mock("./motion", () => ({
  animate: () => null,
  kick: () => {},
  onMotionFrame: () => {},
  reducedMotion: () => true,
  reconcile: (row: FakeElement, items: readonly Keyed[]) => {
    row.children = items.map((item) => {
      const el =
        row.children.find((child) => child.dataset.key === item.key) ??
        (item.make() as unknown as FakeElement);
      el.dataset.key = item.key;
      item.update?.(el as unknown as HTMLElement);
      return el;
    });
  },
}));

beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal("document", { createElement: () => new FakeElement() });
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("AppsView", () => {
  const app = (id: string, attention = false): RunningApp => ({
    id,
    name: id,
    active: false,
    attention,
    windows: [{ id: 1, title: id, minimized: false, active: false, attention }],
    canEnd: true,
    alsoEnds: [],
  });

  it("shows what changed while an icon was pressed", async () => {
    const { AppsView } = await import("./appsView");
    const row = new FakeElement();
    const commands: AppsCommand[] = [];
    const view = new AppsView(row as unknown as HTMLElement, {
      onCommand: (command) => commands.push(command),
      icons: new IconCache(() => new Promise(() => {})),
      dropdown: { key: null, close: () => {} } as unknown as Dropdown,
      onPreviewsChange: () => {},
      loadRecent: async () => [],
      onRecent: () => {},
      onEnd: () => {},
    });
    view.render([app("mail"), app("notes")], []);
    const [mail, notes] = row.querySelectorAll();
    expect(notes?.classList.contains("is-attention")).toBe(false);

    mail?.fire("pointerdown");
    view.render([app("mail"), app("notes", true)], []);
    // The row stays as it is under the pointer, until after the click.
    mail?.fire("pointerup");
    expect(notes?.classList.contains("is-attention")).toBe(false);
    mail?.fire("click", { shiftKey: false });
    expect(commands).toEqual([{ type: "click", app: "mail" }]);

    vi.advanceTimersByTime(0);
    expect(notes?.classList.contains("is-attention")).toBe(true);
  });

  it("marks the attention popup, so the app's name reads in its own direction", async () => {
    const { AppsView } = await import("./appsView");
    const view = new AppsView(new FakeElement() as unknown as HTMLElement, {
      onCommand: () => {},
      icons: new IconCache(() => new Promise(() => {})),
      dropdown: { key: null, close: () => {} } as unknown as Dropdown,
      onPreviewsChange: () => {},
      loadRecent: async () => [],
      onRecent: () => {},
      onEnd: () => {},
    });
    view.render([{ ...app("chat", true), name: "واتساب" }], []);
    expect(view.setAlert("chat")).toBe(true);
    const face = view.alertContent() as unknown as FakeElement | null;
    expect(face?.className).toBe("pop-face attention");
    expect(face?.children.map((child) => child.textContent)).toContain("واتساب");
  });

  describe("End task", () => {
    /** Opens the menu of `target`, and returns it with what it ended. */
    const openMenu = async (target: RunningApp) => {
      const { AppsView } = await import("./appsView");
      const row = new FakeElement();
      const menu = new FakeElement();
      const ended: string[] = [];
      let signature = "";
      const fillMenu = (next: string, fill: (el: HTMLElement) => void): void => {
        signature = next;
        menu.replaceChildren();
        fill(menu as unknown as HTMLElement);
      };
      const dropdown = {
        key: null as string | null,
        close: (): void => {
          dropdown.key = null;
        },
        deferOpen: () => () => true,
        follow: () => {},
        open: (key: string, _: unknown, next: string, fill: (el: HTMLElement) => void): void => {
          dropdown.key = key;
          fillMenu(next, fill);
        },
        refresh: (next: string, fill: (el: HTMLElement) => void): void => {
          if (next !== signature) {
            fillMenu(next, fill);
          }
        },
      };
      const view = new AppsView(row as unknown as HTMLElement, {
        onCommand: () => {},
        icons: new IconCache(() => new Promise(() => {})),
        dropdown: dropdown as unknown as Dropdown,
        onPreviewsChange: () => {},
        loadRecent: async () => [],
        onRecent: () => {},
        onEnd: (app) => ended.push(app.id),
      });
      view.render([target], []);
      const icon = row.querySelectorAll()[0];
      Object.assign(icon ?? {}, { isConnected: true });
      icon?.fire("contextmenu", { preventDefault: () => {} });
      await vi.advanceTimersByTimeAsync(0);
      const button = (): FakeElement | undefined =>
        menu.children.find((child) => child.className === "end-task");
      const label = (): string | undefined => button()?.children[0]?.textContent;
      return { view, dropdown, ended, button, label };
    };

    it("ends the app on a second click, but not on a double click", async () => {
      const { dropdown, ended, button, label } = await openMenu(app("mail"));
      expect(label()).toBe("End task");
      button()?.fire("click");
      expect(label()).toBe("Sure? Unsaved work is lost");
      vi.advanceTimersByTime(150);
      button()?.fire("click");
      expect(ended).toEqual([]);
      vi.advanceTimersByTime(500);
      button()?.fire("click");
      expect(ended).toEqual(["mail"]);
      expect(dropdown.key).toBeNull();
    });

    it("forgets the first click after a moment", async () => {
      const { ended, button, label } = await openMenu(app("mail"));
      button()?.fire("click");
      vi.advanceTimersByTime(3000);
      expect(label()).toBe("End task");
      button()?.fire("click");
      expect(ended).toEqual([]);
    });

    it("still asks when the app's title changes in between", async () => {
      const { view, ended, button, label } = await openMenu(app("mail"));
      button()?.fire("click");
      const window = { id: 1, title: "new title", minimized: false, active: false, attention: false };
      view.render([{ ...app("mail"), windows: [window] }], []);
      expect(label()).toBe("Sure? Unsaved work is lost");
      vi.advanceTimersByTime(500);
      button()?.fire("click");
      expect(ended).toEqual(["mail"]);
    });

    it("is left out for an app that must keep running", async () => {
      const { button } = await openMenu({ ...app("explorer"), canEnd: false });
      expect(button()).toBeUndefined();
    });
  });
});
