import { describe, expect, it, vi } from "vitest";
import {
  LatestOnly,
  SliderFeedback,
  batteryTile,
  canJoin,
  wirelessOff,
  litRadios,
  networkDetail,
  radiosToRestore,
  wifiTile,
} from "./quick";
import type { QuickState, WifiNetwork } from "./system";

const radios = (wifi: boolean | null, bluetooth: boolean | null): QuickState => ({
  wifi,
  bluetooth,
  brightness: null,
});

const network = (over: Partial<WifiNetwork>): WifiNetwork => ({
  name: "Cafe Guest",
  bars: 3,
  secured: true,
  saved: false,
  connected: false,
  ...over,
});

describe("wifiTile", () => {
  it("names the network", () => {
    const wifi = { connection: "wifi", internet: true, bars: 4, name: "Lighthouse" } as const;
    expect(wifiTile(true, wifi)).toEqual({ title: "Lighthouse", detail: "Connected", on: true });
    expect(wifiTile(true, { ...wifi, internet: false }).detail).toBe("No internet");
  });

  it("says so without one", () => {
    const cable = { connection: "ethernet", internet: true, bars: null, name: "Cable" } as const;
    expect(wifiTile(true, cable).detail).toBe("Not connected");
    expect(wifiTile(true, null).detail).toBe("Not connected");
    expect(wifiTile(false, null)).toEqual({ title: "Wi-Fi", detail: "Off", on: false });
  });
});

describe("batteryTile", () => {
  it("tells charging, plugged in and on battery apart", () => {
    const tile = (charging: boolean, pluggedIn: boolean): string =>
      batteryTile({ percent: 72, charging, pluggedIn }).detail;
    expect(tile(true, true)).toBe("Charging");
    expect(tile(false, true)).toBe("Plugged in");
    expect(tile(false, false)).toBe("On battery");
  });
});

describe("combined wireless switch", () => {
  it("is every radio being off", () => {
    expect(wirelessOff(radios(false, false))).toBe(true);
    expect(wirelessOff(radios(false, null))).toBe(true);
    expect(wirelessOff(radios(true, false))).toBe(false);
    expect(wirelessOff(radios(null, null))).toBe(false);
  });

  it("brings back the radios that were on", () => {
    expect(litRadios(radios(true, false))).toEqual(["wifi"]);
    expect(radiosToRestore(radios(false, false), ["bluetooth"])).toEqual(["bluetooth"]);
    expect(radiosToRestore(radios(false, false), [])).toEqual(["wifi", "bluetooth"]);
    expect(radiosToRestore(radios(false, null), ["bluetooth"])).toEqual(["wifi"]);
  });
});

describe("networks", () => {
  it("say how to join them", () => {
    expect(networkDetail(network({ connected: true, saved: true }))).toBe("Connected");
    expect(networkDetail(network({ saved: true }))).toBe("Saved");
    expect(networkDetail(network({}))).toBe("Locked");
    expect(networkDetail(network({ secured: false }))).toBe("Open");
  });

  it("need Windows for a new password", () => {
    expect(canJoin(network({}))).toBe(false);
    expect(canJoin(network({ saved: true }))).toBe(true);
    expect(canJoin(network({ secured: false }))).toBe(true);
  });
});

describe("LatestOnly", () => {
  it("skips the values in between", async () => {
    const sent: number[] = [];
    const waiting: (() => void)[] = [];
    const latest = new LatestOnly<number>((value) => {
      sent.push(value);
      return new Promise((resolve) => waiting.push(resolve));
    });
    latest.push(1);
    latest.push(2);
    latest.push(3);
    expect(sent).toEqual([1]);
    waiting[0]?.();
    await new Promise((resolve) => setTimeout(resolve));
    expect(sent).toEqual([1, 3]);
  });
});

it("replays only the latest device reading after dragging or keyboard input", () => {
  vi.useFakeTimers();
  try {
    const show = vi.fn();
    const feedback = new SliderFeedback(show);
    feedback.hold();
    feedback.edited();
    feedback.read(70);
    vi.advanceTimersByTime(1000);
    expect(show).not.toHaveBeenCalled();
    feedback.release();
    feedback.read(45);
    vi.advanceTimersByTime(600);
    expect(show.mock.calls).toEqual([[45]]);
    feedback.edited();
    feedback.read(20);
    feedback.edited();
    feedback.read(0);
    vi.advanceTimersByTime(600);
    expect(show.mock.calls).toEqual([[45], [0]]);
  } finally {
    vi.useRealTimers();
  }
});
