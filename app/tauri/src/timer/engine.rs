//! The timer engine: a pure state machine with no Tauri or clock dependencies.
//!
//! Every method takes the current time in milliseconds since the Unix epoch, so the
//! engine can be driven by the real clock in the app and by a fake clock in tests.
//! Time left is derived from an end timestamp (`ends_at_ms`) instead of being
//! decremented on each tick, so a late or missed tick never makes the timer drift.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Phase {
    StayFocus,
    ShortBreak,
    LongBreak,
    SpecialBreak,
}

impl Phase {
    pub fn as_str(&self) -> &'static str {
        match self {
            Phase::StayFocus => "STAY_FOCUS",
            Phase::ShortBreak => "SHORT_BREAK",
            Phase::LongBreak => "LONG_BREAK",
            Phase::SpecialBreak => "SPECIAL_BREAK",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecialBreak {
    /// Local time of day the break starts, as "HH:MM".
    pub from_time: String,
    /// Length of the break in minutes.
    pub duration: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerConfig {
    /// Lengths in minutes, as the settings screen stores them.
    pub stay_focus: u32,
    pub short_break: u32,
    pub long_break: u32,
    pub session_rounds: u32,
    pub auto_start_work_time: bool,
    #[serde(default)]
    pub special_breaks: Vec<SpecialBreak>,
}

impl Default for TimerConfig {
    fn default() -> Self {
        Self {
            stay_focus: 25,
            short_break: 5,
            long_break: 15,
            session_rounds: 4,
            auto_start_work_time: false,
            special_breaks: Vec::new(),
        }
    }
}

impl TimerConfig {
    fn minutes_for(&self, phase: Phase) -> Option<u32> {
        match phase {
            Phase::StayFocus => Some(self.stay_focus),
            Phase::ShortBreak => Some(self.short_break),
            Phase::LongBreak => Some(self.long_break),
            Phase::SpecialBreak => None,
        }
    }
}

/// How a phase ended, as stored in the session log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    /// Ran to the end.
    Completed,
    /// Ended early with Skip, or interrupted by a special break.
    Skipped,
    /// Restarted with Reset, or cut short by a settings change or a round reset.
    Reset,
}

impl Outcome {
    pub fn as_str(&self) -> &'static str {
        match self {
            Outcome::Completed => "completed",
            Outcome::Skipped => "skipped",
            Outcome::Reset => "reset",
        }
    }
}

/// One phase that has ended, ready to be written to the session log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRecord {
    pub phase: Phase,
    pub round: u32,
    /// When the phase was first started, in ms since the epoch.
    pub started_at_ms: i64,
    pub ended_at_ms: i64,
    /// Planned length in seconds.
    pub planned_secs: i64,
    /// Time the timer actually ran during this phase, pauses excluded, in seconds.
    pub actual_secs: i64,
    pub outcome: Outcome,
}

/// What the user interface needs to draw the timer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub phase: Phase,
    pub round: u32,
    pub session_rounds: u32,
    pub playing: bool,
    /// Phase length in ms.
    pub duration_ms: i64,
    /// Time left in ms, never below zero.
    pub remaining_ms: i64,
    /// When the phase will end if left running, in ms since the epoch.
    pub ends_at_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum EngineEvent {
    /// A phase ended on its own (not by Skip or Reset).
    PhaseCompleted { completed: Phase, next: Phase },
    /// A special break began because its time of day arrived.
    SpecialBreakStarted { minutes: u32 },
}

#[derive(Debug, Default)]
pub struct TickResult {
    pub events: Vec<EngineEvent>,
    pub records: Vec<SessionRecord>,
}

const MINUTE_MS: i64 = 60_000;

#[derive(Debug, Clone)]
pub struct Engine {
    config: TimerConfig,
    phase: Phase,
    round: u32,
    duration_ms: i64,
    /// Time left when paused. Ignored while running.
    remaining_ms: i64,
    /// Set while running.
    ends_at_ms: Option<i64>,
    /// When the current phase was first started; None until Play is pressed.
    phase_started_at_ms: Option<i64>,
    /// Running time already banked from earlier play spans of this phase.
    banked_run_ms: i64,
    /// Start of the current play span.
    run_started_at_ms: Option<i64>,
    /// The "HH:MM" of the last special break started, so it fires once.
    last_special_trigger: Option<String>,
}

impl Engine {
    pub fn new(config: TimerConfig) -> Self {
        let duration_ms = config.stay_focus as i64 * MINUTE_MS;
        Self {
            config,
            phase: Phase::StayFocus,
            round: 1,
            duration_ms,
            remaining_ms: duration_ms,
            ends_at_ms: None,
            phase_started_at_ms: None,
            banked_run_ms: 0,
            run_started_at_ms: None,
            last_special_trigger: None,
        }
    }

    pub fn config(&self) -> &TimerConfig {
        &self.config
    }

    pub fn is_playing(&self) -> bool {
        self.ends_at_ms.is_some()
    }

    pub fn remaining_ms(&self, now_ms: i64) -> i64 {
        match self.ends_at_ms {
            Some(ends) => (ends - now_ms).max(0),
            None => self.remaining_ms.max(0),
        }
    }

    pub fn snapshot(&self, now_ms: i64) -> Snapshot {
        Snapshot {
            phase: self.phase,
            round: self.round,
            session_rounds: self.config.session_rounds,
            playing: self.is_playing(),
            duration_ms: self.duration_ms,
            remaining_ms: self.remaining_ms(now_ms),
            ends_at_ms: self.ends_at_ms,
        }
    }

    pub fn play(&mut self, now_ms: i64) {
        if self.is_playing() {
            return;
        }
        if self.phase_started_at_ms.is_none() {
            self.phase_started_at_ms = Some(now_ms);
        }
        self.ends_at_ms = Some(now_ms + self.remaining_ms.max(0));
        self.run_started_at_ms = Some(now_ms);
    }

    pub fn pause(&mut self, now_ms: i64) {
        if let Some(ends) = self.ends_at_ms.take() {
            self.remaining_ms = (ends - now_ms).max(0);
            self.bank_run_time(now_ms);
        }
    }

    pub fn toggle(&mut self, now_ms: i64) {
        if self.is_playing() {
            self.pause(now_ms);
        } else {
            self.play(now_ms);
        }
    }

    /// Restart the current phase from its full length; keeps playing if it was.
    pub fn reset(&mut self, now_ms: i64) -> Option<SessionRecord> {
        let record = self.close_phase(now_ms, Outcome::Reset);
        let was_playing = self.is_playing();
        let duration = self.duration_ms;
        self.enter_phase(self.phase, duration, was_playing, now_ms);
        record
    }

    /// Go back to round 1 of focus, as clicking the round counter does.
    pub fn reset_rounds(&mut self, now_ms: i64) -> Option<SessionRecord> {
        let record = self.close_phase(now_ms, Outcome::Reset);
        let was_playing = self.is_playing();
        self.round = 1;
        let duration = self.minutes_ms(Phase::StayFocus);
        self.enter_phase(Phase::StayFocus, duration, was_playing, now_ms);
        record
    }

    /// End the current phase early and move on. Skip always starts the next phase.
    pub fn skip(&mut self, now_ms: i64) -> Option<SessionRecord> {
        let record = self.close_phase(now_ms, Outcome::Skipped);
        let next = self.advance();
        let duration = self.minutes_ms(next);
        self.enter_phase(next, duration, true, now_ms);
        record
    }

    /// Apply new settings. If the current phase's length changed, the phase
    /// restarts with the new length, as the settings screen always did.
    pub fn set_config(&mut self, config: TimerConfig, now_ms: i64) -> Option<SessionRecord> {
        let old_minutes = self.config.minutes_for(self.phase);
        self.config = config;
        let new_minutes = self.config.minutes_for(self.phase);
        if new_minutes.is_some() && new_minutes != old_minutes {
            let record = self.close_phase(now_ms, Outcome::Reset);
            let was_playing = self.is_playing();
            let duration = self.minutes_ms(self.phase);
            self.enter_phase(self.phase, duration, was_playing, now_ms);
            return record;
        }
        None
    }

    /// Advance the clock. `local_hhmm` is the local time of day as "HH:MM",
    /// used to start special breaks.
    pub fn tick(&mut self, now_ms: i64, local_hhmm: &str) -> TickResult {
        let mut result = TickResult::default();
        if !self.is_playing() {
            return result;
        }

        if self.phase != Phase::SpecialBreak
            && self.last_special_trigger.as_deref() != Some(local_hhmm)
        {
            let due = self
                .config
                .special_breaks
                .iter()
                .find(|b| b.from_time == local_hhmm && b.duration > 0)
                .cloned();
            if let Some(special) = due {
                self.last_special_trigger = Some(local_hhmm.to_string());
                if let Some(record) = self.close_phase(now_ms, Outcome::Skipped) {
                    result.records.push(record);
                }
                self.enter_phase(
                    Phase::SpecialBreak,
                    special.duration as i64 * MINUTE_MS,
                    true,
                    now_ms,
                );
                result.events.push(EngineEvent::SpecialBreakStarted {
                    minutes: special.duration,
                });
                return result;
            }
        }

        if self.remaining_ms(now_ms) > 0 {
            return result;
        }

        // The phase ran out. Close it at its planned end, not at the late tick.
        let ended_at = self.ends_at_ms.unwrap_or(now_ms).min(now_ms);
        if let Some(record) = self.close_phase(ended_at, Outcome::Completed) {
            result.records.push(record);
        }
        let completed = self.phase;
        let next = self.advance();
        let keep_playing = match next {
            Phase::StayFocus => self.config.auto_start_work_time,
            _ => true,
        };
        let duration = self.minutes_ms(next);
        self.enter_phase(next, duration, keep_playing, now_ms);
        result
            .events
            .push(EngineEvent::PhaseCompleted { completed, next });
        result
    }

    /// Moves `phase` and `round` to what follows the current phase and returns it.
    fn advance(&mut self) -> Phase {
        let next = match self.phase {
            Phase::StayFocus if self.round < self.config.session_rounds => Phase::ShortBreak,
            Phase::StayFocus => Phase::LongBreak,
            Phase::ShortBreak => {
                self.round += 1;
                Phase::StayFocus
            }
            Phase::LongBreak => {
                self.round = 1;
                Phase::StayFocus
            }
            Phase::SpecialBreak => Phase::StayFocus,
        };
        self.phase = next;
        next
    }

    fn minutes_ms(&self, phase: Phase) -> i64 {
        self.config.minutes_for(phase).unwrap_or(0) as i64 * MINUTE_MS
    }

    fn enter_phase(&mut self, phase: Phase, duration_ms: i64, playing: bool, now_ms: i64) {
        self.phase = phase;
        self.duration_ms = duration_ms;
        self.remaining_ms = duration_ms;
        self.ends_at_ms = None;
        self.phase_started_at_ms = None;
        self.banked_run_ms = 0;
        self.run_started_at_ms = None;
        if playing {
            self.play(now_ms);
        }
    }

    fn bank_run_time(&mut self, now_ms: i64) {
        if let Some(start) = self.run_started_at_ms.take() {
            self.banked_run_ms += (now_ms - start).max(0);
        }
    }

    /// Builds the log record for the phase being left, if it was ever started.
    /// Leaves the running state untouched so callers can read `is_playing()`.
    fn close_phase(&mut self, ended_at_ms: i64, outcome: Outcome) -> Option<SessionRecord> {
        let started = self.phase_started_at_ms?;
        let mut run_ms = self.banked_run_ms;
        if let Some(start) = self.run_started_at_ms {
            run_ms += (ended_at_ms - start).max(0);
        }
        Some(SessionRecord {
            phase: self.phase,
            round: self.round,
            started_at_ms: started,
            ended_at_ms,
            planned_secs: self.duration_ms / 1000,
            actual_secs: run_ms / 1000,
            outcome,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: i64 = 1_700_000_000_000;

    fn config() -> TimerConfig {
        TimerConfig {
            stay_focus: 25,
            short_break: 5,
            long_break: 15,
            session_rounds: 2,
            auto_start_work_time: false,
            special_breaks: vec![],
        }
    }

    fn min(m: i64) -> i64 {
        m * MINUTE_MS
    }

    #[test]
    fn starts_paused_on_focus_round_one() {
        let e = Engine::new(config());
        let s = e.snapshot(T0);
        assert_eq!(s.phase, Phase::StayFocus);
        assert_eq!(s.round, 1);
        assert!(!s.playing);
        assert_eq!(s.remaining_ms, min(25));
    }

    #[test]
    fn counts_down_from_the_end_time() {
        let mut e = Engine::new(config());
        e.play(T0);
        assert_eq!(e.remaining_ms(T0 + 90_500), min(25) - 90_500);
    }

    #[test]
    fn pause_freezes_time_left() {
        let mut e = Engine::new(config());
        e.play(T0);
        e.pause(T0 + min(10));
        assert_eq!(e.remaining_ms(T0 + min(20)), min(15));
        e.play(T0 + min(20));
        assert_eq!(e.remaining_ms(T0 + min(21)), min(14));
    }

    #[test]
    fn focus_ends_into_short_break_and_keeps_running() {
        let mut e = Engine::new(config());
        e.play(T0);
        let r = e.tick(T0 + min(25), "09:25");
        assert_eq!(
            r.events,
            vec![EngineEvent::PhaseCompleted {
                completed: Phase::StayFocus,
                next: Phase::ShortBreak
            }]
        );
        assert_eq!(r.records.len(), 1);
        assert_eq!(r.records[0].outcome, Outcome::Completed);
        assert_eq!(r.records[0].actual_secs, 25 * 60);
        let s = e.snapshot(T0 + min(25));
        assert_eq!(s.phase, Phase::ShortBreak);
        assert!(s.playing);
        assert_eq!(s.remaining_ms, min(5));
    }

    #[test]
    fn a_late_tick_records_the_planned_end() {
        let mut e = Engine::new(config());
        e.play(T0);
        let r = e.tick(T0 + min(30), "09:30");
        assert_eq!(r.records[0].ended_at_ms, T0 + min(25));
        assert_eq!(r.records[0].actual_secs, 25 * 60);
    }

    #[test]
    fn short_break_ends_into_next_round_paused_without_auto_start() {
        let mut e = Engine::new(config());
        e.play(T0);
        e.tick(T0 + min(25), "x");
        e.tick(T0 + min(30), "x");
        let s = e.snapshot(T0 + min(30));
        assert_eq!(s.phase, Phase::StayFocus);
        assert_eq!(s.round, 2);
        assert!(!s.playing);
    }

    #[test]
    fn auto_start_keeps_focus_running() {
        let mut c = config();
        c.auto_start_work_time = true;
        let mut e = Engine::new(c);
        e.play(T0);
        e.tick(T0 + min(25), "x");
        e.tick(T0 + min(30), "x");
        assert!(e.is_playing());
    }

    #[test]
    fn last_round_goes_to_long_break_then_round_one() {
        let mut e = Engine::new(config());
        e.play(T0);
        e.tick(T0 + min(25), "x"); // focus 1 -> short
        e.tick(T0 + min(30), "x"); // short -> focus 2 (paused)
        e.play(T0 + min(30));
        e.tick(T0 + min(55), "x"); // focus 2 -> long
        assert_eq!(e.snapshot(T0 + min(55)).phase, Phase::LongBreak);
        e.tick(T0 + min(70), "x"); // long -> focus 1
        let s = e.snapshot(T0 + min(70));
        assert_eq!((s.phase, s.round), (Phase::StayFocus, 1));
    }

    #[test]
    fn skip_moves_on_starts_playing_and_logs_skipped() {
        let mut e = Engine::new(config());
        e.play(T0);
        let rec = e.skip(T0 + min(3)).unwrap();
        assert_eq!(rec.outcome, Outcome::Skipped);
        assert_eq!(rec.actual_secs, 180);
        let s = e.snapshot(T0 + min(3));
        assert_eq!(s.phase, Phase::ShortBreak);
        assert!(s.playing);
    }

    #[test]
    fn skip_before_starting_logs_nothing() {
        let mut e = Engine::new(config());
        assert!(e.skip(T0).is_none());
        assert!(e.is_playing());
    }

    #[test]
    fn actual_time_excludes_pauses() {
        let mut e = Engine::new(config());
        e.play(T0);
        e.pause(T0 + min(5));
        e.play(T0 + min(15));
        let rec = e.skip(T0 + min(20)).unwrap();
        assert_eq!(rec.actual_secs, 10 * 60);
        assert_eq!(rec.started_at_ms, T0);
    }

    #[test]
    fn reset_restarts_phase_and_keeps_play_state() {
        let mut e = Engine::new(config());
        e.play(T0);
        let rec = e.reset(T0 + min(4)).unwrap();
        assert_eq!(rec.outcome, Outcome::Reset);
        assert!(e.is_playing());
        assert_eq!(e.remaining_ms(T0 + min(4)), min(25));
    }

    #[test]
    fn reset_rounds_returns_to_focus_round_one() {
        let mut e = Engine::new(config());
        e.play(T0);
        e.tick(T0 + min(25), "x");
        e.reset_rounds(T0 + min(26));
        let s = e.snapshot(T0 + min(26));
        assert_eq!((s.phase, s.round), (Phase::StayFocus, 1));
        assert_eq!(s.remaining_ms, min(25));
    }

    #[test]
    fn changing_the_current_phase_length_restarts_it() {
        let mut e = Engine::new(config());
        let mut c = config();
        c.stay_focus = 50;
        assert!(e.set_config(c, T0).is_none());
        assert_eq!(e.remaining_ms(T0), min(50));
    }

    #[test]
    fn changing_another_phase_length_leaves_current_alone() {
        let mut e = Engine::new(config());
        e.play(T0);
        let mut c = config();
        c.short_break = 10;
        e.set_config(c, T0 + min(1));
        assert_eq!(e.remaining_ms(T0 + min(1)), min(24));
    }

    #[test]
    fn special_break_starts_at_its_time_once() {
        let mut c = config();
        c.special_breaks = vec![SpecialBreak {
            from_time: "12:00".into(),
            duration: 30,
        }];
        let mut e = Engine::new(c);
        e.play(T0);
        let r = e.tick(T0 + 1000, "12:00");
        assert_eq!(
            r.events,
            vec![EngineEvent::SpecialBreakStarted { minutes: 30 }]
        );
        assert_eq!(r.records[0].outcome, Outcome::Skipped);
        assert_eq!(e.snapshot(T0 + 1000).phase, Phase::SpecialBreak);
        // Leaving the break returns to focus, and the break does not start
        // again while the clock still reads the same minute.
        e.skip(T0 + 2000);
        let r = e.tick(T0 + 3000, "12:00");
        assert!(r.events.is_empty());
        let s = e.snapshot(T0 + 3000);
        assert_eq!((s.phase, s.round), (Phase::StayFocus, 1));
    }

    #[test]
    fn special_break_needs_the_timer_running() {
        let mut c = config();
        c.special_breaks = vec![SpecialBreak {
            from_time: "12:00".into(),
            duration: 30,
        }];
        let mut e = Engine::new(c);
        assert!(e.tick(T0, "12:00").events.is_empty());
    }
}
