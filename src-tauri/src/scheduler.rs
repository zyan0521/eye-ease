use crate::config::{AppConfig, ReminderMode};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BreakKind {
    Eye,
    Rest,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderEvent {
    pub kind: BreakKind,
    pub mode: ReminderMode,
    pub duration_seconds: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchedulerSnapshot {
    pub eye_remaining_seconds: u32,
    pub rest_remaining_seconds: u32,
    pub eye_enabled: bool,
    pub rest_enabled: bool,
    pub temp_paused_remaining_seconds: u32,
    pub paused_by_fullscreen: bool,
    pub active_reminder: Option<ReminderEvent>,
}

/// Pure, deterministic dual-track break scheduler driven by absolute epoch seconds.
/// Survives OS sleep/hibernate without dumping overdue reminders.
#[derive(Debug, Clone)]
pub struct BreakScheduler {
    eye_due_at: Option<i64>,
    rest_due_at: Option<i64>,
    temp_pause_until: Option<i64>,
    last_tick_at: i64,
    was_idle_reset: bool,
    paused_by_fullscreen: bool,
    active_reminder: Option<ReminderEvent>,
}

/// Merge threshold: if a rest break is due within 2 minutes of an eye break, let rest take over.
const MERGE_WINDOW_SECS: i64 = 120;
/// Sleep/hibernate jump threshold: if wall clock jumps forward > 90s between 1s ticks.
const SLEEP_JUMP_SECS: i64 = 90;

impl BreakScheduler {
    pub fn new(config: &AppConfig, now_secs: i64) -> Self {
        let eye_due_at = if config.eye.enabled {
            Some(now_secs + (config.eye.interval_minutes as i64) * 60)
        } else {
            None
        };
        let rest_due_at = if config.rest.enabled {
            Some(now_secs + (config.rest.interval_minutes as i64) * 60)
        } else {
            None
        };
        Self {
            eye_due_at,
            rest_due_at,
            temp_pause_until: None,
            last_tick_at: now_secs,
            was_idle_reset: false,
            paused_by_fullscreen: false,
            active_reminder: None,
        }
    }

    /// Reconcile timers when user updates config (toggling tracks or changing intervals).
    pub fn apply_config(&mut self, old: &AppConfig, new: &AppConfig, now_secs: i64) {
        if !new.eye.enabled {
            self.eye_due_at = None;
        } else if !old.eye.enabled || old.eye.interval_minutes != new.eye.interval_minutes {
            self.eye_due_at = Some(now_secs + (new.eye.interval_minutes as i64) * 60);
        }

        if !new.rest.enabled {
            self.rest_due_at = None;
        } else if !old.rest.enabled || old.rest.interval_minutes != new.rest.interval_minutes {
            self.rest_due_at = Some(now_secs + (new.rest.interval_minutes as i64) * 60);
        }
    }

    pub fn set_temp_pause(&mut self, duration_minutes: Option<u32>, now_secs: i64) {
        self.temp_pause_until = duration_minutes.map(|m| now_secs + (m as i64) * 60);
    }

    pub fn is_temp_paused(&self, now_secs: i64) -> bool {
        self.temp_pause_until.is_some_and(|until| now_secs < until)
    }

    pub fn reset_all(&mut self, config: &AppConfig, now_secs: i64) {
        self.eye_due_at = if config.eye.enabled {
            Some(now_secs + (config.eye.interval_minutes as i64) * 60)
        } else {
            None
        };
        self.rest_due_at = if config.rest.enabled {
            Some(now_secs + (config.rest.interval_minutes as i64) * 60)
        } else {
            None
        };
        self.active_reminder = None;
    }

    /// Called when user completes or skips a reminder. Reschedules the next cycle cleanly.
    pub fn finish_reminder(&mut self, kind: BreakKind, config: &AppConfig, now_secs: i64) {
        self.active_reminder = None;
        match kind {
            BreakKind::Eye => {
                if config.eye.enabled {
                    self.eye_due_at = Some(now_secs + (config.eye.interval_minutes as i64) * 60);
                }
            }
            BreakKind::Rest => {
                if config.rest.enabled {
                    self.rest_due_at = Some(now_secs + (config.rest.interval_minutes as i64) * 60);
                }
                // After a full rest break, also refresh the eye break cycle.
                if config.eye.enabled {
                    self.eye_due_at = Some(now_secs + (config.eye.interval_minutes as i64) * 60);
                }
            }
        }
    }

    /// Advance the scheduler by one tick. Returns `Some(ReminderEvent)` when a reminder should fire.
    pub fn tick(
        &mut self,
        config: &AppConfig,
        now_secs: i64,
        idle_secs: u64,
        is_fullscreen: bool,
    ) -> Option<ReminderEvent> {
        let elapsed = (now_secs - self.last_tick_at).max(0);
        self.last_tick_at = now_secs;

        // 1. OS Sleep / Hibernate recovery: never dump overdue reminders on wake.
        if elapsed > SLEEP_JUMP_SECS {
            self.reset_all(config, now_secs);
            return None;
        }

        // 2. Clear expired temporary DND pause.
        if let Some(until) = self.temp_pause_until {
            if now_secs >= until {
                self.temp_pause_until = None;
            }
        }

        // 3. While an active reminder is on screen, freeze background countdowns.
        if self.active_reminder.is_some() {
            self.shift_due_times(elapsed);
            return None;
        }

        // 4. Temporary DND pause freezes countdowns.
        if self.is_temp_paused(now_secs) {
            self.shift_due_times(elapsed);
            return None;
        }

        // 5. Idle auto-reset: if user is away >= threshold, reset timers on return.
        if config.idle_reset_enabled {
            let threshold = (config.idle_reset_minutes as u64) * 60;
            if idle_secs >= threshold {
                self.was_idle_reset = true;
                self.reset_all(config, now_secs);
                return None;
            } else if self.was_idle_reset {
                self.was_idle_reset = false;
                self.reset_all(config, now_secs);
                return None;
            }
        }

        // 6. Fullscreen auto-pause.
        self.paused_by_fullscreen = config.pause_on_fullscreen && is_fullscreen;
        if self.paused_by_fullscreen {
            self.shift_due_times(elapsed);
            return None;
        }

        // 7. Check due timers (Rest takes priority if both due or within MERGE_WINDOW_SECS).
        let rest_due = self.rest_due_at.is_some_and(|t| now_secs >= t);
        let eye_due = self.eye_due_at.is_some_and(|t| now_secs >= t);

        if rest_due {
            let ev = ReminderEvent {
                kind: BreakKind::Rest,
                mode: config.rest.mode,
                duration_seconds: config.rest.duration_seconds,
            };
            self.active_reminder = Some(ev.clone());
            return Some(ev);
        }

        if eye_due {
            // Smart collision avoidance: if Rest is coming up within 2 minutes, skip Eye and let Rest handle it.
            if let Some(rest_at) = self.rest_due_at {
                if rest_at - now_secs <= MERGE_WINDOW_SECS {
                    self.eye_due_at = Some(now_secs + (config.eye.interval_minutes as i64) * 60);
                    return None;
                }
            }
            let ev = ReminderEvent {
                kind: BreakKind::Eye,
                mode: config.eye.mode,
                duration_seconds: config.eye.duration_seconds,
            };
            self.active_reminder = Some(ev.clone());
            return Some(ev);
        }

        None
    }

    fn shift_due_times(&mut self, delta: i64) {
        if delta <= 0 {
            return;
        }
        if let Some(t) = self.eye_due_at.as_mut() {
            *t += delta;
        }
        if let Some(t) = self.rest_due_at.as_mut() {
            *t += delta;
        }
    }

    pub fn snapshot(&self, config: &AppConfig, now_secs: i64) -> SchedulerSnapshot {
        let eye_rem = self
            .eye_due_at
            .map(|t| (t - now_secs).max(0) as u32)
            .unwrap_or(0);
        let rest_rem = self
            .rest_due_at
            .map(|t| (t - now_secs).max(0) as u32)
            .unwrap_or(0);
        let temp_rem = self
            .temp_pause_until
            .map(|t| (t - now_secs).max(0) as u32)
            .unwrap_or(0);

        SchedulerSnapshot {
            eye_remaining_seconds: eye_rem,
            rest_remaining_seconds: rest_rem,
            eye_enabled: config.eye.enabled,
            rest_enabled: config.rest.enabled,
            temp_paused_remaining_seconds: temp_rem,
            paused_by_fullscreen: self.paused_by_fullscreen,
            active_reminder: self.active_reminder.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eye_and_rest_fire_at_configured_intervals() {
        let cfg = AppConfig::default(); // eye 20m, rest 60m
        let start = 1_000_000;
        let mut sched = BreakScheduler::new(&cfg, start);

        // Advance 19m 59s in 1s ticks -> no reminder yet
        for s in 1..=1199 {
            assert!(sched.tick(&cfg, start + s, 0, false).is_none());
        }
        // 20m 00s -> eye fires
        let ev = sched.tick(&cfg, start + 1200, 0, false).expect("eye should fire");
        assert_eq!(ev.kind, BreakKind::Eye);
        assert_eq!(ev.mode, ReminderMode::Toast);

        // Finish eye break -> next eye is +20m
        sched.finish_reminder(BreakKind::Eye, &cfg, start + 1220);
        let snap = sched.snapshot(&cfg, start + 1220);
        assert_eq!(snap.eye_remaining_seconds, 1200);
    }

    #[test]
    fn merges_eye_break_when_rest_is_within_two_minutes() {
        let mut cfg = AppConfig::default();
        cfg.eye.interval_minutes = 20;
        cfg.rest.interval_minutes = 21; // 60s after eye
        let start = 10_000;
        let mut sched = BreakScheduler::new(&cfg, start);

        // Advance to 20m: eye is due, but rest is only 60s away -> eye should be silently merged
        for s in 1..=1200 {
            assert!(sched.tick(&cfg, start + s, 0, false).is_none());
        }
        // Advance 59s more -> still waiting for rest
        for s in 1201..=1259 {
            assert!(sched.tick(&cfg, start + s, 0, false).is_none());
        }
        // At 21m, rest fires
        let ev = sched.tick(&cfg, start + 1260, 0, false).expect("rest should fire");
        assert_eq!(ev.kind, BreakKind::Rest);
    }

    #[test]
    fn sleep_wake_jump_resets_without_firing_overdue() {
        let cfg = AppConfig::default();
        let start = 50_000;
        let mut sched = BreakScheduler::new(&cfg, start);

        // Simulate 3-hour laptop sleep
        let after_sleep = start + 3 * 3600;
        assert!(sched.tick(&cfg, after_sleep, 0, false).is_none());
        let snap = sched.snapshot(&cfg, after_sleep);
        assert_eq!(snap.eye_remaining_seconds, 1200);
        assert_eq!(snap.rest_remaining_seconds, 3600);
    }

    #[test]
    fn idle_above_threshold_resets_timers() {
        let cfg = AppConfig::default(); // idle threshold 3m = 180s
        let start = 100_000;
        let mut sched = BreakScheduler::new(&cfg, start);

        // Advance 10 minutes of active work
        let mut t = start;
        for _ in 0..600 {
            t += 1;
            let _ = sched.tick(&cfg, t, 0, false);
        }
        assert_eq!(sched.snapshot(&cfg, t).eye_remaining_seconds, 600);

        // User walks away for 3 minutes (idle = 180s)
        t += 1;
        assert!(sched.tick(&cfg, t, 180, false).is_none());
        assert_eq!(sched.snapshot(&cfg, t).eye_remaining_seconds, 1200);
    }

    #[test]
    fn fullscreen_pauses_countdown() {
        let cfg = AppConfig::default();
        let start = 200_000;
        let mut sched = BreakScheduler::new(&cfg, start);

        // 5 seconds in fullscreen should preserve exact remaining time
        for i in 1..=5 {
            assert!(sched.tick(&cfg, start + i, 0, true).is_none());
        }
        let snap = sched.snapshot(&cfg, start + 5);
        assert!(snap.paused_by_fullscreen);
        assert_eq!(snap.eye_remaining_seconds, 1200);
    }

    #[test]
    fn toggle_track_off_and_on_starts_fresh() {
        let mut cfg = AppConfig::default();
        let start = 300_000;
        let mut sched = BreakScheduler::new(&cfg, start);

        let old = cfg.clone();
        cfg.eye.enabled = false;
        sched.apply_config(&old, &cfg, start + 100);
        assert_eq!(sched.snapshot(&cfg, start + 100).eye_remaining_seconds, 0);

        let old2 = cfg.clone();
        cfg.eye.enabled = true;
        cfg.eye.interval_minutes = 15;
        sched.apply_config(&old2, &cfg, start + 200);
        assert_eq!(sched.snapshot(&cfg, start + 200).eye_remaining_seconds, 900);
    }
}
