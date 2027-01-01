import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { type Autostart, type AutostartCalls, AutostartModel } from "./autostart";

describe("AutostartModel", () => {
  let shown: (Autostart | null)[];
  let calls: { [K in keyof AutostartCalls]: ReturnType<typeof vi.fn<AutostartCalls[K]>> };
  let model: AutostartModel;

  beforeEach(() => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    shown = [];
    calls = {
      read: vi.fn<AutostartCalls["read"]>(async () => "off"),
      write: vi.fn<AutostartCalls["write"]>(async (on) => (on ? "on" : "off")),
      openStartupApps: vi.fn<AutostartCalls["openStartupApps"]>(async () => {}),
    };
    model = new AutostartModel(calls, (state) => shown.push(state));
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("turns on and off", async () => {
    await model.refresh();
    await model.toggle();
    await model.toggle();
    expect(calls.write.mock.calls).toEqual([[true], [false]]);
    expect(shown.at(-1)).toBe("off");
  });

  it("shows a click before Windows has taken it", async () => {
    await model.refresh();
    const click = model.toggle();
    expect(shown).toEqual(["off", "on"]);
    await click;
  });

  it("goes back when a click fails", async () => {
    await model.refresh();
    calls.write.mockRejectedValueOnce(new Error("no"));
    await model.toggle();
    expect(shown).toEqual(["off", "on", "off"]);
  });

  it("does nothing in a build that cannot start at login", async () => {
    calls.read.mockResolvedValue(null);
    await model.refresh();
    await model.toggle();
    expect(calls.write).not.toHaveBeenCalled();
    expect(shown).toEqual([null]);
  });

  it("leaves what was turned off in Windows to Windows", async () => {
    await model.refresh();
    calls.write.mockResolvedValueOnce("blocked");
    await model.toggle();
    expect(shown.at(-1)).toBe("blocked");
    await model.toggle();
    expect(calls.write).toHaveBeenCalledTimes(1);
    expect(calls.openStartupApps).toHaveBeenCalledTimes(1);
  });

  it("ignores clicks and readings while a click is being taken", async () => {
    let read: (state: Autostart) => void = () => {};
    let written: (state: Autostart) => void = () => {};
    await model.refresh();
    calls.read.mockReturnValueOnce(new Promise((resolve) => (read = resolve)));
    calls.write.mockReturnValueOnce(new Promise((resolve) => (written = resolve)));
    const refresh = model.refresh();
    const click = model.toggle();
    await model.toggle();
    read("off");
    await refresh;
    expect(shown).toEqual(["off", "on"]);
    written("on");
    await click;
    expect(calls.write).toHaveBeenCalledTimes(1);
    expect(shown.at(-1)).toBe("on");
  });

  it("ignores a reading from before a click that Windows has taken", async () => {
    let read: (state: Autostart) => void = () => {};
    await model.refresh();
    calls.read.mockReturnValueOnce(new Promise((resolve) => (read = resolve)));
    const refresh = model.refresh();
    await model.toggle();
    read("off");
    await refresh;
    expect(shown.at(-1)).toBe("on");
  });
});
