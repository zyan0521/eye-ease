using System.Windows;
using System.Windows.Input;
using System.Windows.Threading;
using EyeEase.Models;
using EyeEase.Services;

namespace EyeEase.Views;

public partial class ToastReminderWindow : Window
{
    private readonly Action _onDismiss;
    private readonly DispatcherTimer _breakTimer;
    private readonly DispatcherTimer? _autoDismissTimer;
    private int _remaining;
    private bool _closed;

    public ToastReminderWindow(ReminderEvent ev, bool darkTheme, bool isPreview, Action onDismiss)
    {
        _onDismiss = onDismiss;
        _remaining = Math.Max(5, ev.DurationSeconds);
        InitializeComponent();

        bool isEye = ev.Kind == BreakKind.Eye;
        string durShort = ev.DurationSeconds >= 60 && ev.DurationSeconds % 60 == 0
            ? $"{ev.DurationSeconds / 60}m"
            : $"{ev.DurationSeconds}s";

        TitleText.Text = isEye ? "该护眼了" : "该休息一下了";
        DescText.Text = isEye
            ? $"抬头看看远处，让眼睛放松 {durShort}。"
            : $"起身活动一下或喝口水，放松 {durShort}。";
        CountdownText.Text = durShort;

        _breakTimer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(1) };
        _breakTimer.Tick += OnBreakTick;

        // If user ignores a real corner toast while busy, auto-dismiss after 15s so timers never stall
        if (!isPreview)
        {
            _autoDismissTimer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(15) };
            _autoDismissTimer.Tick += (_, _) =>
            {
                _autoDismissTimer.Stop();
                DismissOnce();
            };
            _autoDismissTimer.Start();
        }

        SourceInitialized += (_, _) => NativeWin32.ApplyNoActivate(this);
        Loaded += (_, _) => PositionBottomRight();
        KeyDown += (_, e) => { if (e.Key == Key.Escape) DismissOnce(); };
        Closed += (_, _) =>
        {
            _closed = true;
            _breakTimer.Stop();
            _autoDismissTimer?.Stop();
        };

        _ = darkTheme;
    }

    private void PositionBottomRight()
    {
        var area = SystemParameters.WorkArea;
        Left = area.Right - ActualWidth - 14;
        Top = area.Bottom - ActualHeight - 14;
    }

    private void OnStartBreakClick(object sender, RoutedEventArgs e)
    {
        _autoDismissTimer?.Stop();
        StartBtn.IsEnabled = false;
        UpdateCountdownLabel();
        _breakTimer.Start();
    }

    private void OnBreakTick(object? sender, EventArgs e)
    {
        _remaining--;
        if (_remaining <= 0)
        {
            DismissOnce();
            return;
        }
        UpdateCountdownLabel();
    }

    private void UpdateCountdownLabel()
    {
        string text = _remaining >= 60 ? $"{_remaining / 60:D2}:{_remaining % 60:D2}" : $"{_remaining}s";
        CountdownText.Text = text;
        StartBtn.Content = $"休息中 {text}";
    }

    private void OnSkipClick(object sender, RoutedEventArgs e) => DismissOnce();

    private void DismissOnce()
    {
        if (_closed) return;
        _closed = true;
        _breakTimer.Stop();
        _autoDismissTimer?.Stop();
        _onDismiss();
    }
}
