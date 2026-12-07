import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type TimerMode = "countdown" | "stopwatch" | "pomodoro";

export type PomodoroPhase = "focus" | "shortBreak" | "longBreak";

/** Why the island pops up the timer. */
export type TimerAlert = "finished" | "focus" | "shortBreak" | "longBreak";

/** The timer as of one change, as Rust sends it. */
export interface TimerView {
  mode: TimerMode;
  running: boolean;
  /** Time counted in the current period when the change was sent. */
  elapsedMs: number;
  /** Length of the current period; `null` for a stopwatch. */
  durationMs: number | null;
  phase: PomodoroPhase | null;
  /** The focus round, from 1, for a Pomodoro timer. */
  round: number | null;
  /** Focus rounds per cycle, for a Pomodoro timer. */
  rounds: number | null;
}

/** What Rust sends, as a `timer-changed` event or from `timer_state`. */
export interface TimerPayload {
  revision: number;
  timer: TimerView | null;
  alert: TimerAlert | null;
}

export type TimerCommand =
  | { type: "startCountdown"; seconds: number }
  | { type: "startStopwatch" }
  | { type: "startPomodoro" }
  | { type: "pause" }
  | { type: "resume" }
  | { type: "togglePause" }
  | { type: "skip" }
  | { type: "cancel" };

/** What the UI knows about the timer. */
export interface TimerStatus {
  /** `null` when no timer is set. */
  timer: TimerView | null;
  /** Revision of the payload that set `timer`. */
  revision: number;
  /** `performance.now()` when `timer` arrived; it counts on from there. */
  receivedAt: number;
}

export const NO_TIMER: TimerStatus = { timer: null, revision: -1, receivedAt: 0 };

/** How long the popup for a finished countdown or a new phase stays up. */
export const TIMER_ALERT_DURATION = 8000;

/** The countdowns the launcher offers, in seconds. */
export const COUNTDOWN_PRESETS: readonly number[] = [5 * 60, 15 * 60];

/**
 * Merges `payload`, received at `now`, into `state`. Payloads may arrive out
 * of order (the initial `timer_state` reply can race the first events), so
 * anything older than what is known is ignored and `state` is returned
 * unchanged.
 */
export function applyTimerPayload(
  state: TimerStatus,
  payload: TimerPayload,
  now: number,
): TimerStatus {
  if (payload.revision <= state.revision) {
    return state;
  }
  return { timer: payload.timer, revision: payload.revision, receivedAt: now };
}

/** Time counted in the current period at `now`, never past its end. */
export function elapsedAt(status: TimerStatus, now: number): number {
  const timer = status.timer;
  if (timer === null) {
    return 0;
  }
  const counted = timer.elapsedMs + (timer.running ? Math.max(now - status.receivedAt, 0) : 0);
  return timer.durationMs === null ? counted : Math.min(counted, timer.durationMs);
}

/** The time to show: what is left of a period, or what a stopwatch counted. */
export function shownMs(timer: TimerView, elapsedMs: number): number {
  return timer.durationMs === null ? elapsedMs : Math.max(timer.durationMs - elapsedMs, 0);
}

/**
 * Formats `ms` as `m:ss`, or `h:mm:ss` from an hour. What is left of a
 * period rounds up, so a countdown shows `0:01` until it really ends, and a
 * stopwatch rounds down.
 */
export function formatClock(ms: number, roundUp: boolean): string {
  const total = Math.max(roundUp ? Math.ceil(ms / 1000) : Math.floor(ms / 1000), 0);
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const seconds = String(total % 60).padStart(2, "0");
  return hours > 0
    ? `${hours}:${String(minutes).padStart(2, "0")}:${seconds}`
    : `${minutes}:${seconds}`;
}

/** The clock text for `timer` after `elapsedMs`. */
export function timerClock(timer: TimerView, elapsedMs: number): string {
  return formatClock(shownMs(timer, elapsedMs), timer.durationMs !== null);
}

/**
 * How far the ring is filled, from 0 to 1: the share of the period gone,
 * or for a stopwatch the seconds of the current minute.
 */
export function timerProgress(timer: TimerView, elapsedMs: number): number {
  if (timer.durationMs === null) {
    return (elapsedMs % 60_000) / 60_000;
  }
  return timer.durationMs > 0 ? Math.min(elapsedMs / timer.durationMs, 1) : 1;
}

/**
 * Milliseconds until the shown second changes. Periods are whole seconds,
 * so both counting down and up change on whole seconds of elapsed time.
 */
export function nextTickDelay(elapsedMs: number): number {
  return 1000 - (Math.floor(elapsedMs) % 1000);
}

export type TimerTone = "countdown" | "stopwatch" | "focus" | "break";

/** The colour family the timer is drawn in. */
export function timerTone(timer: TimerView): TimerTone {
  if (timer.mode !== "pomodoro") {
    return timer.mode;
  }
  return timer.phase === "focus" ? "focus" : "break";
}

/** The tone of the popup for `alert`. */
export function alertTone(alert: TimerAlert): TimerTone {
  switch (alert) {
    case "finished":
      return "countdown";
    case "focus":
      return "focus";
    case "shortBreak":
    case "longBreak":
      return "break";
  }
}

const PHASE_NAMES: Record<PomodoroPhase, string> = {
  focus: "Focus",
  shortBreak: "Short break",
  longBreak: "Long break",
};

/** The line under the clock, such as "Focus · 2 of 4" or "Paused". */
export function timerLabel(timer: TimerView): string {
  let label: string;
  if (timer.mode === "countdown") {
    label = "Timer";
  } else if (timer.mode === "stopwatch") {
    label = "Stopwatch";
  } else {
    label = PHASE_NAMES[timer.phase ?? "focus"];
    if (timer.phase === "focus" && timer.round !== null && timer.rounds !== null) {
      label += ` · ${timer.round} of ${timer.rounds}`;
    }
  }
  return timer.running ? label : `${label} · Paused`;
}

/** The popup text for `alert`. */
export function alertText(alert: TimerAlert): string {
  switch (alert) {
    case "finished":
      return "Time's up";
    case "focus":
      return "Back to focus";
    case "shortBreak":
      return "Take a break";
    case "longBreak":
      return "Long break";
  }
}

/** A launcher label for a countdown of `seconds`, such as "5 min". */
export function presetLabel(seconds: number): string {
  return seconds % 60 === 0 ? `${seconds / 60} min` : `${seconds} s`;
}

/**
 * Calls `onPayload` with the timer now and with every change. Does nothing
 * outside Tauri.
 */
export async function watchTimer(onPayload: (payload: TimerPayload) => void): Promise<void> {
  if (!isTauri()) {
    return;
  }
  // Listen first so no change between the two calls is lost.
  await listen<TimerPayload>("timer-changed", (event) => onPayload(event.payload));
  onPayload(await invoke<TimerPayload>("timer_state"));
}

/** Sends `command` to the timer in Rust. */
export function sendTimerCommand(command: TimerCommand): void {
  if (!isTauri()) {
    return;
  }
  invoke("timer_command", { command }).catch((err: unknown) => {
    console.error("timer_command failed", err);
  });
}
