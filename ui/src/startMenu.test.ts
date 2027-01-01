import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Dropdown } from "./dropdown";
import { StartMenu } from "./startMenu";
import type { SystemCalls } from "./system";

/** As much of an element as the menu uses. */
class FakeElement {
  className = "";
  textContent = "";
  innerHTML = "";
  readonly children: FakeElement[] = [];
  readonly dataset: Record<string, string> = {};
  private readonly classes = new Set<string>();
  private readonly listeners = new Map<string, () => void>();
  readonly classList = {
    contains: (name: string): boolean => this.classes.has(name),
    add: (name: string): void => void this.classes.add(name),
    remove: (name: string): void => void this.classes.delete(name),
  };

  append(child: FakeElement): void {
    this.children.push(child);
  }

  addEventListener(type: string, listener: () => void): void {
    this.listeners.set(type, listener);
  }

  click(): void {
    this.listeners.get("click")?.();
  }

  setAttribute(): void {}
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal("document", { createElement: () => new FakeElement() });
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("StartMenu", () => {
  /** Opens the menu, and finds the power button that says `name`. */
  function openMenu(name: string) {
    const el = new FakeElement();
    const close = vi.fn();
    const power = vi.fn(async () => {});
    const dropdown = {
      key: null,
      open: (_key: string, _anchor: unknown, _signature: string, fill: (el: unknown) => void) => fill(el),
      close,
    };
    new StartMenu(
      new FakeElement() as unknown as HTMLElement,
      dropdown as unknown as Dropdown,
      { power } as unknown as SystemCalls,
    ).open();
    const buttons = el.children.find((child) => child.className === "power")?.children ?? [];
    const button = buttons.find((child) => child.children[0]?.textContent === name);
    if (button === undefined) {
      throw new Error(`no ${name} button`);
    }
    return { button, power, close, label: () => button.children[0]?.textContent };
  }

  it("shuts down on a second click, but not on a double click", () => {
    const { button, power, close, label } = openMenu("Shut down");
    button.click();
    expect(label()).toBe("Sure?");
    vi.advanceTimersByTime(150);
    button.click();
    expect(power).not.toHaveBeenCalled();
    expect(label()).toBe("Sure?");
    vi.advanceTimersByTime(500);
    button.click();
    expect(power.mock.calls).toEqual([["shutDown"]]);
    expect(close).toHaveBeenCalledTimes(1);
  });

  it("forgets the first click after a moment", () => {
    const { button, power, label } = openMenu("Restart");
    button.click();
    vi.advanceTimersByTime(3000);
    expect(label()).toBe("Restart");
    button.click();
    expect(power).not.toHaveBeenCalled();
  });

  it("locks at once", () => {
    const { button, power } = openMenu("Lock");
    button.click();
    expect(power.mock.calls).toEqual([["lock"]]);
  });
});
