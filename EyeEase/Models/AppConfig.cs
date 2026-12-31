using System.IO;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace EyeEase.Models;

public enum ReminderMode
{
    Toast,
    Modal,
    Overlay
}

public enum BreakKind
{
    Eye,
    Rest
}

public sealed class TrackConfig
{
    public bool Enabled { get; set; } = true;
    public int IntervalMinutes { get; set; } = 20;
    public int DurationSeconds { get; set; } = 20;
    public ReminderMode Mode { get; set; } = ReminderMode.Toast;

    public TrackConfig Clone() => new()
    {
        Enabled = Enabled,
        IntervalMinutes = IntervalMinutes,
        DurationSeconds = DurationSeconds,
        Mode = Mode
    };
}

public sealed class AppConfig
{
    public TrackConfig Eye { get; set; } = new()
    {
        Enabled = true,
        IntervalMinutes = 20,
        DurationSeconds = 20,
        Mode = ReminderMode.Toast
    };

    public TrackConfig Rest { get; set; } = new()
    {
        Enabled = true,
        IntervalMinutes = 60,
        DurationSeconds = 180,
        Mode = ReminderMode.Modal
    };

    public bool PauseOnFullscreen { get; set; } = true;
    public bool IdleResetEnabled { get; set; } = true;
    public int IdleResetMinutes { get; set; } = 3;
    public bool Autostart { get; set; } = false;
    public bool DarkTheme { get; set; } = false;

    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        WriteIndented = true,
        Converters = { new JsonStringEnumConverter() }
    };

    public void Sanitize()
    {
        Eye ??= new TrackConfig();
        Rest ??= new TrackConfig();
        Eye.IntervalMinutes = Math.Clamp(Eye.IntervalMinutes, 1, 240);
        Eye.DurationSeconds = Math.Clamp(Eye.DurationSeconds, 5, 3600);
        Rest.IntervalMinutes = Math.Clamp(Rest.IntervalMinutes, 1, 240);
        Rest.DurationSeconds = Math.Clamp(Rest.DurationSeconds, 10, 3600);
        IdleResetMinutes = Math.Clamp(IdleResetMinutes, 1, 60);
    }

    public AppConfig Clone() => new()
    {
        Eye = Eye.Clone(),
        Rest = Rest.Clone(),
        PauseOnFullscreen = PauseOnFullscreen,
        IdleResetEnabled = IdleResetEnabled,
        IdleResetMinutes = IdleResetMinutes,
        Autostart = Autostart,
        DarkTheme = DarkTheme
    };

    public static string DefaultPath =>
        Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData),
            "EyeEase",
            "config.json"
        );

    public static AppConfig Load(string? path = null)
    {
        var target = path ?? DefaultPath;
        try
        {
            if (File.Exists(target))
            {
                var json = File.ReadAllText(target);
                var cfg = JsonSerializer.Deserialize<AppConfig>(json, JsonOptions);
                if (cfg is not null)
                {
                    cfg.Sanitize();
                    return cfg;
                }
            }
        }
        catch
        {
            // Fall back to safe defaults if config is corrupted
        }

        var fallback = new AppConfig();
        fallback.Sanitize();
        return fallback;
    }

    /// <summary>
    /// Atomic write (temp file + File.Move overwrite) with IO guard so antivirus locks never crash UI.
    /// </summary>
    public bool Save(string? path = null)
    {
        Sanitize();
        var target = path ?? DefaultPath;
        try
        {
            var dir = Path.GetDirectoryName(target);
            if (!string.IsNullOrEmpty(dir))
            {
                Directory.CreateDirectory(dir);
            }
            var tmp = target + ".tmp";
            File.WriteAllText(tmp, JsonSerializer.Serialize(this, JsonOptions));
            File.Move(tmp, target, overwrite: true);
            return true;
        }
        catch
        {
            return false;
        }
    }

    public static string ModeDisplayName(ReminderMode mode) => mode switch
    {
        ReminderMode.Toast => "角落轻浮窗",
        ReminderMode.Modal => "居中弹窗",
        ReminderMode.Overlay => "全屏遮罩",
        _ => "角落轻浮窗"
    };
}
