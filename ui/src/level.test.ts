import { describe, expect, it } from "vitest";
import { type Level, describeLevel } from "./level";

const volume = (percent: number, muted = false): Level => ({ kind: "volume", percent, muted });

describe("describeLevel", () => {
  it("picks the speaker icon by volume", () => {
    expect(describeLevel(volume(0)).icon).toBe("muted");
    expect(describeLevel(volume(10)).icon).toBe("volumeLow");
    expect(describeLevel(volume(50)).icon).toBe("volumeMid");
    expect(describeLevel(volume(90)).icon).toBe("volumeHigh");
  });

  it("shows the percentage on the bar", () => {
    expect(describeLevel(volume(42))).toEqual({
      icon: "volumeMid",
      fill: 42,
      text: "42",
      label: "Volume 42%",
    });
  });

  it("empties the bar while muted", () => {
    expect(describeLevel(volume(80, true))).toEqual({
      icon: "muted",
      fill: 0,
      text: "Muted",
      label: "Volume muted",
    });
  });

  it("describes brightness", () => {
    expect(describeLevel({ kind: "brightness", percent: 70, muted: false })).toEqual({
      icon: "brightness",
      fill: 70,
      text: "70",
      label: "Brightness 70%",
    });
  });

  it("clamps odd values", () => {
    expect(describeLevel(volume(140)).fill).toBe(100);
    expect(describeLevel(volume(-3)).fill).toBe(0);
  });
});
