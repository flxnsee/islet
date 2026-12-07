import { describe, expect, it } from "vitest";
import {
  NO_TIMER,
  type TimerPayload,
  type TimerView,
  alertText,
  alertTone,
  applyTimerPayload,
  elapsedAt,
  formatClock,
  nextTickDelay,
  presetLabel,
  timerClock,
  timerLabel,
  timerProgress,
  timerTone,
} from "./timer";

const countdown = (elapsedMs: number, running = true): TimerView => ({
  mode: "countdown",
  running,
  elapsedMs,
  durationMs: 300_000,
  phase: null,
  round: null,
  rounds: null,
});

const stopwatch = (elapsedMs: number, running = true): TimerView => ({
  mode: "stopwatch",
  running,
  elapsedMs,
  durationMs: null,
  phase: null,
  round: null,
  rounds: null,
});

const focus = (round: number, running = true): TimerView => ({
  mode: "pomodoro",
  running,
  elapsedMs: 0,
  durationMs: 1_500_000,
  phase: "focus",
  round,
  rounds: 4,
});

const payload = (revision: number, timer: TimerView | null): TimerPayload => ({
  revision,
  timer,
  alert: null,
});

describe("applyTimerPayload", () => {
  it("takes newer payloads and stamps when they arrived", () => {
    const state = applyTimerPayload(NO_TIMER, payload(0, countdown(0)), 500);
    expect(state).toEqual({ timer: countdown(0), revision: 0, receivedAt: 500 });
  });

  it("ignores payloads older than what it has", () => {
    const state = applyTimerPayload(NO_TIMER, payload(3, countdown(0)), 0);
    expect(applyTimerPayload(state, payload(2, null), 10)).toBe(state);
    expect(applyTimerPayload(state, payload(3, null), 10)).toBe(state);
  });
});

describe("elapsedAt", () => {
  it("counts on from arrival only while running", () => {
    const running = applyTimerPayload(NO_TIMER, payload(1, countdown(1000)), 100);
    expect(elapsedAt(running, 2100)).toBe(3000);
    const paused = applyTimerPayload(NO_TIMER, payload(1, countdown(1000, false)), 100);
    expect(elapsedAt(paused, 2100)).toBe(1000);
  });

  it("stops at the end of the period", () => {
    const state = applyTimerPayload(NO_TIMER, payload(1, countdown(299_000)), 0);
    expect(elapsedAt(state, 5000)).toBe(300_000);
  });

  it("is zero without a timer", () => {
    expect(elapsedAt(NO_TIMER, 1000)).toBe(0);
  });
});

describe("formatClock", () => {
  it("rounds what is left up and counted time down", () => {
    expect(formatClock(300, true)).toBe("0:01");
    expect(formatClock(300, false)).toBe("0:00");
    expect(formatClock(59_999, false)).toBe("0:59");
  });

  it("adds hours from an hour on", () => {
    expect(formatClock(5 * 60_000, true)).toBe("5:00");
    expect(formatClock(3_600_000 + 2 * 60_000 + 3000, false)).toBe("1:02:03");
  });

  it("never shows negative time", () => {
    expect(formatClock(-500, true)).toBe("0:00");
  });
});

describe("timerClock and timerProgress", () => {
  it("counts a countdown down and fills the ring", () => {
    expect(timerClock(countdown(0), 0)).toBe("5:00");
    expect(timerClock(countdown(0), 60_500)).toBe("4:00");
    expect(timerProgress(countdown(0), 150_000)).toBe(0.5);
  });

  it("counts a stopwatch up and loops the ring every minute", () => {
    expect(timerClock(stopwatch(0), 61_900)).toBe("1:01");
    expect(timerProgress(stopwatch(0), 90_000)).toBe(0.5);
  });
});

describe("nextTickDelay", () => {
  it("waits for the next whole second of elapsed time", () => {
    expect(nextTickDelay(0)).toBe(1000);
    expect(nextTickDelay(1250)).toBe(750);
    expect(nextTickDelay(1999.6)).toBe(1);
  });
});

describe("labels", () => {
  it("names the timer and its phase", () => {
    expect(timerLabel(countdown(0))).toBe("Timer");
    expect(timerLabel(stopwatch(0, false))).toBe("Stopwatch · Paused");
    expect(timerLabel(focus(2))).toBe("Focus · 2 of 4");
    expect(timerLabel({ ...focus(2), phase: "shortBreak" })).toBe("Short break");
  });

  it("picks the tone from the mode and phase", () => {
    expect(timerTone(countdown(0))).toBe("countdown");
    expect(timerTone(focus(1))).toBe("focus");
    expect(timerTone({ ...focus(1), phase: "longBreak" })).toBe("break");
    expect(alertTone("shortBreak")).toBe("break");
  });

  it("words the popups", () => {
    expect(alertText("finished")).toBe("Time's up");
    expect(alertText("longBreak")).toBe("Long break");
    expect(presetLabel(300)).toBe("5 min");
    expect(presetLabel(45)).toBe("45 s");
  });
});
