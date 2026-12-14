import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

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

  getBoundingClientRect(): { left: number; width: number; top: number; bottom: number } {
    const top = this.offsetTop + (this.offsetParent?.offsetTop ?? 0) + this.shift;
    return { left: this.offsetLeft, width: this.offsetWidth, top, bottom: top + this.offsetHeight };
  }
}

const html = (el: FakeElement): HTMLElement => el as unknown as HTMLElement;

beforeEach(() => {
  vi.stubGlobal("HTMLElement", FakeElement);
  vi.stubGlobal("document", { addEventListener: () => {} });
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
  it("opens below the line", async () => {
    expect(await openedAt(0)).toBe("62px");
  });

  it("opens where the line will be while it is tucked away", async () => {
    expect(await openedAt(-51)).toBe("62px");
  });
});
