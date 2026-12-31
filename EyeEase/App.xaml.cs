using System.Threading;
using System.Windows;
using EyeEase.Services;

namespace EyeEase;

public partial class App : System.Windows.Application
{
    private const string MutexName = "EyeEase_SingleInstance_Mutex_v1";
    private const string WakeEventName = "EyeEase_SingleInstance_Wake_v1";

    private Mutex? _singleInstanceMutex;
    private bool _ownsMutex;
    private EventWaitHandle? _wakeEvent;
    private CancellationTokenSource? _wakeCts;
    private AppController? _controller;

    protected override void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);

        _singleInstanceMutex = new Mutex(true, MutexName, out _ownsMutex);
        if (!_ownsMutex)
        {
            // Signal the already-running instance to bring its window to the foreground, then exit cleanly.
            try
            {
                using var existingWake = EventWaitHandle.OpenExisting(WakeEventName);
                existingWake.Set();
            }
            catch
            {
                // Ignore if primary instance is still initializing
            }
            Shutdown();
            return;
        }

        _wakeEvent = new EventWaitHandle(false, EventResetMode.AutoReset, WakeEventName);
        _wakeCts = new CancellationTokenSource();

        bool silent = e.Args.Any(a => string.Equals(a, "--silent", StringComparison.OrdinalIgnoreCase));
        _controller = new AppController();
        _controller.Start(silent);

        StartWakeListener(_wakeCts.Token);
    }

    private void StartWakeListener(CancellationToken token)
    {
        var thread = new Thread(() =>
        {
            var handles = new WaitHandle[] { _wakeEvent!, token.WaitHandle };
            while (!token.IsCancellationRequested)
            {
                int idx = WaitHandle.WaitAny(handles);
                if (idx == 0)
                {
                    Dispatcher.BeginInvoke(() => _controller?.ShowMainWindow(openSettings: null));
                }
                else
                {
                    break;
                }
            }
        })
        {
            IsBackground = true,
            Name = "EyeEase-WakeListener"
        };
        thread.Start();
    }

    protected override void OnExit(ExitEventArgs e)
    {
        _wakeCts?.Cancel();
        _wakeCts?.Dispose();
        _wakeEvent?.Dispose();

        _controller?.Dispose();

        if (_ownsMutex && _singleInstanceMutex is not null)
        {
            try
            {
                _singleInstanceMutex.ReleaseMutex();
            }
            catch
            {
                // Ignore release errors on shutdown
            }
        }
        _singleInstanceMutex?.Dispose();
        base.OnExit(e);
    }
}
