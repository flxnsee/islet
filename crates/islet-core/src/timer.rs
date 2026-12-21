//! Timers: a countdown, a stopwatch, or a Pomodoro cycle.
//!
//! At most one timer runs at a time. [`Timer::apply`] handles the UI's
//! commands and [`Timer::advance`] moves the timer on once its current
//! period has run out: a countdown finishes, and a Pomodoro cycle moves to
//! its next phase. Both report a [`TimerChange`] only when something the
//! island shows changed, with a [`TimerAlert`] when the change should pop
//! up the island.
//!
//! Time is passed in as an [`Instant`] instead of read from the clock, so
//! the caller decides when to wake up (see [`Timer::next_deadline`]) and
//! tests need no real waiting. Nothing ticks while a timer is paused or
//! idle.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// The longest countdown accepted.
pub const MAX_COUNTDOWN: Duration = Duration::from_secs(24 * 60 * 60);

/// How long each Pomodoro phase lasts, and how many focus rounds come
/// before a long break.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PomodoroConfig {
    pub focus: Duration,
    pub short_break: Duration,
    pub long_break: Duration,
    /// Focus rounds per cycle; the break after the last one is long.
    pub rounds: u32,
}

impl Default for PomodoroConfig {
    /// The classic cycle: four 25-minute focus rounds with 5-minute breaks,
    /// and a 15-minute break after the fourth.
    fn default() -> Self {
        Self {
            focus: Duration::from_secs(25 * 60),
            short_break: Duration::from_secs(5 * 60),
            long_break: Duration::from_secs(15 * 60),
            rounds: 4,
        }
    }
}

/// Which kind of timer is running.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TimerMode {
    Countdown,
    Stopwatch,
    Pomodoro,
}

/// The part of a Pomodoro cycle in progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PomodoroPhase {
    Focus,
    ShortBreak,
    LongBreak,
}

/// A command from the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum TimerCommand {
    /// Starts a countdown of `seconds`, replacing any running timer.
    StartCountdown {
        seconds: u32,
    },
    /// Starts a stopwatch, replacing any running timer.
    StartStopwatch,
    /// Starts a Pomodoro cycle with a focus round, replacing any running
    /// timer.
    StartPomodoro,
    Pause,
    Resume,
    /// Pauses a running timer and resumes a paused one.
    TogglePause,
    /// Ends the current Pomodoro phase early and starts the next one.
    Skip,
    /// Stops and clears the timer.
    Cancel,
}

/// A command the timer cannot carry out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum TimerError {
    #[error("a countdown must last between 1 second and 24 hours")]
    InvalidDuration,
}

/// Why the island should pop up the timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TimerAlert {
    /// A countdown reached zero.
    Finished,
    /// A Pomodoro break ran out and a focus round started.
    Focus,
    /// A Pomodoro focus round ran out and a short break started.
    ShortBreak,
    /// The cycle's last focus round ran out and a long break started.
    LongBreak,
}

impl From<PomodoroPhase> for TimerAlert {
    fn from(phase: PomodoroPhase) -> Self {
        match phase {
            PomodoroPhase::Focus => Self::Focus,
            PomodoroPhase::ShortBreak => Self::ShortBreak,
            PomodoroPhase::LongBreak => Self::LongBreak,
        }
    }
}

/// What the island shows about the timer at one moment.
///
/// The UI counts on by itself between changes: while `running`, the
/// elapsed time grows by the time since it received the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerView {
    pub mode: TimerMode,
    pub running: bool,
    /// Time counted in the current period, in milliseconds.
    pub elapsed_ms: u64,
    /// Length of the current period in milliseconds, or `None` for a
    /// stopwatch, which counts up without end.
    pub duration_ms: Option<u64>,
    /// The Pomodoro phase, for a Pomodoro timer.
    pub phase: Option<PomodoroPhase>,
    /// The focus round in progress or just finished, from 1, for a
    /// Pomodoro timer.
    pub round: Option<u32>,
    /// Focus rounds per cycle, for a Pomodoro timer.
    pub rounds: Option<u32>,
}

/// What changed since the last report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimerChange {
    /// The timer to show, or `None` to hide the timer activity.
    pub view: Option<TimerView>,
    /// Set when the change should pop up the timer.
    pub alert: Option<TimerAlert>,
}

/// Time counted while running, paused or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Clock {
    /// Time counted before the latest resume.
    banked: Duration,
    /// When the clock last started running, or `None` while paused.
    since: Option<Instant>,
}

impl Clock {
    fn started(now: Instant) -> Self {
        Self {
            banked: Duration::ZERO,
            since: Some(now),
        }
    }

    fn elapsed(&self, now: Instant) -> Duration {
        self.banked
            + self
                .since
                .map_or(Duration::ZERO, |since| now.duration_since(since))
    }

    fn running(&self) -> bool {
        self.since.is_some()
    }

    fn pause(&mut self, now: Instant) -> bool {
        let Some(since) = self.since.take() else {
            return false;
        };
        self.banked += now.duration_since(since);
        true
    }

    fn resume(&mut self, now: Instant) -> bool {
        if self.since.is_some() {
            return false;
        }
        self.since = Some(now);
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Countdown(Duration),
    Stopwatch,
    Pomodoro { phase: PomodoroPhase, round: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Active {
    kind: Kind,
    clock: Clock,
    /// The lengths of the cycle under way, so changing them does not cut
    /// a round short. Each new cycle takes the latest ones.
    pomodoro: PomodoroConfig,
}

impl Active {
    fn duration(&self) -> Option<Duration> {
        match self.kind {
            Kind::Countdown(length) => Some(length),
            Kind::Stopwatch => None,
            Kind::Pomodoro { phase, .. } => Some(match phase {
                PomodoroPhase::Focus => self.pomodoro.focus,
                PomodoroPhase::ShortBreak => self.pomodoro.short_break,
                PomodoroPhase::LongBreak => self.pomodoro.long_break,
            }),
        }
    }
}

/// The single timer the island runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timer {
    pomodoro: PomodoroConfig,
    active: Option<Active>,
}

impl Default for Timer {
    fn default() -> Self {
        Self::new(PomodoroConfig::default())
    }
}

impl Timer {
    /// An idle timer whose Pomodoro cycles follow `pomodoro`.
    ///
    /// A cycle needs at least one round, so `rounds` of zero counts as one.
    #[must_use]
    pub fn new(mut pomodoro: PomodoroConfig) -> Self {
        pomodoro.rounds = pomodoro.rounds.max(1);
        Self {
            pomodoro,
            active: None,
        }
    }

    /// Uses `pomodoro` from the next cycle on.
    pub fn set_pomodoro(&mut self, mut pomodoro: PomodoroConfig) {
        pomodoro.rounds = pomodoro.rounds.max(1);
        self.pomodoro = pomodoro;
    }

    /// Whether a timer is running or paused.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    /// The timer as the island shows it at `now`, or `None` when idle.
    #[must_use]
    pub fn view(&self, now: Instant) -> Option<TimerView> {
        let active = self.active.as_ref()?;
        let (mode, phase, round, rounds) = match active.kind {
            Kind::Countdown(_) => (TimerMode::Countdown, None, None, None),
            Kind::Stopwatch => (TimerMode::Stopwatch, None, None, None),
            Kind::Pomodoro { phase, round } => (
                TimerMode::Pomodoro,
                Some(phase),
                Some(round),
                Some(active.pomodoro.rounds),
            ),
        };
        let elapsed = active.clock.elapsed(now);
        let duration = active.duration();
        Some(TimerView {
            mode,
            running: active.clock.running(),
            // A finished period shows as exactly its length, never over it.
            elapsed_ms: millis(duration.map_or(elapsed, |d| elapsed.min(d))),
            duration_ms: duration.map(millis),
            phase,
            round,
            rounds,
        })
    }

    /// Carries out `command` at `now` and returns what changed, or `None`
    /// if it changed nothing, such as pausing a paused timer.
    ///
    /// # Errors
    ///
    /// Returns [`TimerError::InvalidDuration`] for a countdown of zero
    /// seconds or longer than [`MAX_COUNTDOWN`]; the timer is unchanged.
    pub fn apply(
        &mut self,
        command: TimerCommand,
        now: Instant,
    ) -> Result<Option<TimerChange>, TimerError> {
        let changed = match command {
            TimerCommand::StartCountdown { seconds } => {
                let length = Duration::from_secs(u64::from(seconds));
                if length.is_zero() || length > MAX_COUNTDOWN {
                    return Err(TimerError::InvalidDuration);
                }
                self.start(Kind::Countdown(length), now)
            }
            TimerCommand::StartStopwatch => self.start(Kind::Stopwatch, now),
            TimerCommand::StartPomodoro => self.start(
                Kind::Pomodoro {
                    phase: PomodoroPhase::Focus,
                    round: 1,
                },
                now,
            ),
            TimerCommand::Pause => self.active.as_mut().is_some_and(|a| a.clock.pause(now)),
            TimerCommand::Resume => self.active.as_mut().is_some_and(|a| a.clock.resume(now)),
            TimerCommand::TogglePause => self.active.as_mut().is_some_and(|a| {
                if a.clock.running() {
                    a.clock.pause(now)
                } else {
                    a.clock.resume(now)
                }
            }),
            TimerCommand::Skip => {
                return Ok(self.next_phase(now).map(|_| self.change(now, None)));
            }
            TimerCommand::Cancel => self.active.take().is_some(),
        };
        Ok(changed.then(|| self.change(now, None)))
    }

    /// Moves the timer on if its current period ran out by `now`: a
    /// countdown finishes and clears, and a Pomodoro cycle starts its next
    /// phase. Returns the change with its alert, or `None` if nothing was
    /// due.
    ///
    /// A phase that ran out while the PC slept is followed by only one new
    /// phase, starting at `now`, so waking up shows one alert, not several.
    pub fn advance(&mut self, now: Instant) -> Option<TimerChange> {
        if !self.next_deadline(now).is_some_and(|wait| wait.is_zero()) {
            return None;
        }
        let active = self.active.as_ref()?;
        let alert = match active.kind {
            Kind::Countdown(_) => {
                self.active = None;
                TimerAlert::Finished
            }
            Kind::Stopwatch => return None,
            Kind::Pomodoro { .. } => self.next_phase(now)?.into(),
        };
        Some(self.change(now, Some(alert)))
    }

    /// How long from `now` until [`Timer::advance`] has something to do,
    /// or `None` if it never will without a command: the timer is idle,
    /// paused, or a stopwatch. Zero means it is due now.
    #[must_use]
    pub fn next_deadline(&self, now: Instant) -> Option<Duration> {
        let active = self.active.as_ref()?;
        if !active.clock.running() {
            return None;
        }
        let length = active.duration()?;
        Some(length.saturating_sub(active.clock.elapsed(now)))
    }

    fn start(&mut self, kind: Kind, now: Instant) -> bool {
        self.active = Some(Active {
            kind,
            clock: Clock::started(now),
            pomodoro: self.pomodoro,
        });
        true
    }

    /// Starts the Pomodoro phase after the current one at `now`, keeping
    /// it paused if the timer was paused. Returns the new phase, or `None`
    /// if the timer is not a Pomodoro timer.
    fn next_phase(&mut self, now: Instant) -> Option<PomodoroPhase> {
        let active = self.active.as_mut()?;
        let rounds = active.pomodoro.rounds;
        let Kind::Pomodoro { phase, round } = active.kind else {
            return None;
        };
        let (phase, round) = match phase {
            PomodoroPhase::Focus if round >= rounds => (PomodoroPhase::LongBreak, round),
            PomodoroPhase::Focus => (PomodoroPhase::ShortBreak, round),
            PomodoroPhase::ShortBreak => (PomodoroPhase::Focus, round + 1),
            PomodoroPhase::LongBreak => {
                // A new cycle: lengths changed during the last one apply.
                active.pomodoro = self.pomodoro;
                (PomodoroPhase::Focus, 1)
            }
        };
        active.kind = Kind::Pomodoro { phase, round };
        active.clock = Clock {
            banked: Duration::ZERO,
            since: active.clock.running().then_some(now),
        };
        Some(phase)
    }

    fn change(&self, now: Instant, alert: Option<TimerAlert>) -> TimerChange {
        TimerChange {
            view: self.view(now),
            alert,
        }
    }
}

/// `duration` in whole milliseconds; a timer never runs long enough to
/// overflow this.
fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEC: Duration = Duration::from_secs(1);

    fn short_cycle() -> Timer {
        Timer::new(PomodoroConfig {
            focus: SEC * 10,
            short_break: SEC * 2,
            long_break: SEC * 5,
            rounds: 2,
        })
    }

    fn run(timer: &mut Timer, command: TimerCommand, now: Instant) -> TimerChange {
        timer
            .apply(command, now)
            .expect("valid command")
            .expect("command changed the timer")
    }

    fn phase_of(change: Option<TimerChange>) -> Option<(PomodoroPhase, u32)> {
        let view = change?.view?;
        Some((view.phase?, view.round?))
    }

    #[test]
    fn idle_timer_shows_nothing_and_never_wakes() {
        let timer = Timer::default();
        let now = Instant::now();
        assert!(!timer.is_active());
        assert_eq!(timer.view(now), None);
        assert_eq!(timer.next_deadline(now), None);
    }

    #[test]
    fn countdown_counts_down_and_finishes() {
        let mut timer = Timer::default();
        let t0 = Instant::now();
        let started = run(&mut timer, TimerCommand::StartCountdown { seconds: 60 }, t0);
        let view = started.view.expect("running");
        assert_eq!(view.mode, TimerMode::Countdown);
        assert!(view.running);
        assert_eq!((view.elapsed_ms, view.duration_ms), (0, Some(60_000)));
        assert_eq!(started.alert, None);

        assert_eq!(timer.next_deadline(t0 + SEC * 20), Some(SEC * 40));
        assert_eq!(timer.advance(t0 + SEC * 20), None);

        let done = timer.advance(t0 + SEC * 60).expect("due");
        assert_eq!(done.view, None);
        assert_eq!(done.alert, Some(TimerAlert::Finished));
        assert!(!timer.is_active());
        assert_eq!(timer.advance(t0 + SEC * 61), None);
    }

    #[test]
    fn rejects_out_of_range_countdowns() {
        let mut timer = Timer::default();
        let now = Instant::now();
        let start = |seconds| TimerCommand::StartCountdown { seconds };
        assert_eq!(timer.apply(start(0), now), Err(TimerError::InvalidDuration));
        assert_eq!(
            timer.apply(start(24 * 60 * 60 + 1), now),
            Err(TimerError::InvalidDuration)
        );
        assert!(!timer.is_active());
        assert!(timer.apply(start(24 * 60 * 60), now).is_ok());
    }

    #[test]
    fn pausing_freezes_the_countdown() {
        let mut timer = Timer::default();
        let t0 = Instant::now();
        run(&mut timer, TimerCommand::StartCountdown { seconds: 30 }, t0);
        let paused = run(&mut timer, TimerCommand::Pause, t0 + SEC * 10);
        let view = paused.view.expect("paused");
        assert!(!view.running);
        assert_eq!(view.elapsed_ms, 10_000);

        // Paused time does not count, and nothing is due.
        assert_eq!(timer.next_deadline(t0 + SEC * 100), None);
        assert_eq!(timer.advance(t0 + SEC * 100), None);
        assert_eq!(timer.view(t0 + SEC * 100), Some(view));

        run(&mut timer, TimerCommand::Resume, t0 + SEC * 100);
        assert_eq!(timer.next_deadline(t0 + SEC * 100), Some(SEC * 20));
        assert!(timer.advance(t0 + SEC * 120).is_some());
    }

    #[test]
    fn repeated_pause_or_resume_changes_nothing() {
        let mut timer = Timer::default();
        let t0 = Instant::now();
        assert_eq!(timer.apply(TimerCommand::Pause, t0), Ok(None));
        assert_eq!(timer.apply(TimerCommand::Cancel, t0), Ok(None));
        run(&mut timer, TimerCommand::StartStopwatch, t0);
        assert_eq!(timer.apply(TimerCommand::Resume, t0), Ok(None));
        run(&mut timer, TimerCommand::Pause, t0);
        assert_eq!(timer.apply(TimerCommand::Pause, t0), Ok(None));
        assert_eq!(timer.apply(TimerCommand::Skip, t0), Ok(None));
    }

    #[test]
    fn toggle_pause_switches_both_ways() {
        let mut timer = Timer::default();
        let t0 = Instant::now();
        run(&mut timer, TimerCommand::StartStopwatch, t0);
        let paused = run(&mut timer, TimerCommand::TogglePause, t0 + SEC);
        assert_eq!(paused.view.map(|v| v.running), Some(false));
        let resumed = run(&mut timer, TimerCommand::TogglePause, t0 + SEC * 5);
        assert_eq!(resumed.view.map(|v| v.running), Some(true));
        assert_eq!(timer.view(t0 + SEC * 6).map(|v| v.elapsed_ms), Some(2_000));
    }

    #[test]
    fn stopwatch_counts_up_without_deadline() {
        let mut timer = Timer::default();
        let t0 = Instant::now();
        let view = run(&mut timer, TimerCommand::StartStopwatch, t0)
            .view
            .expect("running");
        assert_eq!(view.mode, TimerMode::Stopwatch);
        assert_eq!(view.duration_ms, None);
        assert_eq!(timer.next_deadline(t0 + SEC * 3600), None);
        assert_eq!(timer.advance(t0 + SEC * 3600), None);
        assert_eq!(
            timer.view(t0 + SEC * 3600).map(|v| v.elapsed_ms),
            Some(3_600_000)
        );
    }

    #[test]
    fn starting_replaces_the_running_timer() {
        let mut timer = Timer::default();
        let t0 = Instant::now();
        run(&mut timer, TimerCommand::StartStopwatch, t0);
        let view = run(&mut timer, TimerCommand::StartPomodoro, t0 + SEC * 7)
            .view
            .expect("running");
        assert_eq!(view.mode, TimerMode::Pomodoro);
        assert_eq!(view.elapsed_ms, 0);
    }

    #[test]
    fn cancel_clears_the_timer() {
        let mut timer = Timer::default();
        let t0 = Instant::now();
        run(&mut timer, TimerCommand::StartCountdown { seconds: 5 }, t0);
        let cleared = run(&mut timer, TimerCommand::Cancel, t0 + SEC);
        assert_eq!(cleared.view, None);
        assert_eq!(cleared.alert, None);
        assert_eq!(timer.next_deadline(t0 + SEC * 10), None);
    }

    #[test]
    fn pomodoro_cycles_through_phases() {
        let mut timer = short_cycle();
        let mut now = Instant::now();
        let first = run(&mut timer, TimerCommand::StartPomodoro, now);
        assert_eq!(phase_of(Some(first)), Some((PomodoroPhase::Focus, 1)));
        assert_eq!(first.view.and_then(|v| v.rounds), Some(2));

        let expected = [
            (SEC * 10, PomodoroPhase::ShortBreak, 1),
            (SEC * 2, PomodoroPhase::Focus, 2),
            (SEC * 10, PomodoroPhase::LongBreak, 2),
            (SEC * 5, PomodoroPhase::Focus, 1),
        ];
        for (wait, phase, round) in expected {
            assert_eq!(timer.next_deadline(now), Some(wait));
            now += wait;
            let change = timer.advance(now);
            assert_eq!(change.and_then(|c| c.alert), Some(phase.into()));
            assert_eq!(phase_of(change), Some((phase, round)));
            assert_eq!(change.and_then(|c| c.view).map(|v| v.elapsed_ms), Some(0));
        }
    }

    #[test]
    fn late_wake_starts_one_phase_from_now() {
        let mut timer = short_cycle();
        let t0 = Instant::now();
        run(&mut timer, TimerCommand::StartPomodoro, t0);
        // Asleep through several phases' worth of time.
        let woke = t0 + SEC * 60;
        let change = timer.advance(woke).expect("due");
        assert_eq!(change.alert, Some(TimerAlert::ShortBreak));
        assert_eq!(timer.next_deadline(woke), Some(SEC * 2));
        assert_eq!(timer.advance(woke), None);
    }

    #[test]
    fn skip_starts_the_next_phase_without_alert() {
        let mut timer = short_cycle();
        let t0 = Instant::now();
        run(&mut timer, TimerCommand::StartPomodoro, t0);
        let skipped = timer
            .apply(TimerCommand::Skip, t0 + SEC * 3)
            .expect("valid");
        assert_eq!(phase_of(skipped), Some((PomodoroPhase::ShortBreak, 1)));
        assert_eq!(skipped.and_then(|c| c.alert), None);
        assert_eq!(timer.next_deadline(t0 + SEC * 3), Some(SEC * 2));
    }

    #[test]
    fn skip_while_paused_stays_paused() {
        let mut timer = short_cycle();
        let t0 = Instant::now();
        run(&mut timer, TimerCommand::StartPomodoro, t0);
        run(&mut timer, TimerCommand::Pause, t0 + SEC);
        let skipped = timer
            .apply(TimerCommand::Skip, t0 + SEC * 2)
            .expect("valid");
        let view = skipped.and_then(|c| c.view).expect("paused");
        assert!(!view.running);
        assert_eq!(view.elapsed_ms, 0);
        assert_eq!(timer.next_deadline(t0 + SEC * 50), None);
    }

    #[test]
    fn zero_rounds_counts_as_one() {
        let mut timer = Timer::new(PomodoroConfig {
            rounds: 0,
            ..PomodoroConfig::default()
        });
        let t0 = Instant::now();
        run(&mut timer, TimerCommand::StartPomodoro, t0);
        let change = timer.apply(TimerCommand::Skip, t0).expect("valid");
        assert_eq!(phase_of(change), Some((PomodoroPhase::LongBreak, 1)));
    }

    #[test]
    fn new_lengths_wait_for_the_next_cycle() {
        let mut timer = short_cycle();
        let t0 = Instant::now();
        run(&mut timer, TimerCommand::StartPomodoro, t0);
        let length = |timer: &Timer| timer.view(t0).and_then(|view| view.duration_ms);
        timer.set_pomodoro(PomodoroConfig {
            focus: SEC,
            ..PomodoroConfig::default()
        });
        assert_eq!(length(&timer), Some(10_000), "the round under way");
        assert_eq!(timer.advance(t0 + SEC * 2), None, "not cut short");
        run(&mut timer, TimerCommand::StartPomodoro, t0);
        assert_eq!(length(&timer), Some(1_000));
    }

    #[test]
    fn new_lengths_reach_a_timer_that_keeps_running() {
        let mut timer = short_cycle();
        let mut now = Instant::now();
        run(&mut timer, TimerCommand::StartPomodoro, now);
        timer.set_pomodoro(PomodoroConfig {
            focus: SEC * 20,
            short_break: SEC * 3,
            long_break: SEC * 6,
            rounds: 1,
        });

        let expected = [
            // The rest of the cycle under way keeps its lengths and rounds.
            (SEC * 10, PomodoroPhase::ShortBreak, 1),
            (SEC * 2, PomodoroPhase::Focus, 2),
            (SEC * 10, PomodoroPhase::LongBreak, 2),
            // The next one uses the new ones.
            (SEC * 5, PomodoroPhase::Focus, 1),
            (SEC * 20, PomodoroPhase::LongBreak, 1),
            (SEC * 6, PomodoroPhase::Focus, 1),
        ];
        for (wait, phase, round) in expected {
            assert_eq!(timer.next_deadline(now), Some(wait));
            now += wait;
            assert_eq!(phase_of(timer.advance(now)), Some((phase, round)));
        }
    }

    #[test]
    fn elapsed_never_exceeds_the_period() {
        let mut timer = Timer::default();
        let t0 = Instant::now();
        run(&mut timer, TimerCommand::StartCountdown { seconds: 2 }, t0);
        let view = timer.view(t0 + SEC * 5).expect("not advanced yet");
        assert_eq!(view.elapsed_ms, 2_000);
    }

    #[test]
    fn parses_commands_from_the_ui() {
        let parse = |s: &str| serde_json::from_str::<TimerCommand>(s).ok();
        assert_eq!(
            parse(r#"{"type":"startCountdown","seconds":300}"#),
            Some(TimerCommand::StartCountdown { seconds: 300 })
        );
        assert_eq!(
            parse(r#"{"type":"togglePause"}"#),
            Some(TimerCommand::TogglePause)
        );
        assert_eq!(parse(r#"{"type":"startCountdown"}"#), None);
        assert_eq!(parse(r#"{"type":"startCountdown","seconds":-1}"#), None);
        assert_eq!(parse(r#"{"type":"explode"}"#), None);
    }

    #[test]
    fn serializes_for_the_ui() {
        let mut timer = short_cycle();
        let t0 = Instant::now();
        run(&mut timer, TimerCommand::StartPomodoro, t0);
        let json = serde_json::to_value(timer.view(t0 + SEC)).expect("serialize");
        assert_eq!(
            json,
            serde_json::json!({
                "mode": "pomodoro",
                "running": true,
                "elapsedMs": 1000,
                "durationMs": 10000,
                "phase": "focus",
                "round": 1,
                "rounds": 2,
            })
        );
        let alert = serde_json::to_value(TimerAlert::LongBreak).expect("serialize");
        assert_eq!(alert, "longBreak");
        let finished = serde_json::to_value(TimerAlert::Finished).expect("serialize");
        assert_eq!(finished, "finished");
    }
}
