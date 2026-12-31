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

impl ReminderMode {
    pub fn display_name(self) -> &'static str {
        match self {
            ReminderMode::Toast => "角落轻浮窗",
            ReminderMode::Modal => "居中弹窗",
            ReminderMode::Overlay => "全屏遮罩",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BreakKind {
    Eye,
    Rest,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackConfig {
    pub enabled: bool,
    pub interval_minutes: u32,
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
    pub dark_theme: bool,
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
            dark_theme: false,
        }
    }
}

impl AppConfig {
    pub fn sanitize(&mut self) {
        self.eye.interval_minutes = self.eye.interval_minutes.clamp(1, 240);
        self.eye.duration_seconds = self.eye.duration_seconds.clamp(5, 3600);
        self.rest.interval_minutes = self.rest.interval_minutes.clamp(1, 240);
        self.rest.duration_seconds = self.rest.duration_seconds.clamp(10, 3600);
        self.idle_reset_minutes = self.idle_reset_minutes.clamp(1, 60);
    }

    pub fn default_path() -> PathBuf {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("EyeEase").join("config.json");
        }
        PathBuf::from(".").join("eyeease-config.json")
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

    /// Atomic save: write temp file then rename, never panicking if AV temporarily locks the file.
    pub fn save_to(&self, path: &Path) -> bool {
        let mut clean = self.clone();
        clean.sanitize();

        if let Some(parent) = path.parent() {
            if fs::create_dir_all(parent).is_err() {
                return false;
            }
        }

        let Ok(json) = serde_json::to_string_pretty(&clean) else {
            return false;
        };

        let tmp = path.with_extension("json.tmp");
        if fs::write(&tmp, json).is_err() {
            return false;
        }
        if fs::rename(&tmp, path).is_err() {
            // Fallback on Windows if rename over existing fails due to transient lock
            let ok = fs::copy(&tmp, path).is_ok();
            let _ = fs::remove_file(&tmp);
            return ok;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_save_and_sanitize_roundtrip() {
        let tmp = std::env::temp_dir().join("eyeease_rust_cfg_test.json");
        let mut cfg = AppConfig::default();
        cfg.eye.interval_minutes = 0;
        cfg.rest.duration_seconds = 99999;
        cfg.dark_theme = true;
        assert!(cfg.save_to(&tmp));

        let loaded = AppConfig::load_from(&tmp);
        assert_eq!(loaded.eye.interval_minutes, 1);
        assert_eq!(loaded.rest.duration_seconds, 3600);
        assert!(loaded.dark_theme);
        let _ = fs::remove_file(&tmp);
    }
}
