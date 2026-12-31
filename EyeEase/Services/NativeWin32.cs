using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
using Microsoft.Win32;

namespace EyeEase.Services;

public static class NativeWin32
{
    private const int GwlExStyle = -20;
    private const int WsExToolWindow = 0x00000080;
    private const int WsExNoActivate = 0x08000000;

    [StructLayout(LayoutKind.Sequential)]
    private struct LastInputInfo
    {
        public uint cbSize;
        public uint dwTime;
    }

    [DllImport("user32.dll")]
    private static extern bool GetLastInputInfo(ref LastInputInfo plii);

    [DllImport("shell32.dll")]
    private static extern int SHQueryUserNotificationState(out int pquns);

    [DllImport("user32.dll", EntryPoint = "GetWindowLongPtr")]
    private static extern IntPtr GetWindowLongPtr64(IntPtr hWnd, int nIndex);

    [DllImport("user32.dll", EntryPoint = "SetWindowLongPtr")]
    private static extern IntPtr SetWindowLongPtr64(IntPtr hWnd, int nIndex, IntPtr dwNewLong);

    [DllImport("user32.dll", EntryPoint = "GetWindowLong")]
    private static extern int GetWindowLong32(IntPtr hWnd, int nIndex);

    [DllImport("user32.dll", EntryPoint = "SetWindowLong")]
    private static extern int SetWindowLong32(IntPtr hWnd, int nIndex, int dwNewLong);

    public static ulong GetIdleSeconds()
    {
        var info = new LastInputInfo { cbSize = (uint)Marshal.SizeOf<LastInputInfo>() };
        if (!GetLastInputInfo(ref info)) return 0;

        uint now32 = unchecked((uint)Environment.TickCount64);
        uint diffMs = unchecked(now32 - info.dwTime);
        return diffMs / 1000UL;
    }

    /// <summary>
    /// QUNS_BUSY (2), QUNS_RUNNING_D3D_FULL_SCREEN (3), QUNS_PRESENTATION_MODE (4).
    /// </summary>
    public static bool IsFullscreenOrDnd()
    {
        try
        {
            if (SHQueryUserNotificationState(out int state) == 0)
            {
                return state is 2 or 3 or 4;
            }
        }
        catch
        {
            // Ignore shell query errors
        }
        return false;
    }

    /// <summary>
    /// Mark a WPF window as WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW so it never steals keyboard focus.
    /// </summary>
    public static void ApplyNoActivate(Window window)
    {
        var helper = new WindowInteropHelper(window);
        if (helper.Handle == IntPtr.Zero) return;

        if (IntPtr.Size == 8)
        {
            var exStyle = GetWindowLongPtr64(helper.Handle, GwlExStyle).ToInt64();
            exStyle |= WsExNoActivate | WsExToolWindow;
            SetWindowLongPtr64(helper.Handle, GwlExStyle, new IntPtr(exStyle));
        }
        else
        {
            var exStyle = GetWindowLong32(helper.Handle, GwlExStyle);
            exStyle |= WsExNoActivate | WsExToolWindow;
            SetWindowLong32(helper.Handle, GwlExStyle, exStyle);
        }
    }

    private const string RunKeyPath = @"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
    private const string AppValueName = "EyeEase";

    public static void SetAutostart(bool enable)
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(RunKeyPath, writable: true);
            if (key is null) return;

            if (enable)
            {
                var exePath = Environment.ProcessPath;
                if (!string.IsNullOrEmpty(exePath))
                {
                    key.SetValue(AppValueName, $"\"{exePath}\" --silent");
                }
            }
            else
            {
                key.DeleteValue(AppValueName, throwOnMissingValue: false);
            }
        }
        catch
        {
            // Ignore registry permission errors
        }
    }
}
