using EyeEase.Models;
using EyeEase.Services;
using Xunit;

namespace EyeEase.Tests;

public class SchedulerTests
{
    [Fact]
    public void EyeOverlayFiresRepeatedlyAfterEachSkip()
    {
        var cfg = new AppConfig();
        cfg.Eye.IntervalMinutes = 1; // 60s
        cfg.Eye.Mode = ReminderMode.Overlay;
        cfg.Rest.IntervalMinutes = 60;

        long t = 1_000_000;
        var sched = new BreakScheduler(cfg, t);

        // Verify 3 consecutive cycles all trigger reliably after skipping
        for (int cycle = 1; cycle <= 3; cycle++)
        {
            for (int s = 1; s <= 59; s++)
            {
                t++;
                Assert.Null(sched.Tick(cfg, t, 0, false).DueEvent);
            }
            t++;
            var ev = sched.Tick(cfg, t, 0, false).DueEvent;
            Assert.NotNull(ev);
            Assert.Equal(BreakKind.Eye, ev!.Kind);
            Assert.Equal(ReminderMode.Overlay, ev.Mode);

            // Simulate user waiting 3s then skipping
            for (int w = 1; w <= 3; w++)
            {
                t++;
                Assert.Null(sched.Tick(cfg, t, 0, true).DueEvent);
            }
            sched.FinishReminder(BreakKind.Eye, cfg, t);
            Assert.False(sched.HasActiveReminder);
            Assert.Equal(60, sched.Snapshot(cfg, t).EyeRemainingSeconds);
        }
    }

    [Fact]
    public void SkippingRestDoesNotResetEyeCountdown()
    {
        var cfg = new AppConfig();
        cfg.Eye.IntervalMinutes = 20;  // 1200s
        cfg.Rest.IntervalMinutes = 10; // 600s
        long t = 500_000;
        var sched = new BreakScheduler(cfg, t);

        // Advance 10 minutes until Rest fires (Eye should have 600s remaining)
        for (int s = 1; s <= 599; s++)
        {
            t++;
            Assert.Null(sched.Tick(cfg, t, 0, false).DueEvent);
        }
        t++;
        var ev = sched.Tick(cfg, t, 0, false).DueEvent;
        Assert.NotNull(ev);
        Assert.Equal(BreakKind.Rest, ev!.Kind);
        Assert.Equal(600, sched.Snapshot(cfg, t).EyeRemainingSeconds);

        // User skips Rest -> Rest resets to 600s, Eye MUST stay at 600s (not reset to 1200s)
        sched.FinishReminder(BreakKind.Rest, cfg, t);
        var snap = sched.Snapshot(cfg, t);
        Assert.Equal(600, snap.RestRemainingSeconds);
        Assert.Equal(600, snap.EyeRemainingSeconds);
    }

    [Fact]
    public void MergesEyeIntoRestWhenWithinTwoMinutes()
    {
        var cfg = new AppConfig();
        cfg.Eye.IntervalMinutes = 20;
        cfg.Rest.IntervalMinutes = 21;
        long start = 10_000;
        var sched = new BreakScheduler(cfg, start);

        for (int s = 1; s <= 1259; s++)
        {
            Assert.Null(sched.Tick(cfg, start + s, 0, false).DueEvent);
        }

        var ev = sched.Tick(cfg, start + 1260, 0, false).DueEvent;
        Assert.NotNull(ev);
        Assert.Equal(BreakKind.Rest, ev!.Kind);
    }

    [Fact]
    public void ManualPauseFreezesCountdownUntilResumed()
    {
        var cfg = new AppConfig();
        long start = 50_000;
        var sched = new BreakScheduler(cfg, start);

        sched.SetManualPaused(true);
        for (int s = 1; s <= 30; s++)
        {
            Assert.Null(sched.Tick(cfg, start + s, 0, false).DueEvent);
        }
        var snap = sched.Snapshot(cfg, start + 30);
        Assert.True(snap.ManualPaused);
        Assert.Equal(1200, snap.EyeRemainingSeconds);

        sched.SetManualPaused(false);
        Assert.Null(sched.Tick(cfg, start + 31, 0, false).DueEvent);
        Assert.Equal(1199, sched.Snapshot(cfg, start + 31).EyeRemainingSeconds);
    }

    [Fact]
    public void TempPauseExpiryReportsFlagForTraySync()
    {
        var cfg = new AppConfig();
        long t = 80_000;
        var sched = new BreakScheduler(cfg, t);

        sched.SetTempPause(1, t); // 1 minute = 60s
        for (int s = 1; s <= 59; s++)
        {
            t++;
            var res = sched.Tick(cfg, t, 0, false);
            Assert.False(res.TempPauseJustExpired);
        }
        t++;
        var finalRes = sched.Tick(cfg, t, 0, false);
        Assert.True(finalRes.TempPauseJustExpired);
        Assert.False(sched.IsTempPaused(t));
    }

    [Fact]
    public void SleepJumpResetsWithoutOverduePopups()
    {
        var cfg = new AppConfig();
        long start = 100_000;
        var sched = new BreakScheduler(cfg, start);

        long afterSleep = start + 3 * 3600;
        Assert.Null(sched.Tick(cfg, afterSleep, 0, false).DueEvent);
        var snap = sched.Snapshot(cfg, afterSleep);
        Assert.Equal(1200, snap.EyeRemainingSeconds);
        Assert.Equal(3600, snap.RestRemainingSeconds);
    }

    [Fact]
    public void IdleResetRestoresFullInterval()
    {
        var cfg = new AppConfig();
        long start = 200_000;
        var sched = new BreakScheduler(cfg, start);

        long t = start;
        for (int i = 0; i < 600; i++)
        {
            t++;
            sched.Tick(cfg, t, 0, false);
        }
        Assert.Equal(600, sched.Snapshot(cfg, t).EyeRemainingSeconds);

        t++;
        Assert.Null(sched.Tick(cfg, t, 180, false).DueEvent);
        Assert.Equal(1200, sched.Snapshot(cfg, t).EyeRemainingSeconds);
    }

    [Fact]
    public void ConfigAtomicRoundtripAndSanitize()
    {
        var tmp = Path.Combine(Path.GetTempPath(), $"eyeease_test_{Guid.NewGuid():N}.json");
        try
        {
            var cfg = new AppConfig { DarkTheme = true };
            cfg.Eye.IntervalMinutes = 0;
            cfg.Rest.DurationSeconds = 99999;
            Assert.True(cfg.Save(tmp));

            var loaded = AppConfig.Load(tmp);
            Assert.True(loaded.DarkTheme);
            Assert.Equal(1, loaded.Eye.IntervalMinutes);
            Assert.Equal(3600, loaded.Rest.DurationSeconds);
        }
        finally
        {
            if (File.Exists(tmp)) File.Delete(tmp);
        }
    }
}
