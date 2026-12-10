import { describe, expect, it } from "vitest";
import {
  NO_STATUS,
  type NetworkReading,
  type StatusPayload,
  applyStatusPayload,
  describeNetwork,
  describeSound,
  signalLevel,
  soundWaves,
  statusTiles,
} from "./status";

const wifi = (bars: number | null, internet = true): NetworkReading => ({
  connection: "wifi",
  internet,
  bars,
  name: "Lighthouse",
});

const payload = (revision: number): StatusPayload => ({
  revision,
  network: wifi(5),
  language: null,
  sound: { percent: 40, muted: false },
});

describe("applyStatusPayload", () => {
  it("takes newer payloads", () => {
    expect(applyStatusPayload(NO_STATUS, payload(0))).toEqual(payload(0));
  });

  it("ignores payloads older than what is known", () => {
    const state = applyStatusPayload(NO_STATUS, payload(3));
    expect(applyStatusPayload(state, payload(2))).toBe(state);
    expect(applyStatusPayload(state, payload(3))).toBe(state);
  });
});

describe("signalLevel", () => {
  it("maps five bars onto three arcs", () => {
    expect([0, 1, 2, 3, 4, 5].map(signalLevel)).toEqual([0, 1, 1, 2, 2, 3]);
  });

  it("draws a full signal when Windows gives none, and clamps", () => {
    expect(signalLevel(null)).toBe(3);
    expect(signalLevel(9)).toBe(3);
    expect(signalLevel(-1)).toBe(0);
  });
});

describe("describeNetwork", () => {
  it("names the Wi-Fi network", () => {
    expect(describeNetwork(wifi(4))).toEqual({
      glyph: "wifi",
      level: 2,
      limited: false,
      state: "Connected",
      title: "Lighthouse",
    });
  });

  it("fades a connection without internet", () => {
    const look = describeNetwork(wifi(5, false));
    expect(look.limited).toBe(true);
    expect(look.state).toBe("No internet");
  });

  it("falls back to the kind of connection without a name", () => {
    const look = describeNetwork({ connection: "ethernet", internet: true, bars: null, name: null });
    expect(look.glyph).toBe("wired");
    expect(look.title).toBe("Ethernet");
  });

  it("shows offline", () => {
    const look = describeNetwork({ connection: "offline", internet: false, bars: null, name: null });
    expect(look.glyph).toBe("offline");
    expect(look.title).toBe("Not connected");
  });
});

describe("sound", () => {
  it("picks waves as the volume popup does", () => {
    const waves = [0, 1, 33, 34, 66, 67, 100].map((percent) =>
      soundWaves({ percent, muted: false }),
    );
    expect(waves).toEqual([0, 1, 1, 2, 2, 3, 3]);
    expect(soundWaves({ percent: 80, muted: true })).toBe(0);
  });

  it("describes the volume", () => {
    expect(describeSound({ percent: 40, muted: false })).toBe("Volume 40%");
    expect(describeSound({ percent: 40, muted: true })).toBe("Muted");
  });
});

describe("statusTiles", () => {
  it("lists network, sound and battery", () => {
    const tiles = statusTiles(wifi(5), { percent: 40, muted: false }, {
      percent: 80,
      pluggedIn: true,
      charging: true,
    });
    expect(tiles).toEqual([
      { kind: "network", title: "Lighthouse", detail: "Connected" },
      { kind: "sound", title: "40%", detail: "Sound" },
      { kind: "battery", title: "80%", detail: "Charging" },
    ]);
  });

  it("leaves out what is not known", () => {
    expect(statusTiles(null, null, null)).toEqual([]);
    expect(statusTiles(null, { percent: 0, muted: true }, null)).toEqual([
      { kind: "sound", title: "Muted", detail: "Sound" },
    ]);
  });
});
