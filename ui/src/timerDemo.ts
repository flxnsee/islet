import type { PomodoroPhase, TimerAlert, TimerCommand, TimerPayload, TimerView } from "./timer";

/** Demo Pomodoro lengths in milliseconds, short enough to watch a cycle. */
const PHASES: Record<PomodoroPhase, number> = {
  focus: 10_000,
  shortBreak: 3_000,
  longBreak: 6_000,
};
const ROUNDS = 2;

/**
 * Development only: a stand-in for the timer in Rust, so the timer activity
 * can be styled in a normal browser. Countdowns run a second per minute, so
 * "5 min" takes 5 seconds, and a Pomodoro cycle takes under a minute.
 *
 * Returns the command handler the timer controls should call.
 */
export function startTimerDemo(
  send: (payload: TimerPayload) => void,
): (command: TimerCommand) => void {
  let timer: TimerView | null = null;
  let since = 0;
  let revision = 0;
  let deadline: ReturnType<typeof setTimeout> | undefined;

  const elapsed = (): number =>
    timer === null ? 0 : timer.elapsedMs + (timer.running ? performance.now() - since : 0);

  const emit = (alert: TimerAlert | null = null): void => {
    clearTimeout(deadline);
    revision += 1;
    since = performance.now();
    send({ revision, timer, alert });
    if (timer?.running && timer.durationMs !== null) {
      deadline = setTimeout(expire, timer.durationMs - timer.elapsedMs);
    }
  };

  const phase = (next: PomodoroPhase, round: number, running: boolean): TimerView => ({
    mode: "pomodoro",
    running,
    elapsedMs: 0,
    durationMs: PHASES[next],
    phase: next,
    round,
    rounds: ROUNDS,
  });

  const nextPhase = (current: TimerView): TimerView => {
    const round = current.round ?? 1;
    switch (current.phase) {
      case "focus":
        return phase(round >= ROUNDS ? "longBreak" : "shortBreak", round, current.running);
      case "shortBreak":
        return phase("focus", round + 1, current.running);
      default:
        return phase("focus", 1, current.running);
    }
  };

  function expire(): void {
    if (timer?.mode === "pomodoro") {
      timer = nextPhase(timer);
      emit(timer.phase);
    } else {
      timer = null;
      emit("finished");
    }
  }

  const base = { elapsedMs: 0, running: true, phase: null, round: null, rounds: null };

  return (command) => {
    switch (command.type) {
      case "startCountdown":
        timer = { ...base, mode: "countdown", durationMs: command.seconds * 1000 / 60 };
        break;
      case "startStopwatch":
        timer = { ...base, mode: "stopwatch", durationMs: null };
        break;
      case "startPomodoro":
        timer = phase("focus", 1, true);
        break;
      case "pause":
      case "resume":
      case "togglePause": {
        if (timer === null) {
          return;
        }
        const running = command.type === "togglePause" ? !timer.running : command.type === "resume";
        timer = { ...timer, elapsedMs: elapsed(), running };
        break;
      }
      case "skip":
        if (timer?.mode !== "pomodoro") {
          return;
        }
        timer = nextPhase(timer);
        break;
      case "cancel":
        timer = null;
        break;
    }
    emit();
  };
}
