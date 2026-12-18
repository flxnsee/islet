import { afterEach, expect, it, vi } from "vitest";
import type { Dropdown, DropdownOptions } from "./dropdown";
import { QuickView } from "./quickView";
import { systemCalls, type WifiNetwork } from "./system";

afterEach(() => vi.unstubAllGlobals());

it("ignores late network results after closing and reopening the panel", async () => {
  const elements: { className: string; click: (event: { stopPropagation(): void }) => void }[] = [];
  function make() {
    const el = {
      className: "",
      dataset: {},
      append() {},
      setAttribute() {},
      classList: { add() {}, toggle() {} },
      click() {},
      addEventListener(type: string, fn: () => void) {
        if (type === "click") this.click = fn;
      },
    };
    elements.push(el);
    return el as unknown as HTMLElement;
  }
  vi.stubGlobal("document", { createElement: make });
  let close: (() => void) | undefined;
  const dropdown = {
    key: null as string | null,
    open(key: string, _: HTMLElement, _sig: string, fill: (el: HTMLElement) => void, options: DropdownOptions) {
      this.close();
      this.key = key;
      close = options.onClose;
      fill(make());
    },
    close() {
      close?.();
      this.key = null;
      close = undefined;
    },
    refresh: vi.fn((_: string, fill: (el: HTMLElement) => void) => fill(make())),
  };
  const pending: ((networks: WifiNetwork[]) => void)[] = [];
  const opener = make();
  const view = new QuickView(opener, dropdown as unknown as Dropdown, {
    ...systemCalls(),
    quickState: async () => ({ wifi: true, bluetooth: null, brightness: null }),
    wifiNetworks: () => new Promise((resolve) => pending.push(resolve)),
  });
  const settle = () => new Promise((resolve) => setTimeout(resolve));
  for (let i = 0; i < 2; i++) {
    view.toggle(opener);
    await settle();
    const more = elements.filter((el) => el.className === "more").at(-1);
    expect(more).toBeDefined();
    more?.click({ stopPropagation() {} });
    if (i === 0) dropdown.close();
  }
  pending[1]([{ name: "Latest", connected: true, bars: 3, secured: true, saved: true }]);
  await settle();
  const latest = dropdown.refresh.mock.lastCall?.[0];
  expect(latest).toContain("Latest");
  pending[0]([]);
  await settle();
  expect(dropdown.refresh.mock.lastCall?.[0]).toBe(latest);
  dropdown.close();
});
