using System.Windows;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Threading;
using EyeEase.Models;
using EyeEase.Services;

namespace EyeEase.Views;

public partial class OverlayReminderWindow : Window
{
    private readonly Action _onDismiss;
    private readonly DispatcherTimer _timer;
    private readonly Storyboard _breathStoryboard;
    private readonly bool _darkTheme;
    private int _remaining;
    private bool _closing;

    public OverlayReminderWindow(ReminderEvent ev, bool darkTheme, Action onDismiss)
    {
        _onDismiss = onDismiss;
        _darkTheme = darkTheme;
        _remaining = Math.Max(5, ev.DurationSeconds);
        InitializeComponent();

        ApplyFrostedRadialBackdrop(darkTheme);

        bool isEye = ev.Kind == BreakKind.Eye;
        string durShort = ev.DurationSeconds >= 60 && ev.DurationSeconds % 60 == 0
            ? $"{ev.DurationSeconds / 60}m"
            : $"{ev.DurationSeconds}s";

        TitleText.Text = isEye ? "该护眼了" : "该休息一下了";
        DescText.Text = isEye
            ? $"抬头看看远处，让眼睛放松 {durShort}。"
            : $"起身活动一下或喝口水，放松 {durShort}。";

        UpdateCountdownLabel();

        // Build breathing animation in code so we can deterministically Stop & Remove it on Closed (zero memory leak)
        _breathStoryboard = BuildBreathingStoryboard();

        _timer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(1) };
        _timer.Tick += OnTick;

        SourceInitialized += (_, _) => NativeWin32.ApplyAcrylicBlurBehind(this, _darkTheme);

        Loaded += (_, _) =>
        {
            Activate();
            Focus();
            _breathStoryboard.Begin(this, isControllable: true);
            RunFadeIn();
            _timer.Start();
        };

        PreviewKeyDown += (_, e) =>
        {
            if (e.Key == Key.Escape)
            {
                e.Handled = true;
                BeginFadeOutAndClose();
            }
        };

        Closed += (_, _) =>
        {
            _closing = true;
            _timer.Stop();
            _breathStoryboard.Stop(this);
            _breathStoryboard.Remove(this);
            RootGrid.BeginAnimation(OpacityProperty, null);
        };
    }

    private void ApplyFrostedRadialBackdrop(bool dark)
    {
        // Radial vignette: gently frosted center, softer translucent edges so blurred desktop peeks through
        var centerColor = dark
            ? System.Windows.Media.Color.FromArgb(186, 18, 20, 24)
            : System.Windows.Media.Color.FromArgb(188, 246, 244, 239);
        var midColor = dark
            ? System.Windows.Media.Color.FromArgb(132, 18, 20, 24)
            : System.Windows.Media.Color.FromArgb(134, 246, 244, 239);
        var edgeColor = dark
            ? System.Windows.Media.Color.FromArgb(68, 18, 20, 24)
            : System.Windows.Media.Color.FromArgb(72, 246, 244, 239);

        var radial = new RadialGradientBrush
        {
            Center = new System.Windows.Point(0.5, 0.5),
            GradientOrigin = new System.Windows.Point(0.5, 0.5),
            RadiusX = 0.72,
            RadiusY = 0.72
        };
        radial.GradientStops.Add(new GradientStop(centerColor, 0.0));
        radial.GradientStops.Add(new GradientStop(midColor, 0.58));
        radial.GradientStops.Add(new GradientStop(edgeColor, 1.0));
        radial.Freeze();
        BackdropGrid.Background = radial;

        // Explicit high-contrast foreground colors for both Light & Dark themes
        var primaryText = new SolidColorBrush(dark
            ? System.Windows.Media.Color.FromRgb(245, 245, 245)
            : System.Windows.Media.Color.FromRgb(26, 26, 26));
        var secondaryText = new SolidColorBrush(dark
            ? System.Windows.Media.Color.FromRgb(185, 188, 194)
            : System.Windows.Media.Color.FromRgb(92, 92, 92));
        primaryText.Freeze();
        secondaryText.Freeze();

        TitleText.Foreground = primaryText;
        CountdownText.Foreground = primaryText;
        DescText.Foreground = secondaryText;
        RingTrack.Stroke = primaryText;
    }

    private Storyboard BuildBreathingStoryboard()
    {
        var sb = new Storyboard
        {
            RepeatBehavior = RepeatBehavior.Forever,
            AutoReverse = true
        };
        var ease = new SineEase { EasingMode = EasingMode.EaseInOut };

        var animX = new DoubleAnimation(1.0, 1.07, TimeSpan.FromSeconds(2.2)) { EasingFunction = ease };
        Storyboard.SetTarget(animX, BreathScale);
        Storyboard.SetTargetProperty(animX, new PropertyPath(ScaleTransform.ScaleXProperty));

        var animY = new DoubleAnimation(1.0, 1.07, TimeSpan.FromSeconds(2.2)) { EasingFunction = ease };
        Storyboard.SetTarget(animY, BreathScale);
        Storyboard.SetTargetProperty(animY, new PropertyPath(ScaleTransform.ScaleYProperty));

        sb.Children.Add(animX);
        sb.Children.Add(animY);
        return sb;
    }

    private void RunFadeIn()
    {
        var fadeIn = new DoubleAnimation(0.0, 1.0, TimeSpan.FromMilliseconds(350))
        {
            EasingFunction = new QuadraticEase { EasingMode = EasingMode.EaseOut }
        };
        RootGrid.BeginAnimation(OpacityProperty, fadeIn);
    }

    private void BeginFadeOutAndClose()
    {
        if (_closing) return;
        _closing = true;
        _timer.Stop();

        var fadeOut = new DoubleAnimation(RootGrid.Opacity, 0.0, TimeSpan.FromMilliseconds(200))
        {
            EasingFunction = new QuadraticEase { EasingMode = EasingMode.EaseIn }
        };
        fadeOut.Completed += (_, _) => _onDismiss();
        RootGrid.BeginAnimation(OpacityProperty, fadeOut);
    }

    private void OnTick(object? sender, EventArgs e)
    {
        _remaining--;
        if (_remaining <= 0)
        {
            BeginFadeOutAndClose();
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

    private void OnSkipClick(object sender, RoutedEventArgs e) => BeginFadeOutAndClose();
}
