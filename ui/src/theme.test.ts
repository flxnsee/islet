import { afterEach, describe, expect, it, vi } from "vitest";
import { type Activity, activeReactions, monthDay, untilMidnight, watchDay } from "./theme";

const active = (...activities: Activity[]): Set<Activity> => new Set(activities);

describe("activeReactions", () => {
  const reactions = { mediaPlaying: "twinkle", charging: "glow" };

  it("turns on the reactions of the activities going on", () => {
    expect(activeReactions(reactions, active())).toEqual([]);
    expect(activeReactions(reactions, active("mediaPlaying"))).toEqual(["twinkle"]);
    expect(activeReactions(reactions, active("charging", "mediaPlaying"))).toEqual(["twinkle", "glow"]);
  });

  it("skips activities the theme does not react to", () => {
    expect(activeReactions(reactions, active("timerRunning"))).toEqual([]);
    expect(activeReactions({}, active("mediaPlaying", "charging"))).toEqual([]);
  });

  it("lists a reaction shared by two activities once", () => {
    const shared = { mediaPlaying: "busy", timerRunning: "busy" };
    expect(activeReactions(shared, active("mediaPlaying", "timerRunning"))).toEqual(["busy"]);
  });
});

describe("monthDay", () => {
  it("writes the local date as MM-DD", () => {
    expect(monthDay(new Date(2026, 0, 6, 12))).toBe("01-06");
    expect(monthDay(new Date(2026, 11, 24, 23, 59))).toBe("12-24");
    expect(monthDay(new Date(2028, 1, 29, 0, 0))).toBe("02-29");
  });
});

describe("untilMidnight", () => {
  it("counts to the start of the next local day", () => {
    expect(untilMidnight(new Date(2026, 11, 9, 23, 59, 0))).toBe(60_000);
    expect(untilMidnight(new Date(2026, 11, 31, 0, 0, 0))).toBe(
      new Date(2027, 0, 1).getTime() - new Date(2026, 11, 31).getTime(),
    );
  });
});

describe("watchDay", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it("reports today, then each new day just after midnight", () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date(2026, 11, 31, 23, 58));
    const days: string[] = [];
    const stop = watchDay((day) => days.push(day));
    expect(days).toEqual(["12-31"]);

    vi.advanceTimersByTime(60_000);
    expect(days).toEqual(["12-31"]);
    vi.advanceTimersByTime(62_000);
    expect(days).toEqual(["12-31", "01-01"]);
    vi.advanceTimersByTime(24 * 60 * 60_000);
    expect(days).toEqual(["12-31", "01-01", "01-02"]);

    stop();
    vi.advanceTimersByTime(24 * 60 * 60_000);
    expect(days).toEqual(["12-31", "01-01", "01-02"]);
  });
});
