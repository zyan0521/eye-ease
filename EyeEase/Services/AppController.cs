using System.Windows;
using System.Windows.Threading;
using EyeEase.Models;
using EyeEase.Views;
using Wpf.Ui.Appearance;

namespace EyeEase.Services;

/// <summary>
/// Central application coordinator owning AppConfig, BreakScheduler, 1-second timer,
/// TrayService, MainWindow, and active ReminderWindow.
/// </summary>
public sealed class AppController : IDisposable
{
    public AppConfig Config { get; private set; }
    public BreakScheduler Scheduler { get; }

    private readonly DispatcherTimer _timer;
    private TrayService? _tray;
    private MainWindow? _mainWindow;
    private Window? _activeReminderWindow;

    public event Action<AppConfig, SchedulerSnapshot>? StateChanged;

    public AppController()
    {
        Config = AppConfig.Load();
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
        NotifyStateChanged();

        if (!silent)
        {
            ShowMainWindow(openSettings: false);
        }
    }

    private void OnTick(object? sender, EventArgs e)
    {
        var now = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        var idle = NativeWin32.GetIdleSeconds();
        var fullscreen = NativeWin32.IsFullscreenOrDnd();

        var dueEvent = Scheduler.Tick(Config, now, idle, fullscreen);
        var snap = Scheduler.Snapshot(Config, now);

        _tray?.UpdateTooltip(snap);
        StateChanged?.Invoke(Config, snap);

        if (dueEvent is not null)
        {
            ShowReminder(dueEvent, isPreview: false);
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
        NotifyStateChanged();
    }

    public void ToggleManualPause()
    {
        Scheduler.ToggleManualPaused();
        _tray?.RebuildMenu();
        NotifyStateChanged();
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
        NotifyStateChanged();
    }

    public void PreviewReminder(BreakKind kind)
    {
        var track = kind == BreakKind.Eye ? Config.Eye : Config.Rest;
        var ev = new ReminderEvent(kind, track.Mode, track.DurationSeconds);
        ShowReminder(ev, isPreview: true);
    }

    public void ShowMainWindow(bool openSettings)
    {
        if (_mainWindow is null || !_mainWindow.IsLoaded)
        {
            _mainWindow = new MainWindow(this);
            _mainWindow.Closed += (_, _) => _mainWindow = null;
            _mainWindow.Show();
        }
        else
        {
            if (_mainWindow.WindowState == WindowState.Minimized)
            {
                _mainWindow.WindowState = WindowState.Normal;
            }
            _mainWindow.Show();
        }

        _mainWindow.NavigateTo(openSettings);
        _mainWindow.Activate();
    }

    public void ShowReminder(ReminderEvent ev, bool isPreview)
    {
        CloseActiveReminder();

        void OnFinish()
        {
            CloseActiveReminder();
            if (!isPreview)
            {
                var now = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                Scheduler.FinishReminder(ev.Kind, Config, now);
                NotifyStateChanged();
            }
        }

        _activeReminderWindow = ev.Mode switch
        {
            ReminderMode.Toast => new ToastReminderWindow(ev, Config.DarkTheme, OnFinish),
            ReminderMode.Modal => new ModalReminderWindow(ev, Config.DarkTheme, OnFinish),
            ReminderMode.Overlay => new OverlayReminderWindow(ev, Config.DarkTheme, OnFinish),
            _ => new ToastReminderWindow(ev, Config.DarkTheme, OnFinish)
        };

        _activeReminderWindow.Show();
    }

    public void CloseActiveReminder()
    {
        if (_activeReminderWindow is not null)
        {
            try
            {
                _activeReminderWindow.Close();
            }
            catch
            {
                // Window may already be closing
            }
            _activeReminderWindow = null;
        }
    }

    public void NotifyStateChanged()
    {
        var now = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        var snap = Scheduler.Snapshot(Config, now);
        _tray?.UpdateTooltip(snap);
        StateChanged?.Invoke(Config, snap);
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
        CloseActiveReminder();
        _mainWindow?.Close();
        _tray?.Dispose();
    }
}
