using EyeEase.Models;
using EyeEase.Services;
using Xunit;

namespace EyeEase.Tests;

public class SchedulerTests
{
    [Fact]
    public void EyeBreakFiresAfterConfiguredInterval()
    {
        var cfg = new AppConfig();
        long start = 1_000_000;
        var sched = new BreakScheduler(cfg, start);

        for (int s = 1; s <= 1199; s++)
        {
            Assert.Null(sched.Tick(cfg, start + s, 0, false));
        }

        var ev = sched.Tick(cfg, start + 1200, 0, false);
        Assert.NotNull(ev);
        Assert.Equal(BreakKind.Eye, ev!.Kind);
        Assert.Equal(ReminderMode.Toast, ev.Mode);

        sched.FinishReminder(BreakKind.Eye, cfg, start + 1220);
        Assert.Equal(1200, sched.Snapshot(cfg, start + 1220).EyeRemainingSeconds);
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
            Assert.Null(sched.Tick(cfg, start + s, 0, false));
        }

        var ev = sched.Tick(cfg, start + 1260, 0, false);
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
            Assert.Null(sched.Tick(cfg, start + s, 0, false));
        }
        var snap = sched.Snapshot(cfg, start + 30);
        Assert.True(snap.ManualPaused);
        Assert.Equal(1200, snap.EyeRemainingSeconds);

        sched.SetManualPaused(false);
        Assert.Null(sched.Tick(cfg, start + 31, 0, false));
        Assert.Equal(1199, sched.Snapshot(cfg, start + 31).EyeRemainingSeconds);
    }

    [Fact]
    public void SleepJumpResetsWithoutOverduePopups()
    {
        var cfg = new AppConfig();
        long start = 100_000;
        var sched = new BreakScheduler(cfg, start);

        long afterSleep = start + 3 * 3600;
        Assert.Null(sched.Tick(cfg, afterSleep, 0, false));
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
        Assert.Null(sched.Tick(cfg, t, 180, false));
        Assert.Equal(1200, sched.Snapshot(cfg, t).EyeRemainingSeconds);
    }

    [Fact]
    public void ConfigRoundtripAndSanitize()
    {
        var tmp = Path.Combine(Path.GetTempPath(), $"eyeease_test_{Guid.NewGuid():N}.json");
        try
        {
            var cfg = new AppConfig { DarkTheme = true };
            cfg.Eye.IntervalMinutes = 0;
            cfg.Rest.DurationSeconds = 99999;
            cfg.Save(tmp);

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
