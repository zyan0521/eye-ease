using System.Drawing;
using System.Windows.Forms;
using EyeEase.Models;

namespace EyeEase.Services;

public sealed class TrayService : IDisposable
{
    private readonly NotifyIcon _notifyIcon;
    private readonly Icon? _ownedIcon;
    private readonly AppController _controller;
    private string _lastTooltip = string.Empty;

    public TrayService(AppController controller)
    {
        _controller = controller;

        Icon displayIcon;
        try
        {
            var exePath = Environment.ProcessPath;
            _ownedIcon = !string.IsNullOrEmpty(exePath) ? Icon.ExtractAssociatedIcon(exePath) : null;
            displayIcon = _ownedIcon ?? SystemIcons.Application;
        }
        catch
        {
            _ownedIcon = null;
            displayIcon = SystemIcons.Application;
        }

        _notifyIcon = new NotifyIcon
        {
            Icon = displayIcon,
            Text = "EyeEase",
            Visible = true
        };

        _notifyIcon.MouseClick += (_, e) =>
        {
            if (e.Button == MouseButtons.Left)
            {
                // Pass null so clicking tray preserves user's current page if already open
                _controller.ShowMainWindow(openSettings: null);
            }
        };

        RebuildMenu();
    }

    public void UpdateTooltip(SchedulerSnapshot snap)
    {
        string tip;
        if (snap.ManualPaused)
        {
            tip = "EyeEase · STOP (已暂停)";
        }
        else if (snap.TempPausedRemainingSeconds > 0)
        {
            var mins = (snap.TempPausedRemainingSeconds + 59) / 60;
            tip = $"EyeEase · 免打扰 ({mins}m)";
        }
        else
        {
            var eyePart = snap.EyeEnabled ? $"护眼 {FormatMmSs(snap.EyeRemainingSeconds)}" : "护眼 关";
            var restPart = snap.RestEnabled ? $"休息 {FormatMmSs(snap.RestRemainingSeconds)}" : "休息 关";
            tip = $"EyeEase · {eyePart} | {restPart}";
        }

        if (tip.Length > 63) tip = tip[..63];
        if (string.Equals(tip, _lastTooltip, StringComparison.Ordinal)) return;

        _lastTooltip = tip;
        _notifyIcon.Text = tip;
    }

    public void RebuildMenu()
    {
        var cfg = _controller.Config;
        var now = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        var isManualPaused = _controller.Scheduler.IsManualPaused;
        var isTempPaused = _controller.Scheduler.IsTempPaused(now);

        var menu = new ContextMenuStrip();

        // Cascading submenus for Eye & Rest reminder modes
        menu.Items.Add(BuildModeSubmenu("护眼提醒方式", true, cfg.Eye.Mode));
        menu.Items.Add(BuildModeSubmenu("休息提醒方式", false, cfg.Rest.Mode));
        menu.Items.Add(new ToolStripSeparator());

        // Smart DND & Idle quick toggles
        var fsItem = new ToolStripMenuItem("全屏时自动暂停")
        {
            Checked = cfg.PauseOnFullscreen,
            CheckOnClick = false
        };
        fsItem.Click += (_, _) =>
        {
            var next = _controller.Config.Clone();
            next.PauseOnFullscreen = !next.PauseOnFullscreen;
            _controller.UpdateConfig(next);
        };
        menu.Items.Add(fsItem);

        var idleItem = new ToolStripMenuItem($"离开 {cfg.IdleResetMinutes} 分钟自动重置")
        {
            Checked = cfg.IdleResetEnabled,
            CheckOnClick = false
        };
        idleItem.Click += (_, _) =>
        {
            var next = _controller.Config.Clone();
            next.IdleResetEnabled = !next.IdleResetEnabled;
            _controller.UpdateConfig(next);
        };
        menu.Items.Add(idleItem);

        menu.Items.Add(new ToolStripSeparator());

        // STOP (one-click pause/resume) & 1-hour temporary DND
        var stopItem = new ToolStripMenuItem(isManualPaused ? "恢复提醒 (Resume)" : "STOP (一键暂停)")
        {
            Checked = isManualPaused
        };
        stopItem.Click += (_, _) => _controller.ToggleManualPause();
        menu.Items.Add(stopItem);

        var tempItem = new ToolStripMenuItem(isTempPaused ? "取消 1 小时免打扰" : "临时免打扰 1 小时")
        {
            Checked = isTempPaused
        };
        tempItem.Click += (_, _) => _controller.ToggleTempPauseOneHour();
        menu.Items.Add(tempItem);

        menu.Items.Add(new ToolStripSeparator());

        var openHome = new ToolStripMenuItem("打开主界面");
        openHome.Click += (_, _) => _controller.ShowMainWindow(openSettings: false);
        menu.Items.Add(openHome);

        var openSettings = new ToolStripMenuItem("设置...");
        openSettings.Click += (_, _) => _controller.ShowMainWindow(openSettings: true);
        menu.Items.Add(openSettings);

        var exitItem = new ToolStripMenuItem("退出");
        exitItem.Click += (_, _) => _controller.ShutdownApp();
        menu.Items.Add(exitItem);

        var old = _notifyIcon.ContextMenuStrip;
        _notifyIcon.ContextMenuStrip = menu;
        old?.Dispose();
    }

    private ToolStripMenuItem BuildModeSubmenu(string title, bool isEye, ReminderMode current)
    {
        var parent = new ToolStripMenuItem(title);
        foreach (var mode in new[] { ReminderMode.Toast, ReminderMode.Modal, ReminderMode.Overlay })
        {
            var item = new ToolStripMenuItem(AppConfig.ModeDisplayName(mode))
            {
                Checked = current == mode
            };
            var captured = mode;
            item.Click += (_, _) =>
            {
                var next = _controller.Config.Clone();
                if (isEye) next.Eye.Mode = captured;
                else next.Rest.Mode = captured;
                _controller.UpdateConfig(next);
            };
            parent.DropDownItems.Add(item);
        }
        return parent;
    }

    private static string FormatMmSs(int sec)
    {
        var s = Math.Max(0, sec);
        return $"{s / 60:D2}:{s % 60:D2}";
    }

    public void Dispose()
    {
        _notifyIcon.Visible = false;
        _notifyIcon.ContextMenuStrip?.Dispose();
        _notifyIcon.Dispose();
        _ownedIcon?.Dispose();
    }
}
