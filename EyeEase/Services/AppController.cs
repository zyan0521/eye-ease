using System.Windows;
using System.Windows.Threading;
using EyeEase.Models;
using EyeEase.Views;
using Wpf.Ui.Appearance;

namespace EyeEase.Services;

/// <summary>
/// Central application coordinator owning AppConfig, BreakScheduler, 1-second timer,
/// TrayService, MainWindow, real ReminderWindow, and isolated PreviewWindow.
/// </summary>
public sealed class AppController : IDisposable
{
    public AppConfig Config { get; private set; }
    public BreakScheduler Scheduler { get; }

    private readonly DispatcherTimer _timer;
    private TrayService? _tray;
    private MainWindow? _mainWindow;
    private Window? _activeReminderWindow;
    private Window? _previewReminderWindow;

    /// <summary>Fired every 1s tick — listeners should ONLY update countdown/status text.</summary>
    public event Action<AppConfig, SchedulerSnapshot>? CountdownTicked;

    /// <summary>Fired only when config or pause state changes — safe for full control sync.</summary>
    public event Action<AppConfig, SchedulerSnapshot>? ConfigChanged;

    public AppController()
    {
        Config = AppConfig.Load();

        // Sync autostart toggle with real Windows Registry state
        bool regAutostart = NativeWin32.IsAutostartEnabled();
        if (Config.Autostart != regAutostart)
        {
            Config.Autostart = regAutostart;
            Config.Save();
        }
        else if (regAutostart)
        {
            // Refresh executable path in case portable exe was moved
            NativeWin32.SetAutostart(true);
        }

        var now = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        Scheduler = new BreakScheduler(Config, now);

        ApplyTheme(Config.DarkTheme);

        _timer = new DispatcherTimer
        {
            Interval = TimeSpan.FromSeconds(1)
        };
        _timer.Tick += OnTick;
    }

    public void Start(bool silent)
    {
        _tray = new TrayService(this);
        _timer.Start();
        NotifyConfigChanged();

        if (!silent)
        {
            ShowMainWindow(openSettings: false);
        }
        else
        {
            ScheduleTrimWorkingSet();
        }
    }

    private void OnTick(object? sender, EventArgs e)
    {
        var now = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        var idle = NativeWin32.GetIdleSeconds();

        // Ignore fullscreen detection while our own overlay/modal reminder is on screen
        bool ownReminderVisible = _activeReminderWindow is not null || _previewReminderWindow is not null;
        var fullscreen = !ownReminderVisible && NativeWin32.IsFullscreenOrDnd();

        var tick = Scheduler.Tick(Config, now, idle, fullscreen);
        var snap = Scheduler.Snapshot(Config, now);

        if (tick.TempPauseJustExpired)
        {
            _tray?.RebuildMenu();
            ConfigChanged?.Invoke(Config, snap);
        }

        _tray?.UpdateTooltip(snap);
        CountdownTicked?.Invoke(Config, snap);

        if (tick.DueEvent is not null)
        {
            ShowRealReminder(tick.DueEvent);
        }
    }

    public void UpdateConfig(AppConfig next)
    {
        next.Sanitize();
        var old = Config;
        Config = next;
        Config.Save();

        if (old.Autostart != next.Autostart)
        {
            NativeWin32.SetAutostart(next.Autostart);
        }

        if (old.DarkTheme != next.DarkTheme)
        {
            ApplyTheme(next.DarkTheme);
        }

        var now = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        Scheduler.ApplyConfig(old, next, now);

        _tray?.RebuildMenu();
        NotifyConfigChanged();
    }

    public void ToggleManualPause()
    {
        Scheduler.ToggleManualPaused();
        _tray?.RebuildMenu();
        NotifyConfigChanged();
    }

    public void ToggleTempPauseOneHour()
    {
        var now = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        if (Scheduler.IsTempPaused(now))
        {
            Scheduler.SetTempPause(null, now);
        }
        else
        {
            Scheduler.SetTempPause(60, now);
        }
        _tray?.RebuildMenu();
        NotifyConfigChanged();
    }

    /// <summary>
    /// Preview window is completely isolated from real reminders and scheduler state.
    /// </summary>
    public void PreviewReminder(BreakKind kind)
    {
        ClosePreviewReminder();

        var track = kind == BreakKind.Eye ? Config.Eye : Config.Rest;
        var ev = new ReminderEvent(kind, track.Mode, track.DurationSeconds);

        var win = CreateReminderWindow(ev, isPreview: true, onDismissRequest: ClosePreviewReminder);
        win.Closed += (_, _) =>
        {
            if (ReferenceEquals(_previewReminderWindow, win))
            {
                _previewReminderWindow = null;
            }
            ScheduleTrimWorkingSet();
        };
        _previewReminderWindow = win;
        win.Show();
        if (ev.Mode != ReminderMode.Toast)
        {
            win.Activate();
        }
    }

    public void ShowMainWindow(bool? openSettings)
    {
        bool created = false;
        if (_mainWindow is null || !_mainWindow.IsLoaded)
        {
            _mainWindow = new MainWindow(this);
            _mainWindow.Closed += (_, _) =>
            {
                _mainWindow = null;
                ScheduleTrimWorkingSet();
            };
            _mainWindow.Show();
            created = true;
        }
        else
        {
            if (_mainWindow.WindowState == WindowState.Minimized)
            {
                _mainWindow.WindowState = WindowState.Normal;
            }
            _mainWindow.Show();
        }

        if (openSettings.HasValue)
        {
            _mainWindow.NavigateTo(openSettings.Value);
        }
        else if (created)
        {
            _mainWindow.NavigateTo(false);
        }

        _mainWindow.Activate();
    }

    private void ShowRealReminder(ReminderEvent ev)
    {
        ClosePreviewReminder();
        CloseActiveReminder();

        bool completedFlag = false;
        void FinishRealOnce()
        {
            if (completedFlag) return;
            completedFlag = true;
            var now = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            Scheduler.FinishReminder(ev.Kind, Config, now);
            NotifyConfigChanged();
        }

        Window? win = null;
        win = CreateReminderWindow(ev, isPreview: false, onDismissRequest: () =>
        {
            try { win?.Close(); } catch { }
        });

        // Guarantee scheduler state is ALWAYS released regardless of how the window closes (button, Esc, Alt+F4, timeout)
        win.Closed += (_, _) =>
        {
            if (ReferenceEquals(_activeReminderWindow, win))
            {
                _activeReminderWindow = null;
            }
            FinishRealOnce();
            ScheduleTrimWorkingSet();
        };

        _activeReminderWindow = win;
        win.Show();
        if (ev.Mode != ReminderMode.Toast)
        {
            win.Activate();
        }
    }

    private Window CreateReminderWindow(ReminderEvent ev, bool isPreview, Action onDismissRequest)
    {
        return ev.Mode switch
        {
            ReminderMode.Toast => new ToastReminderWindow(ev, Config.DarkTheme, isPreview, onDismissRequest),
            ReminderMode.Modal => new ModalReminderWindow(ev, Config.DarkTheme, onDismissRequest),
            ReminderMode.Overlay => new OverlayReminderWindow(ev, Config.DarkTheme, onDismissRequest),
            _ => new ToastReminderWindow(ev, Config.DarkTheme, isPreview, onDismissRequest)
        };
    }

    public void CloseActiveReminder()
    {
        var win = _activeReminderWindow;
        _activeReminderWindow = null;
        if (win is not null)
        {
            try { win.Close(); } catch { }
        }
    }

    public void ClosePreviewReminder()
    {
        var win = _previewReminderWindow;
        _previewReminderWindow = null;
        if (win is not null)
        {
            try { win.Close(); } catch { }
        }
    }

    private void ScheduleTrimWorkingSet()
    {
        // Only aggressively trim when no windows are currently visible
        if (_mainWindow is not null || _activeReminderWindow is not null || _previewReminderWindow is not null)
        {
            return;
        }

        var trimTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(350) };
        trimTimer.Tick += (_, _) =>
        {
            trimTimer.Stop();
            if (_mainWindow is null && _activeReminderWindow is null && _previewReminderWindow is null)
            {
                NativeWin32.TrimWorkingSet();
            }
        };
        trimTimer.Start();
    }

    public void NotifyConfigChanged()
    {
        var now = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        var snap = Scheduler.Snapshot(Config, now);
        _tray?.UpdateTooltip(snap);
        ConfigChanged?.Invoke(Config, snap);
    }

    public static void ApplyTheme(bool dark)
    {
        ApplicationThemeManager.Apply(
            dark ? ApplicationTheme.Dark : ApplicationTheme.Light,
            Wpf.Ui.Controls.WindowBackdropType.Mica,
            updateAccent: true
        );
    }

    public void ShutdownApp()
    {
        Dispose();
        System.Windows.Application.Current.Shutdown();
    }

    public void Dispose()
    {
        _timer.Stop();
        ClosePreviewReminder();
        CloseActiveReminder();
        _mainWindow?.Close();
        _tray?.Dispose();
    }
}
