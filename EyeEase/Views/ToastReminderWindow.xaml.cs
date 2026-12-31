using System.Windows;
using System.Windows.Input;
using System.Windows.Threading;
using EyeEase.Models;
using EyeEase.Services;

namespace EyeEase.Views;

public partial class ToastReminderWindow : Window
{
    private readonly Action _onFinish;
    private readonly DispatcherTimer _timer;
    private int _remaining;
    private bool _finished;

    public ToastReminderWindow(ReminderEvent ev, bool darkTheme, Action onFinish)
    {
        _onFinish = onFinish;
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

        _timer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(1) };
        _timer.Tick += OnTick;

        SourceInitialized += (_, _) => NativeWin32.ApplyNoActivate(this);
        Loaded += (_, _) => PositionBottomRight();
        KeyDown += (_, e) => { if (e.Key == Key.Escape) FinishOnce(); };
        Closed += (_, _) => _timer.Stop();

        _ = darkTheme;
    }

    private void PositionBottomRight()
    {
        var area = SystemParameters.WorkArea;
        Left = area.Right - ActualWidth - 12;
        Top = area.Bottom - ActualHeight - 12;
    }

    private void OnStartBreakClick(object sender, RoutedEventArgs e)
    {
        StartBtn.IsEnabled = false;
        UpdateCountdownLabel();
        _timer.Start();
    }

    private void OnTick(object? sender, EventArgs e)
    {
        _remaining--;
        if (_remaining <= 0)
        {
            FinishOnce();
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

    private void OnSkipClick(object sender, RoutedEventArgs e) => FinishOnce();

    private void FinishOnce()
    {
        if (_finished) return;
        _finished = true;
        _timer.Stop();
        _onFinish();
    }
}
