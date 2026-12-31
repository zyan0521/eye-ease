use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReminderMode {
    Toast,
    Modal,
    Overlay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackConfig {
    pub enabled: bool,
    /// Interval between reminders, in minutes (1..=240).
    pub interval_minutes: u32,
    /// Suggested break duration, in seconds (5..=3600).
    pub duration_seconds: u32,
    pub mode: ReminderMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub eye: TrackConfig,
    pub rest: TrackConfig,
    pub pause_on_fullscreen: bool,
    pub idle_reset_enabled: bool,
    pub idle_reset_minutes: u32,
    pub autostart: bool,
    pub theme: ThemeMode,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            eye: TrackConfig {
                enabled: true,
                interval_minutes: 20,
                duration_seconds: 20,
                mode: ReminderMode::Toast,
            },
            rest: TrackConfig {
                enabled: true,
                interval_minutes: 60,
                duration_seconds: 180,
                mode: ReminderMode::Modal,
            },
            pause_on_fullscreen: true,
            idle_reset_enabled: true,
            idle_reset_minutes: 3,
            autostart: false,
            theme: ThemeMode::Light,
        }
    }
}

impl AppConfig {
    /// Clamp values to safe bounds so corrupted config files cannot break scheduling.
    pub fn sanitize(&mut self) {
        self.eye.interval_minutes = self.eye.interval_minutes.clamp(1, 240);
        self.eye.duration_seconds = self.eye.duration_seconds.clamp(5, 3600);
        self.rest.interval_minutes = self.rest.interval_minutes.clamp(1, 240);
        self.rest.duration_seconds = self.rest.duration_seconds.clamp(10, 3600);
        self.idle_reset_minutes = self.idle_reset_minutes.clamp(1, 60);
    }

    pub fn default_path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("EyeEase").join("config.json")
    }

    pub fn load_from(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(content) => match serde_json::from_str::<AppConfig>(&content) {
                Ok(mut cfg) => {
                    cfg.sanitize();
                    cfg
                }
                Err(_) => Self::default(),
            },
            Err(_) => Self::default(),
        }
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create config dir failed: {e}"))?;
        }
        let json =
            serde_json::to_string_pretty(self).map_err(|e| format!("serialize config failed: {e}"))?;
        fs::write(path, json).map_err(|e| format!("write config failed: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid() {
        let cfg = AppConfig::default();
        assert!(cfg.eye.enabled);
        assert_eq!(cfg.eye.interval_minutes, 20);
        assert_eq!(cfg.eye.duration_seconds, 20);
        assert_eq!(cfg.eye.mode, ReminderMode::Toast);
        assert_eq!(cfg.rest.interval_minutes, 60);
        assert_eq!(cfg.rest.duration_seconds, 180);
        assert_eq!(cfg.rest.mode, ReminderMode::Modal);
    }

    #[test]
    fn config_roundtrip_and_sanitize() {
        let tmp = std::env::temp_dir().join("eyeease_test_config.json");
        let mut cfg = AppConfig::default();
        cfg.eye.interval_minutes = 0; // out of range
        cfg.rest.duration_seconds = 99999; // out of range
        cfg.theme = ThemeMode::Dark;
        cfg.save_to(&tmp).expect("save should succeed");

        let loaded = AppConfig::load_from(&tmp);
        assert_eq!(loaded.eye.interval_minutes, 1);
        assert_eq!(loaded.rest.duration_seconds, 3600);
        assert_eq!(loaded.theme, ThemeMode::Dark);
        let _ = fs::remove_file(&tmp);
    }
}
