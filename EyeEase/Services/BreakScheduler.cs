using EyeEase.Models;

namespace EyeEase.Services;

public sealed record ReminderEvent(BreakKind Kind, ReminderMode Mode, int DurationSeconds);

public sealed record TickResult(ReminderEvent? DueEvent, bool TempPauseJustExpired);

public sealed record SchedulerSnapshot(
    int EyeRemainingSeconds,
    int RestRemainingSeconds,
    bool EyeEnabled,
    bool RestEnabled,
    bool ManualPaused,
    int TempPausedRemainingSeconds,
    bool PausedByFullscreen,
    ReminderEvent? ActiveReminder
);

/// <summary>
/// Pure deterministic dual-track break scheduler using absolute epoch seconds.
/// Eye and Rest tracks remain strictly independent on skip/finish; survives OS sleep,
/// supports manual STOP pause, temporary 1h DND, idle auto-reset, fullscreen auto-pause,
/// and collision merging.
/// </summary>
public sealed class BreakScheduler
{
    private const long MergeWindowSecs = 120;
    private const long SleepJumpSecs = 90;

    private long? _eyeDueAt;
    private long? _restDueAt;
    private long? _tempPauseUntil;
    private long _lastTickAt;
    private bool _manualPaused;
    private bool _wasIdleReset;
    private bool _pausedByFullscreen;
    private ReminderEvent? _activeReminder;

    public BreakScheduler(AppConfig config, long nowSecs)
    {
        _lastTickAt = nowSecs;
        ResetAll(config, nowSecs);
    }

    public bool IsManualPaused => _manualPaused;
    public bool HasActiveReminder => _activeReminder is not null;

    public bool IsTempPaused(long nowSecs) =>
        _tempPauseUntil.HasValue && nowSecs < _tempPauseUntil.Value;

    public void SetManualPaused(bool paused)
    {
        _manualPaused = paused;
        if (paused)
        {
            _tempPauseUntil = null;
        }
    }

    public void ToggleManualPaused() => SetManualPaused(!_manualPaused);

    public void SetTempPause(int? minutes, long nowSecs)
    {
        if (minutes.HasValue && minutes.Value > 0)
        {
            _manualPaused = false;
            _tempPauseUntil = nowSecs + minutes.Value * 60L;
        }
        else
        {
            _tempPauseUntil = null;
        }
    }

    public void ApplyConfig(AppConfig oldCfg, AppConfig newCfg, long nowSecs)
    {
        if (!newCfg.Eye.Enabled)
        {
            _eyeDueAt = null;
        }
        else if (!oldCfg.Eye.Enabled || oldCfg.Eye.IntervalMinutes != newCfg.Eye.IntervalMinutes)
        {
            _eyeDueAt = nowSecs + newCfg.Eye.IntervalMinutes * 60L;
        }

        if (!newCfg.Rest.Enabled)
        {
            _restDueAt = null;
        }
        else if (!oldCfg.Rest.Enabled || oldCfg.Rest.IntervalMinutes != newCfg.Rest.IntervalMinutes)
        {
            _restDueAt = nowSecs + newCfg.Rest.IntervalMinutes * 60L;
        }

        if (!newCfg.PauseOnFullscreen)
        {
            _pausedByFullscreen = false;
        }
    }

    public void ResetAll(AppConfig config, long nowSecs)
    {
        _eyeDueAt = config.Eye.Enabled ? nowSecs + config.Eye.IntervalMinutes * 60L : null;
        _restDueAt = config.Rest.Enabled ? nowSecs + config.Rest.IntervalMinutes * 60L : null;
        _activeReminder = null;
        _pausedByFullscreen = false;
    }

    /// <summary>
    /// Reschedules ONLY the track that finished or was skipped, keeping Eye and Rest independent.
    /// Safe to call multiple times (idempotent).
    /// </summary>
    public void FinishReminder(BreakKind kind, AppConfig config, long nowSecs)
    {
        _activeReminder = null;
        _pausedByFullscreen = false;
        _lastTickAt = nowSecs;

        if (kind == BreakKind.Eye)
        {
            if (config.Eye.Enabled)
            {
                _eyeDueAt = nowSecs + config.Eye.IntervalMinutes * 60L;
            }
        }
        else
        {
            if (config.Rest.Enabled)
            {
                _restDueAt = nowSecs + config.Rest.IntervalMinutes * 60L;
            }
        }
    }

    public TickResult Tick(AppConfig config, long nowSecs, ulong idleSecs, bool isFullscreen)
    {
        var elapsed = Math.Max(0, nowSecs - _lastTickAt);
        _lastTickAt = nowSecs;

        // 1. Sleep/hibernate recovery: reset timers instead of dumping overdue popups
        if (elapsed > SleepJumpSecs)
        {
            ResetAll(config, nowSecs);
            return new TickResult(null, false);
        }

        // 2. Clear expired temporary 1h DND pause and notify caller to refresh tray menu
        bool tempExpired = false;
        if (_tempPauseUntil.HasValue && nowSecs >= _tempPauseUntil.Value)
        {
            _tempPauseUntil = null;
            tempExpired = true;
        }

        // 3. Freeze timers while an active reminder is displayed, manually paused, or temp-paused
        if (_activeReminder is not null || _manualPaused || IsTempPaused(nowSecs))
        {
            ShiftDueTimes(elapsed);
            return new TickResult(null, tempExpired);
        }

        // 4. Idle auto-reset
        if (config.IdleResetEnabled)
        {
            var threshold = (ulong)config.IdleResetMinutes * 60UL;
            if (idleSecs >= threshold)
            {
                _wasIdleReset = true;
                ResetAll(config, nowSecs);
                return new TickResult(null, tempExpired);
            }
            if (_wasIdleReset)
            {
                _wasIdleReset = false;
                ResetAll(config, nowSecs);
                return new TickResult(null, tempExpired);
            }
        }

        // 5. Fullscreen auto-pause
        _pausedByFullscreen = config.PauseOnFullscreen && isFullscreen;
        if (_pausedByFullscreen)
        {
            ShiftDueTimes(elapsed);
            return new TickResult(null, tempExpired);
        }

        // 6. Check due reminders (Rest takes priority & merges nearby Eye only when both enabled)
        var restDue = config.Rest.Enabled && _restDueAt.HasValue && nowSecs >= _restDueAt.Value;
        var eyeDue = config.Eye.Enabled && _eyeDueAt.HasValue && nowSecs >= _eyeDueAt.Value;

        if (restDue)
        {
            var ev = new ReminderEvent(BreakKind.Rest, config.Rest.Mode, config.Rest.DurationSeconds);
            _activeReminder = ev;
            return new TickResult(ev, tempExpired);
        }

        if (eyeDue)
        {
            if (config.Rest.Enabled && _restDueAt.HasValue && _restDueAt.Value - nowSecs <= MergeWindowSecs)
            {
                _eyeDueAt = nowSecs + config.Eye.IntervalMinutes * 60L;
                return new TickResult(null, tempExpired);
            }
            var ev = new ReminderEvent(BreakKind.Eye, config.Eye.Mode, config.Eye.DurationSeconds);
            _activeReminder = ev;
            return new TickResult(ev, tempExpired);
        }

        return new TickResult(null, tempExpired);
    }

    private void ShiftDueTimes(long delta)
    {
        if (delta <= 0) return;
        if (_eyeDueAt.HasValue) _eyeDueAt += delta;
        if (_restDueAt.HasValue) _restDueAt += delta;
    }

    public SchedulerSnapshot Snapshot(AppConfig config, long nowSecs)
    {
        var eyeRem = _eyeDueAt.HasValue ? (int)Math.Max(0, _eyeDueAt.Value - nowSecs) : 0;
        var restRem = _restDueAt.HasValue ? (int)Math.Max(0, _restDueAt.Value - nowSecs) : 0;
        var tempRem = _tempPauseUntil.HasValue ? (int)Math.Max(0, _tempPauseUntil.Value - nowSecs) : 0;

        return new SchedulerSnapshot(
            eyeRem,
            restRem,
            config.Eye.Enabled,
            config.Rest.Enabled,
            _manualPaused,
            tempRem,
            _pausedByFullscreen,
            _activeReminder
        );
    }
}
