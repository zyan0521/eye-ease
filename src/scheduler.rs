use crate::config::{AppConfig, BreakKind, ReminderMode};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReminderEvent {
    pub kind: BreakKind,
    pub mode: ReminderMode,
    pub duration_seconds: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TickResult {
    pub due_event: Option<ReminderEvent>,
    pub temp_pause_just_expired: bool,
    pub dismiss_active_reminder: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchedulerSnapshot {
    pub eye_remaining_seconds: u32,
    pub rest_remaining_seconds: u32,
    pub eye_enabled: bool,
    pub rest_enabled: bool,
    pub manual_paused: bool,
    pub temp_paused_remaining_seconds: u32,
    pub paused_by_fullscreen: bool,
    pub has_active_reminder: bool,
}

/// Strictly independent dual-track break scheduler using absolute epoch seconds.
/// - Eye and Rest timers are 100% independent (no silent merging/swallowing).
/// - Finishing or skipping Rest NEVER resets Eye, and vice versa.
/// - If both expire simultaneously, Rest fires first while Eye waits at 00:00 and fires right after.
#[derive(Debug, Clone)]
pub struct BreakScheduler {
    eye_due_at: Option<i64>,
    rest_due_at: Option<i64>,
    temp_pause_until: Option<i64>,
    last_tick_at: i64,
    manual_paused: bool,
    was_idle_reset: bool,
    paused_by_fullscreen: bool,
    active_reminder: Option<ReminderEvent>,
}

const SLEEP_JUMP_SECS: i64 = 90;

impl BreakScheduler {
    pub fn new(config: &AppConfig, now_secs: i64) -> Self {
        let mut s = Self {
            eye_due_at: None,
            rest_due_at: None,
            temp_pause_until: None,
            last_tick_at: now_secs,
            manual_paused: false,
            was_idle_reset: false,
            paused_by_fullscreen: false,
            active_reminder: None,
        };
        s.reset_all(config, now_secs);
        s
    }

    pub fn is_manual_paused(&self) -> bool {
        self.manual_paused
    }

    pub fn active_reminder_kind(&self) -> Option<BreakKind> {
        self.active_reminder.as_ref().map(|e| e.kind)
    }

    pub fn is_temp_paused(&self, now_secs: i64) -> bool {
        self.temp_pause_until.is_some_and(|until| now_secs < until)
    }

    pub fn toggle_manual_paused(&mut self, now_secs: i64) {
        let was_paused = self.manual_paused || self.is_temp_paused(now_secs) || self.paused_by_fullscreen || self.active_reminder.is_some();
        let elapsed = (now_secs - self.last_tick_at).max(0);
        if was_paused {
            self.shift_due_times(elapsed);
        }
        self.last_tick_at = now_secs;
        self.manual_paused = !self.manual_paused;
        if self.manual_paused {
            self.temp_pause_until = None;
        }
    }

    pub fn set_temp_pause(&mut self, minutes: Option<u32>, now_secs: i64) {
        let was_paused = self.manual_paused || self.is_temp_paused(now_secs) || self.paused_by_fullscreen || self.active_reminder.is_some();
        let elapsed = (now_secs - self.last_tick_at).max(0);
        if was_paused {
            self.shift_due_times(elapsed);
        }
        self.last_tick_at = now_secs;
        match minutes {
            Some(m) if m > 0 => {
                self.manual_paused = false;
                self.temp_pause_until = Some(now_secs + (m as i64) * 60);
            }
            _ => {
                self.temp_pause_until = None;
            }
        }
    }

    pub fn apply_config(&mut self, old: &AppConfig, new: &AppConfig, now_secs: i64) {
        let is_frozen = self.manual_paused
            || self.is_temp_paused(now_secs)
            || self.paused_by_fullscreen
            || self.active_reminder.is_some();
        if is_frozen {
            let elapsed = (now_secs - self.last_tick_at).max(0);
            self.shift_due_times(elapsed);
            self.last_tick_at = now_secs;
        }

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

        if !new.pause_on_fullscreen {
            self.paused_by_fullscreen = false;
        }
        if !new.idle_reset_enabled {
            self.was_idle_reset = false;
        }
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
        self.paused_by_fullscreen = false;
        self.was_idle_reset = false;
    }

    /// Reschedules ONLY the track that finished/skipped. Eye and Rest never overwrite each other.
    pub fn finish_reminder(&mut self, kind: BreakKind, config: &AppConfig, now_secs: i64) {
        if self.active_reminder.as_ref().is_some_and(|e| e.kind == kind) {
            self.active_reminder = None;
        }
        self.paused_by_fullscreen = false;
        self.last_tick_at = now_secs;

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
            }
        }
    }

    pub fn tick(
        &mut self,
        config: &AppConfig,
        now_secs: i64,
        idle_secs: u64,
        is_fullscreen: bool,
    ) -> TickResult {
        let elapsed = (now_secs - self.last_tick_at).max(0);
        self.last_tick_at = now_secs;

        // 1. OS Sleep / Hibernate recovery: dismiss any orphaned reminder and reset cleanly
        if elapsed > SLEEP_JUMP_SECS {
            let had_active = self.active_reminder.is_some();
            self.reset_all(config, now_secs);
            return TickResult {
                due_event: None,
                temp_pause_just_expired: false,
                dismiss_active_reminder: had_active,
            };
        }

        // 2. Check temporary 1h DND expiry
        let mut temp_expired = false;
        if let Some(until) = self.temp_pause_until {
            if now_secs >= until {
                self.temp_pause_until = None;
                temp_expired = true;
            }
        }

        // 3. Freeze both timers while a reminder is active, STOP is active, or 1h DND is active
        if self.active_reminder.is_some() || self.manual_paused || self.is_temp_paused(now_secs) {
            self.shift_due_times(elapsed);
            return TickResult {
                due_event: None,
                temp_pause_just_expired: temp_expired,
                dismiss_active_reminder: false,
            };
        }

        // 4. Idle auto-reset
        if config.idle_reset_enabled {
            let threshold = (config.idle_reset_minutes as u64) * 60;
            if idle_secs >= threshold {
                self.reset_all(config, now_secs);
                self.was_idle_reset = true;
                return TickResult {
                    due_event: None,
                    temp_pause_just_expired: temp_expired,
                    dismiss_active_reminder: false,
                };
            } else if self.was_idle_reset {
                self.reset_all(config, now_secs);
                return TickResult {
                    due_event: None,
                    temp_pause_just_expired: temp_expired,
                    dismiss_active_reminder: false,
                };
            }
        }

        // 5. Fullscreen auto-pause
        self.paused_by_fullscreen = config.pause_on_fullscreen && is_fullscreen;
        if self.paused_by_fullscreen {
            self.shift_due_times(elapsed);
            return TickResult {
                due_event: None,
                temp_pause_just_expired: temp_expired,
                dismiss_active_reminder: false,
            };
        }

        // 6. Strictly independent checks (no silent merging!)
        let rest_due = config.rest.enabled && self.rest_due_at.is_some_and(|t| now_secs >= t);
        let eye_due = config.eye.enabled && self.eye_due_at.is_some_and(|t| now_secs >= t);

        if rest_due {
            let ev = ReminderEvent {
                kind: BreakKind::Rest,
                mode: config.rest.mode,
                duration_seconds: config.rest.duration_seconds,
            };
            self.active_reminder = Some(ev.clone());
            return TickResult {
                due_event: Some(ev),
                temp_pause_just_expired: temp_expired,
                dismiss_active_reminder: false,
            };
        }

        if eye_due {
            let ev = ReminderEvent {
                kind: BreakKind::Eye,
                mode: config.eye.mode,
                duration_seconds: config.eye.duration_seconds,
            };
            self.active_reminder = Some(ev.clone());
            return TickResult {
                due_event: Some(ev),
                temp_pause_just_expired: temp_expired,
                dismiss_active_reminder: false,
            };
        }

        TickResult {
            due_event: None,
            temp_pause_just_expired: temp_expired,
            dismiss_active_reminder: false,
        }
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
        let is_frozen = self.manual_paused
            || self.is_temp_paused(now_secs)
            || self.paused_by_fullscreen
            || self.active_reminder.is_some();
        let effective_now = if is_frozen { self.last_tick_at } else { now_secs };

        SchedulerSnapshot {
            eye_remaining_seconds: self
                .eye_due_at
                .map(|t| (t - effective_now).max(0) as u32)
                .unwrap_or(0),
            rest_remaining_seconds: self
                .rest_due_at
                .map(|t| (t - effective_now).max(0) as u32)
                .unwrap_or(0),
            eye_enabled: config.eye.enabled,
            rest_enabled: config.rest.enabled,
            manual_paused: self.manual_paused,
            temp_paused_remaining_seconds: self
                .temp_pause_until
                .map(|t| (t - now_secs).max(0) as u32)
                .unwrap_or(0),
            paused_by_fullscreen: self.paused_by_fullscreen,
            has_active_reminder: self.active_reminder.is_some(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eye_and_rest_are_strictly_independent_even_with_1m_and_2m_intervals() {
        let mut cfg = AppConfig::default();
        cfg.eye.interval_minutes = 1;  // 60s
        cfg.rest.interval_minutes = 2; // 120s
        let mut t = 1_000_000;
        let mut sched = BreakScheduler::new(&cfg, t);

        // At 60s: Eye MUST fire (NOT swallowed even though Rest is only 60s away!)
        for _ in 0..59 {
            t += 1;
            assert!(sched.tick(&cfg, t, 0, false).due_event.is_none());
        }
        t += 1;
        let ev1 = sched.tick(&cfg, t, 0, false).due_event.expect("eye must fire at 60s");
        assert_eq!(ev1.kind, BreakKind::Eye);
        assert_eq!(sched.snapshot(&cfg, t).rest_remaining_seconds, 60);

        // Skip Eye -> Eye resets to 60s, Rest stays at 60s
        sched.finish_reminder(BreakKind::Eye, &cfg, t);
        let snap = sched.snapshot(&cfg, t);
        assert_eq!(snap.eye_remaining_seconds, 60);
        assert_eq!(snap.rest_remaining_seconds, 60);

        // Advance another 60s -> Rest fires first (while Eye queues at 0s)
        for _ in 0..59 {
            t += 1;
            assert!(sched.tick(&cfg, t, 0, false).due_event.is_none());
        }
        t += 1;
        let ev2 = sched.tick(&cfg, t, 0, false).due_event.expect("rest must fire at 120s");
        assert_eq!(ev2.kind, BreakKind::Rest);

        // Skip Rest -> Rest resets to 120s, Eye is STILL due (0s) and fires next tick!
        sched.finish_reminder(BreakKind::Rest, &cfg, t);
        assert_eq!(sched.snapshot(&cfg, t).rest_remaining_seconds, 120);
        assert_eq!(sched.snapshot(&cfg, t).eye_remaining_seconds, 0);

        t += 1;
        let ev3 = sched.tick(&cfg, t, 0, false).due_event.expect("queued eye fires immediately after rest");
        assert_eq!(ev3.kind, BreakKind::Eye);
    }

    #[test]
    fn eye_overlay_fires_three_consecutive_times_after_skipping() {
        let mut cfg = AppConfig::default();
        cfg.eye.interval_minutes = 1;
        cfg.eye.mode = ReminderMode::Overlay;
        cfg.rest.enabled = false;
        let mut t = 500_000;
        let mut sched = BreakScheduler::new(&cfg, t);

        for _ in 0..3 {
            for _ in 0..59 {
                t += 1;
                assert!(sched.tick(&cfg, t, 0, false).due_event.is_none());
            }
            t += 1;
            let ev = sched.tick(&cfg, t, 0, false).due_event.expect("eye overlay should fire");
            assert_eq!(ev.kind, BreakKind::Eye);
            assert_eq!(ev.mode, ReminderMode::Overlay);
            sched.finish_reminder(BreakKind::Eye, &cfg, t);
        }
    }

    #[test]
    fn skipping_rest_never_resets_eye() {
        let mut cfg = AppConfig::default();
        cfg.eye.interval_minutes = 20;
        cfg.rest.interval_minutes = 10;
        let mut t = 200_000;
        let mut sched = BreakScheduler::new(&cfg, t);

        for _ in 0..599 {
            t += 1;
            assert!(sched.tick(&cfg, t, 0, false).due_event.is_none());
        }
        t += 1;
        let ev = sched.tick(&cfg, t, 0, false).due_event.expect("rest should fire");
        assert_eq!(ev.kind, BreakKind::Rest);
        assert_eq!(sched.snapshot(&cfg, t).eye_remaining_seconds, 600);

        sched.finish_reminder(BreakKind::Rest, &cfg, t);
        assert_eq!(sched.snapshot(&cfg, t).eye_remaining_seconds, 600);
        assert_eq!(sched.snapshot(&cfg, t).rest_remaining_seconds, 600);
    }

    #[test]
    fn temp_pause_expiry_sets_flag() {
        let cfg = AppConfig::default();
        let mut t = 300_000;
        let mut sched = BreakScheduler::new(&cfg, t);
        sched.set_temp_pause(Some(1), t);

        for _ in 0..59 {
            t += 1;
            assert!(!sched.tick(&cfg, t, 0, false).temp_pause_just_expired);
        }
        t += 1;
        assert!(sched.tick(&cfg, t, 0, false).temp_pause_just_expired);
    }

    #[test]
    fn sleep_jump_and_idle_reset_work() {
        let cfg = AppConfig::default();
        let t0 = 400_000;
        let mut sched = BreakScheduler::new(&cfg, t0);

        // Sleep 3 hours -> resets cleanly without firing
        let t1 = t0 + 3 * 3600;
        assert!(sched.tick(&cfg, t1, 0, false).due_event.is_none());
        assert_eq!(sched.snapshot(&cfg, t1).eye_remaining_seconds, 1200);

        // Idle >= 3m -> resets cleanly
        let mut t = t1;
        for _ in 0..300 {
            t += 1;
            let _ = sched.tick(&cfg, t, 0, false);
        }
        assert_eq!(sched.snapshot(&cfg, t).eye_remaining_seconds, 900);
        t += 1;
        assert!(sched.tick(&cfg, t, 180, false).due_event.is_none());
        assert_eq!(sched.snapshot(&cfg, t).eye_remaining_seconds, 1200);
    }

    #[test]
    fn sleep_jump_dismisses_active_reminder() {
        let mut cfg = AppConfig::default();
        cfg.eye.interval_minutes = 1;
        cfg.rest.enabled = false;
        let mut t = 600_000;
        let mut sched = BreakScheduler::new(&cfg, t);

        for _ in 0..59 {
            t += 1;
            let _ = sched.tick(&cfg, t, 0, false);
        }
        t += 1;
        let ev = sched.tick(&cfg, t, 0, false).due_event.expect("eye fires");
        assert_eq!(ev.kind, BreakKind::Eye);
        assert_eq!(sched.active_reminder_kind(), Some(BreakKind::Eye));

        // System sleeps for 1 hour while reminder is still open
        t += 3600;
        let res = sched.tick(&cfg, t, 0, false);
        assert!(res.dismiss_active_reminder);
        assert!(res.due_event.is_none());
        assert_eq!(sched.active_reminder_kind(), None);
        assert_eq!(sched.snapshot(&cfg, t).eye_remaining_seconds, 60);
    }

    #[test]
    fn paused_snapshot_never_jitters_between_ticks() {
        let cfg = AppConfig::default();
        let mut t = 700_000;
        let mut sched = BreakScheduler::new(&cfg, t);

        // Advance 10s -> 1190s left
        t += 10;
        let _ = sched.tick(&cfg, t, 0, false);
        assert_eq!(sched.snapshot(&cfg, t).eye_remaining_seconds, 1190);

        // Toggle STOP on at t
        sched.toggle_manual_paused(t);

        // Repaint 1s later BEFORE tick fires -> MUST stay 1190s (no 1189/1190 jitter!)
        assert_eq!(sched.snapshot(&cfg, t + 1).eye_remaining_seconds, 1190);
        // Repaint 5s later BEFORE tick fires -> STILL 1190s
        assert_eq!(sched.snapshot(&cfg, t + 5).eye_remaining_seconds, 1190);

        // Tick fires at t + 5 -> shifts due_at by +5, stays 1190s
        t += 5;
        let _ = sched.tick(&cfg, t, 0, false);
        assert_eq!(sched.snapshot(&cfg, t).eye_remaining_seconds, 1190);

        // Resume 2s later -> shifts the 2s paused elapsed, starts smoothly at 1190s
        t += 2;
        sched.toggle_manual_paused(t);
        assert_eq!(sched.snapshot(&cfg, t).eye_remaining_seconds, 1190);

        // Advance 1s while running -> 1189s
        t += 1;
        assert_eq!(sched.snapshot(&cfg, t).eye_remaining_seconds, 1189);
    }
}
