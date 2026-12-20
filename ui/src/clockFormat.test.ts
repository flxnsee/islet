import { describe, expect, it } from "vitest";
import { shortDay, timeFormat } from "./clockFormat";

const EVENING = new Date(2026, 11, 20, 21, 5);

describe("timeFormat", () => {
  it("follows the language unless told otherwise", () => {
    expect(timeFormat("system", "en-US").format(EVENING)).toMatch(/^9:05\sPM$/);
    expect(timeFormat("system", "de-DE").format(EVENING)).toBe("21:05");
  });

  it("writes twelve or twenty-four hours in any language", () => {
    expect(timeFormat("twentyFour", "en-US").format(EVENING)).toBe("21:05");
    expect(timeFormat("twelve", "de-DE").format(EVENING)).toMatch(/^9:05/);
  });

  it("starts the day at zero, not twenty-four", () => {
    const midnight = new Date(2026, 11, 20, 0, 5);
    expect(timeFormat("twentyFour", "en-US").format(midnight)).toBe("00:05");
  });
});

describe("shortDay", () => {
  it("names the weekday, the month and the day", () => {
    expect(shortDay(EVENING, "en-US")).toBe("Sun, Dec 20");
  });
});
