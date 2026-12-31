using System.Windows;
using System.Windows.Input;
using System.Windows.Threading;
using EyeEase.Models;
using EyeEase.Services;
using Wpf.Ui.Controls;

namespace EyeEase.Views;

public partial class ModalReminderWindow : FluentWindow
{
    private readonly Action _onDismiss;
    private readonly DispatcherTimer _timer;
    private int _remaining;
    private bool _closed;

    public ModalReminderWindow(ReminderEvent ev, bool darkTheme, Action onDismiss)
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

        _timer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(1) };
        _timer.Tick += OnTick;

        PreviewKeyDown += (_, e) => { if (e.Key == Key.Escape) { e.Handled = true; DismissOnce(); } };
        Closed += (_, _) =>
        {
            _closed = true;
            _timer.Stop();
        };

        _ = darkTheme;
    }

    private void OnStartBreakClick(object sender, RoutedEventArgs e)
    {
        StartBtn.IsEnabled = false;
        StartBtn.Content = "休息中...";
        UpdateCountdownLabel();
        _timer.Start();
    }

    private void OnTick(object? sender, EventArgs e)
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
        CountdownText.Text = _remaining >= 60
            ? $"{_remaining / 60:D2}:{_remaining % 60:D2}"
            : $"{_remaining}s";
    }

    private void OnSkipClick(object sender, RoutedEventArgs e) => DismissOnce();

    private void DismissOnce()
    {
        if (_closed) return;
        _closed = true;
        _timer.Stop();
        _onDismiss();
    }
}
