import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { edgeShape } from "./hitArea";
import type { Dropdown, DropdownOptions } from "./dropdown";

/** As much of an element as the dropdown looks at. */
class FakeElement {
  offsetParent: FakeElement | null = null;
  offsetLeft = 0;
  offsetTop = 0;
  offsetWidth = 0;
  offsetHeight = 0;
  /** How far a transform moves the element down on screen. */
  shift = 0;
  readonly style: Record<string, string> = {};
  readonly children: FakeElement[] = [];
  readonly classList = { add: (): void => {}, remove: (): void => {} };

  constructor(box: Partial<FakeElement> = {}) {
    Object.assign(this, box);
  }

  replaceChildren(): void {}

  contains(other: unknown): boolean {
    return other === this;
  }

  getBoundingClientRect(): { left: number; width: number; top: number; bottom: number } {
    const top = this.offsetTop + (this.offsetParent?.offsetTop ?? 0) + this.shift;
    return { left: this.offsetLeft, width: this.offsetWidth, top, bottom: top + this.offsetHeight };
  }
}

type Listener = (event: unknown) => void;

/** What listens to the whole page, by event. */
const listeners = new Map<string, Listener>();

const html = (el: FakeElement): HTMLElement => el as unknown as HTMLElement;

beforeEach(() => {
  vi.useFakeTimers();
  listeners.clear();
  vi.stubGlobal("HTMLElement", FakeElement);
  vi.stubGlobal("Node", FakeElement);
  vi.stubGlobal("document", {
    documentElement: { dataset: {} },
    addEventListener: (type: string, listener: Listener) => listeners.set(type, listener),
  });
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe(): void {}
    },
  );
  vi.stubGlobal("matchMedia", () => ({ matches: true }));
  vi.stubGlobal("CSS", { supports: () => false });
  vi.stubGlobal("innerWidth", 1200);
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

/** Opens a dropdown under a line that is moved by `shift`. Returns its top. */
async function openedAt(shift: number): Promise<string | undefined> {
  const { Dropdown } = await import("./dropdown");
  const host = new FakeElement({ offsetTop: 10 });
  const line = new FakeElement({ offsetParent: host, offsetHeight: 44, offsetWidth: 600, shift });
  const anchor = new FakeElement({ offsetParent: line, offsetLeft: 300, offsetWidth: 30, shift });
  const el = new FakeElement({ offsetWidth: 240 });
  new Dropdown(html(el), html(line), () => {}).open("launcher", html(anchor), "", () => {});
  return el.style.top;
}

describe("Dropdown", () => {
  it("reports a full panel before the compact surface grows", () => {
    const panel = { x: 100, y: -518, width: 300, height: 578, radius: 20 };
    const compact = edgeShape(panel, true, 112);
    expect(compact.y).toBe(52);
    expect(edgeShape({ ...panel, y: 10 }, true, 640)).toEqual(compact);
    expect(edgeShape(panel, false, 640)).toEqual(panel);
  });

  it("opens upward at the same inset before and after the native window grows", async () => {
    const { Dropdown } = await import("./dropdown");
    document.documentElement.dataset.edge = "bottom";
    for (const height of [112, 640]) {
      vi.stubGlobal("innerHeight", height);
      const line = new FakeElement({ offsetTop: height - 54, offsetHeight: 44, shift: 51 });
      const el = new FakeElement({ offsetWidth: 240 });
      new Dropdown(html(el), html(line), () => {}).open("launcher", html(line), "", () => {});
      expect(el.style.top).toBe("auto");
      expect(el.style.bottom).toBe("62px");
      expect(el.style.transformOrigin).toContain("100%");
    }
  });

  it("opens below the line", async () => {
    expect(await openedAt(0)).toBe("62px");
  });

  it("opens where the line will be while it is tucked away", async () => {
    expect(await openedAt(-51)).toBe("62px");
  });

  it("follows its item when the line shrinks back", async () => {
    const { Dropdown } = await import("./dropdown");
    const host = new FakeElement({ offsetTop: 10 });
    const line = new FakeElement({ offsetParent: host, offsetHeight: 44, offsetWidth: 600 });
    const anchor = new FakeElement({ offsetParent: line, offsetLeft: 300, offsetWidth: 40 });
    Object.assign(anchor, { isConnected: true });
    const el = new FakeElement({ offsetWidth: 240 });
    const dropdown = new Dropdown(html(el), html(line), () => {});
    dropdown.open("lyrics", html(anchor), "", () => {});
    expect(el.style.left).toBe("200px");

    anchor.offsetLeft = 400;
    dropdown.follow();
    expect(el.style.left).toBe("300px");

    // Once its item is gone, it stays where it was.
    Object.assign(anchor, { isConnected: false });
    anchor.offsetLeft = 0;
    dropdown.follow();
    expect(el.style.left).toBe("300px");
  });
});

describe("a dropdown that opens once the pointer is elsewhere", () => {
  const make = async (): Promise<Dropdown> => {
    const { Dropdown } = await import("./dropdown");
    return new Dropdown(html(new FakeElement()), html(new FakeElement()), () => {});
  };
  const open = (dropdown: Dropdown, options?: DropdownOptions): void =>
    dropdown.open("app:mail", html(new FakeElement()), "", () => {}, options);
  const leave = (pointerType = "mouse"): void =>
    listeners.get("pointerout")?.({ relatedTarget: null, pointerType });
  const enter = (): void => listeners.get("pointerover")?.({ target: new FakeElement() });

  it("closes after a moment", async () => {
    const dropdown = await make();
    leave();
    open(dropdown);
    expect(dropdown.key).toBe("app:mail");
    vi.advanceTimersByTime(2000);
    expect(dropdown.key).toBeNull();
  });

  it("stays if the pointer comes back", async () => {
    const dropdown = await make();
    leave();
    open(dropdown);
    vi.advanceTimersByTime(300);
    enter();
    vi.advanceTimersByTime(2000);
    expect(dropdown.key).toBe("app:mail");
  });

  it("stays if the pointer never left, or it is typed into", async () => {
    const dropdown = await make();
    leave();
    enter();
    open(dropdown);
    vi.advanceTimersByTime(2000);
    expect(dropdown.key).toBe("app:mail");

    leave();
    open(dropdown, { stayOnLeave: true });
    vi.advanceTimersByTime(2000);
    expect(dropdown.key).toBe("app:mail");
  });

  it("stays after a tap, since a lifted finger is not elsewhere", async () => {
    const dropdown = await make();
    leave("touch");
    open(dropdown);
    vi.advanceTimersByTime(2000);
    expect(dropdown.key).toBe("app:mail");
  });
});

it("invalidates deferred menus on a new request, open or dismissal", async () => {
  const { Dropdown } = await import("./dropdown");
  const el = html(new FakeElement());
  const dropdown = new Dropdown(el, el, () => {});
  const files = dropdown.deferOpen();
  const languages = dropdown.deferOpen();
  expect(files()).toBe(false);
  expect(languages()).toBe(true);
  dropdown.open("clock", el, "", () => {});
  expect(languages()).toBe(false);
  dropdown.close();
  const next = dropdown.deferOpen();
  dropdown.close();
  expect(next()).toBe(false);
});
