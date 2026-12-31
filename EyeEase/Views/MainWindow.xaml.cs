using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using EyeEase.Models;
using EyeEase.Services;
using Wpf.Ui.Controls;

namespace EyeEase.Views;

public partial class MainWindow : FluentWindow
{
    private readonly AppController _controller;
    private bool _syncing;

    public MainWindow(AppController controller)
    {
        _controller = controller;
        InitializeComponent();

        _controller.CountdownTicked += OnCountdownTicked;
        _controller.ConfigChanged += OnConfigChanged;

        StateChanged += (_, _) =>
        {
            if (WindowState == WindowState.Maximized)
            {
                WindowState = WindowState.Normal;
            }
        };

        Closed += (_, _) =>
        {
            _controller.CountdownTicked -= OnCountdownTicked;
            _controller.ConfigChanged -= OnConfigChanged;
        };

        var now = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        var snap = _controller.Scheduler.Snapshot(_controller.Config, now);
        RenderConfig(_controller.Config, snap);
        RenderCountdownOnly(_controller.Config, snap);
    }

    public void NavigateTo(bool openSettings)
    {
        HomePanel.Visibility = openSettings ? Visibility.Collapsed : Visibility.Visible;
        SettingsPanel.Visibility = openSettings ? Visibility.Visible : Visibility.Collapsed;
        CloseInlineEditors();
    }

    private void OnCountdownTicked(AppConfig cfg, SchedulerSnapshot snap)
    {
        if (!Dispatcher.CheckAccess())
        {
            Dispatcher.BeginInvoke(() => RenderCountdownOnly(cfg, snap));
            return;
        }
        RenderCountdownOnly(cfg, snap);
    }

    private void OnConfigChanged(AppConfig cfg, SchedulerSnapshot snap)
    {
        if (!Dispatcher.CheckAccess())
        {
            Dispatcher.BeginInvoke(() =>
            {
                RenderConfig(cfg, snap);
                RenderCountdownOnly(cfg, snap);
            });
            return;
        }
        RenderConfig(cfg, snap);
        RenderCountdownOnly(cfg, snap);
    }

    /// <summary>
    /// Ultra-lightweight 1s update: touches ONLY countdown and status TextBlocks.
    /// Never touches ComboBox, RadioButton, ToggleSwitch, or Button.Appearance.
    /// </summary>
    private void RenderCountdownOnly(AppConfig cfg, SchedulerSnapshot snap)
    {
        string eyeText = cfg.Eye.Enabled ? FormatMmSs(snap.EyeRemainingSeconds) : "已关闭";
        if (EyeCountdownText.Text != eyeText) EyeCountdownText.Text = eyeText;

        string eyeStatus = ResolveStatusText(cfg.Eye.Enabled, cfg.Eye.Mode, snap);
        if (EyeStatusText.Text != eyeStatus) EyeStatusText.Text = eyeStatus;

        string restText = cfg.Rest.Enabled ? FormatMmSs(snap.RestRemainingSeconds) : "已关闭";
        if (RestCountdownText.Text != restText) RestCountdownText.Text = restText;

        string restStatus = ResolveStatusText(cfg.Rest.Enabled, cfg.Rest.Mode, snap);
        if (RestStatusText.Text != restStatus) RestStatusText.Text = restStatus;
    }

    /// <summary>
    /// Full control sync: called ONLY on startup or when config/pause state actually changes.
    /// </summary>
    private void RenderConfig(AppConfig cfg, SchedulerSnapshot snap)
    {
        _syncing = true;
        try
        {
            ThemeIcon.Symbol = cfg.DarkTheme ? SymbolRegular.WeatherSunny20 : SymbolRegular.WeatherMoon20;

            if (snap.ManualPaused)
            {
                StopBtn.Appearance = ControlAppearance.Primary;
                StopBtn.ToolTip = "已暂停提醒，点击恢复";
            }
            else
            {
                StopBtn.Appearance = ControlAppearance.Secondary;
                StopBtn.ToolTip = "一键暂停提醒";
            }

            EyeToggle.IsChecked = cfg.Eye.Enabled;
            EyeCard.Opacity = cfg.Eye.Enabled && !snap.ManualPaused && snap.TempPausedRemainingSeconds == 0 ? 1.0 : 0.65;
            EyeIntervalLabel.Text = $"{cfg.Eye.IntervalMinutes}m";
            EyeDurationLabel.Text = $"{cfg.Eye.DurationSeconds}s";

            RestToggle.IsChecked = cfg.Rest.Enabled;
            RestCard.Opacity = cfg.Rest.Enabled && !snap.ManualPaused && snap.TempPausedRemainingSeconds == 0 ? 1.0 : 0.65;
            RestIntervalLabel.Text = $"{cfg.Rest.IntervalMinutes}m";
            RestDurationLabel.Text = $"{Math.Max(1, cfg.Rest.DurationSeconds / 60)}m";

            EyeModeToast.IsChecked = cfg.Eye.Mode == ReminderMode.Toast;
            EyeModeModal.IsChecked = cfg.Eye.Mode == ReminderMode.Modal;
            EyeModeOverlay.IsChecked = cfg.Eye.Mode == ReminderMode.Overlay;

            RestModeToast.IsChecked = cfg.Rest.Mode == ReminderMode.Toast;
            RestModeModal.IsChecked = cfg.Rest.Mode == ReminderMode.Modal;
            RestModeOverlay.IsChecked = cfg.Rest.Mode == ReminderMode.Overlay;

            FullscreenToggle.IsChecked = cfg.PauseOnFullscreen;
            IdleToggle.IsChecked = cfg.IdleResetEnabled;
            AutostartToggle.IsChecked = cfg.Autostart;

            foreach (ComboBoxItem item in IdleMinutesCombo.Items)
            {
                if (int.TryParse(item.Tag?.ToString(), out int mins) && mins == cfg.IdleResetMinutes)
                {
                    if (!ReferenceEquals(IdleMinutesCombo.SelectedItem, item))
                    {
                        IdleMinutesCombo.SelectedItem = item;
                    }
                    break;
                }
            }
        }
        finally
        {
            _syncing = false;
        }
    }

    private static string ResolveStatusText(bool enabled, ReminderMode mode, SchedulerSnapshot snap)
    {
        if (!enabled) return "打开开关即开始计时";
        if (snap.ManualPaused) return "STOP 已暂停";
        if (snap.TempPausedRemainingSeconds > 0) return $"免打扰 ({(snap.TempPausedRemainingSeconds + 59) / 60}m)";
        if (snap.PausedByFullscreen) return "全屏自动暂停中";
        return AppConfig.ModeDisplayName(mode);
    }

    private static string FormatMmSs(int sec)
    {
        int s = Math.Max(0, sec);
        return $"{s / 60:D2}:{s % 60:D2}";
    }

    // Header Actions
    private void OnToggleThemeClick(object sender, RoutedEventArgs e)
    {
        var next = _controller.Config.Clone();
        next.DarkTheme = !next.DarkTheme;
        _controller.UpdateConfig(next);
    }

    private void OnStopClick(object sender, RoutedEventArgs e) => _controller.ToggleManualPause();
    private void OnOpenSettingsClick(object sender, RoutedEventArgs e) => NavigateTo(openSettings: true);
    private void OnBackToHomeClick(object sender, RoutedEventArgs e) => NavigateTo(openSettings: false);

    // Card Toggles
    private void OnEyeToggleChanged(object sender, RoutedEventArgs e)
    {
        if (_syncing) return;
        var next = _controller.Config.Clone();
        next.Eye.Enabled = EyeToggle.IsChecked == true;
        _controller.UpdateConfig(next);
    }

    private void OnRestToggleChanged(object sender, RoutedEventArgs e)
    {
        if (_syncing) return;
        var next = _controller.Config.Clone();
        next.Rest.Enabled = RestToggle.IsChecked == true;
        _controller.UpdateConfig(next);
    }

    // Floating Popup Schedule Editors
    private void CloseInlineEditors()
    {
        EyeEditorPopup.IsOpen = false;
        RestEditorPopup.IsOpen = false;
    }

    private void OnCloseEditorsClick(object sender, RoutedEventArgs e) => CloseInlineEditors();

    private void OnOpenEyeEditorClick(object sender, RoutedEventArgs e)
    {
        bool wasOpen = EyeEditorPopup.IsOpen;
        CloseInlineEditors();
        if (wasOpen) return;

        EyeIntervalInput.Text = _controller.Config.Eye.IntervalMinutes.ToString();
        EyeDurationInput.Text = _controller.Config.Eye.DurationSeconds.ToString();
        EyeEditorPopup.IsOpen = true;
        EyeIntervalInput.Focus();
        EyeIntervalInput.SelectAll();
    }

    private void OnOpenRestEditorClick(object sender, RoutedEventArgs e)
    {
        bool wasOpen = RestEditorPopup.IsOpen;
        CloseInlineEditors();
        if (wasOpen) return;

        RestIntervalInput.Text = _controller.Config.Rest.IntervalMinutes.ToString();
        RestDurationInput.Text = Math.Max(1, _controller.Config.Rest.DurationSeconds / 60).ToString();
        RestEditorPopup.IsOpen = true;
        RestIntervalInput.Focus();
        RestIntervalInput.SelectAll();
    }

    private void OnEyePresetClick(object sender, RoutedEventArgs e)
    {
        if (sender is FrameworkElement fe && fe.Tag is string val) EyeIntervalInput.Text = val;
    }

    private void OnRestPresetClick(object sender, RoutedEventArgs e)
    {
        if (sender is FrameworkElement fe && fe.Tag is string val) RestIntervalInput.Text = val;
    }

    private void OnEyeEditorKeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (e.Key == Key.Enter) { OnSaveEyeEditorClick(sender, e); e.Handled = true; }
        else if (e.Key == Key.Escape) { CloseInlineEditors(); e.Handled = true; }
    }

    private void OnRestEditorKeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (e.Key == Key.Enter) { OnSaveRestEditorClick(sender, e); e.Handled = true; }
        else if (e.Key == Key.Escape) { CloseInlineEditors(); e.Handled = true; }
    }

    private void OnSaveEyeEditorClick(object sender, RoutedEventArgs e)
    {
        var next = _controller.Config.Clone();
        if (int.TryParse(EyeIntervalInput.Text.Trim(), out int iv) && iv > 0) next.Eye.IntervalMinutes = iv;
        if (int.TryParse(EyeDurationInput.Text.Trim(), out int dur) && dur > 0) next.Eye.DurationSeconds = dur;
        _controller.UpdateConfig(next);
        CloseInlineEditors();
    }

    private void OnSaveRestEditorClick(object sender, RoutedEventArgs e)
    {
        var next = _controller.Config.Clone();
        if (int.TryParse(RestIntervalInput.Text.Trim(), out int iv) && iv > 0) next.Rest.IntervalMinutes = iv;
        if (int.TryParse(RestDurationInput.Text.Trim(), out int durMin) && durMin > 0)
        {
            next.Rest.DurationSeconds = Math.Clamp(durMin, 1, 60) * 60;
        }
        _controller.UpdateConfig(next);
        CloseInlineEditors();
    }

    // Settings Mode Selection & Preview
    private void OnEyeModeChanged(object sender, RoutedEventArgs e)
    {
        if (_syncing) return;
        var next = _controller.Config.Clone();
        next.Eye.Mode = EyeModeModal.IsChecked == true
            ? ReminderMode.Modal
            : EyeModeOverlay.IsChecked == true
                ? ReminderMode.Overlay
                : ReminderMode.Toast;
        _controller.UpdateConfig(next);
    }

    private void OnRestModeChanged(object sender, RoutedEventArgs e)
    {
        if (_syncing) return;
        var next = _controller.Config.Clone();
        next.Rest.Mode = RestModeModal.IsChecked == true
            ? ReminderMode.Modal
            : RestModeOverlay.IsChecked == true
                ? ReminderMode.Overlay
                : ReminderMode.Toast;
        _controller.UpdateConfig(next);
    }

    private void OnPreviewEyeClick(object sender, RoutedEventArgs e) => _controller.PreviewReminder(BreakKind.Eye);
    private void OnPreviewRestClick(object sender, RoutedEventArgs e) => _controller.PreviewReminder(BreakKind.Rest);

    private void OnDndSettingChanged(object sender, RoutedEventArgs e)
    {
        if (_syncing) return;
        var next = _controller.Config.Clone();
        next.PauseOnFullscreen = FullscreenToggle.IsChecked == true;
        next.IdleResetEnabled = IdleToggle.IsChecked == true;
        next.Autostart = AutostartToggle.IsChecked == true;
        _controller.UpdateConfig(next);
    }

    private void OnIdleMinutesChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_syncing) return;
        if (IdleMinutesCombo.SelectedItem is ComboBoxItem item &&
            int.TryParse(item.Tag?.ToString(), out int mins))
        {
            var next = _controller.Config.Clone();
            next.IdleResetMinutes = mins;
            _controller.UpdateConfig(next);
        }
    }
}
