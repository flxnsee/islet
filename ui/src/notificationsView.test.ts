import { describe, expect, it, vi } from "vitest";
import type { Dropdown, DropdownOptions } from "./dropdown";
import { NotificationsView } from "./notificationsView";
import { type NotificationsPayload, systemCalls } from "./system";

function panel() {
  let click!: () => void;
  let marked = false;
  const opener = {
    dataset: {},
    classList: { toggle: (_name: string, value: boolean) => { marked = value; } },
    setAttribute: () => {},
    addEventListener: (_name: string, listener: () => void) => { click = listener; },
  };
  let close: (() => void) | undefined;
  const dropdown = {
    key: null as string | null,
    open(key: string, _anchor: unknown, _sig: string, _fill: unknown, options: DropdownOptions) {
      this.key = key;
      close = options.onClose;
    },
    close() { this.key = null; close?.(); },
    refresh: vi.fn(),
  };
  const replies: ((value: NotificationsPayload) => void)[] = [];
  const calls = {
    ...systemCalls(),
    notifications: () => new Promise<NotificationsPayload>((resolve) => replies.push(resolve)),
  };
  const view = new NotificationsView(
    opener as unknown as HTMLElement, dropdown as unknown as Dropdown, calls, () => {},
  );
  const reply = async (index: number, id: number | null) => {
    replies[index]({ access: "allowed", list: id === null ? [] : [{ id, appName: "Test", title: "", text: "", image: null }] });
    await Promise.resolve();
  };
  return { view, click, marked: () => marked, reply, refreshed: dropdown.refresh };
}

describe("notification indicator", () => {
  it("survives closing before the list arrives, even for a peek while open", async () => {
    const { view, click, marked, reply, refreshed } = panel();
    view.markNew(1);
    click();
    expect(marked()).toBe(true);
    view.markNew(2);
    click();
    await reply(0, 1);
    await reply(1, 2);
    expect(refreshed).not.toHaveBeenCalled();
    expect(marked()).toBe(true);
    click();
    await reply(2, 2);
    expect(refreshed).toHaveBeenCalledOnce();
    expect(marked()).toBe(false);
    click();
  });

  it("clears the dot when an external dismissal empties the inbox", async () => {
    const { view, click, marked, reply } = panel();
    view.markNew(42);
    click();
    await reply(0, null);
    expect(marked()).toBe(false);
    click();
  });

  it("clears an externally removed item after confirming a partial list", async () => {
    const { view, click, marked, reply } = panel();
    view.markNew(2);
    click();
    await reply(0, 1);
    expect(marked()).toBe(true);
    click();
    click();
    await reply(1, 1);
    expect(marked()).toBe(false);
    click();
  });

  it("does not acknowledge a newer notification with a stale list", async () => {
    const { view, click, marked, reply } = panel();
    click();
    view.markNew(2);
    await reply(0, 1);
    await reply(1, 1);
    expect(marked()).toBe(true);
    click();
  });
});
