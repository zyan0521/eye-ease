pub mod config;
pub mod platform_win;
pub mod scheduler;
pub mod tray;
pub mod window_manager;

use config::AppConfig;
use platform_win::{apply_window_mica, get_idle_seconds, is_fullscreen_or_dnd};
use scheduler::{BreakKind, BreakScheduler, ReminderEvent, SchedulerSnapshot};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use tray::{refresh_tray_menu, setup_tray, TRAY_ID};
use window_manager::{
    close_reminder_window, open_main_window, open_reminder_window, MAIN_WINDOW_LABEL,
};

pub struct AppState {
    pub config: Mutex<AppConfig>,
    pub scheduler: Mutex<BreakScheduler>,
    pub config_path: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FullStatePayload {
    pub config: AppConfig,
    pub snapshot: SchedulerSnapshot,
}

pub fn emit_state(app: &AppHandle) {
    let state = app.state::<AppState>();
    let now = chrono::Utc::now().timestamp();
    let cfg = state.config.lock().unwrap().clone();
    let snap = state.scheduler.lock().unwrap().snapshot(&cfg, now);
    let _ = app.emit(
        "state-updated",
        FullStatePayload {
            config: cfg,
            snapshot: snap,
        },
    );
}

#[tauri::command]
fn get_state(state: State<'_, AppState>) -> FullStatePayload {
    let now = chrono::Utc::now().timestamp();
    let cfg = state.config.lock().unwrap().clone();
    let snap = state.scheduler.lock().unwrap().snapshot(&cfg, now);
    FullStatePayload {
        config: cfg,
        snapshot: snap,
    }
}

#[tauri::command]
fn update_config(
    app: AppHandle,
    state: State<'_, AppState>,
    mut new_config: AppConfig,
) -> Result<FullStatePayload, String> {
    new_config.sanitize();
    let now = chrono::Utc::now().timestamp();

    let old_config = {
        let mut cfg_guard = state.config.lock().unwrap();
        let old = cfg_guard.clone();
        *cfg_guard = new_config.clone();
        cfg_guard.save_to(&state.config_path)?;
        old
    };

    // Sync Windows autostart if changed
    if old_config.autostart != new_config.autostart {
        let autostart = app.autolaunch();
        if new_config.autostart {
            let _ = autostart.enable();
        } else {
            let _ = autostart.disable();
        }
    }

    // Re-apply Mica dark/light tint if theme changed
    if old_config.theme != new_config.theme {
        if let Some(win) = app.get_webview_window(MAIN_WINDOW_LABEL) {
            apply_window_mica(&win, new_config.theme == config::ThemeMode::Dark);
        }
    }

    let snap = {
        let mut sched = state.scheduler.lock().unwrap();
        sched.apply_config(&old_config, &new_config, now);
        sched.snapshot(&new_config, now)
    };

    refresh_tray_menu(&app);
    let payload = FullStatePayload {
        config: new_config,
        snapshot: snap,
    };
    let _ = app.emit("state-updated", payload.clone());
    Ok(payload)
}

#[tauri::command]
fn preview_reminder(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: BreakKind,
) -> Result<(), String> {
    let cfg = state.config.lock().unwrap().clone();
    let (mode, duration_seconds) = match kind {
        BreakKind::Eye => (cfg.eye.mode, cfg.eye.duration_seconds),
        BreakKind::Rest => (cfg.rest.mode, cfg.rest.duration_seconds),
    };
    let ev = ReminderEvent {
        kind,
        mode,
        duration_seconds,
    };
    open_reminder_window(&app, &ev, cfg.theme)
}

#[tauri::command]
fn dismiss_reminder(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: BreakKind,
) -> Result<(), String> {
    let now = chrono::Utc::now().timestamp();
    let cfg = state.config.lock().unwrap().clone();
    {
        let mut sched = state.scheduler.lock().unwrap();
        sched.finish_reminder(kind, &cfg, now);
    }
    close_reminder_window(&app);
    emit_state(&app);
    Ok(())
}

#[tauri::command]
fn close_main_window(app: AppHandle) {
    if let Some(win) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        // Destroy WebView completely so idle background RAM returns to ~5-15 MB
        let _ = win.destroy();
    }
}

fn format_mm_ss(sec: u32) -> String {
    format!("{:02}:{:02}", sec / 60, sec % 60)
}

fn spawn_scheduler_loop(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(1));

        let now = chrono::Utc::now().timestamp();
        let idle = get_idle_seconds();
        let fullscreen = is_fullscreen_or_dnd();

        let state = app.state::<AppState>();
        let cfg = state.config.lock().unwrap().clone();

        let (due_event, snap) = {
            let mut sched = state.scheduler.lock().unwrap();
            let ev = sched.tick(&cfg, now, idle, fullscreen);
            let snap = sched.snapshot(&cfg, now);
            (ev, snap)
        };

        // Update tray tooltip with live countdowns
        if let Some(tray) = app.tray_by_id(TRAY_ID) {
            let tip = if snap.temp_paused_remaining_seconds > 0 {
                format!(
                    "EyeEase · 免打扰中 (剩余 {} 分钟)",
                    (snap.temp_paused_remaining_seconds + 59) / 60
                )
            } else {
                let eye_part = if snap.eye_enabled {
                    format!("护眼 {}", format_mm_ss(snap.eye_remaining_seconds))
                } else {
                    "护眼 已关闭".to_string()
                };
                let rest_part = if snap.rest_enabled {
                    format!("休息 {}", format_mm_ss(snap.rest_remaining_seconds))
                } else {
                    "休息 已关闭".to_string()
                };
                format!("EyeEase · {eye_part} | {rest_part}")
            };
            let _ = tray.set_tooltip(Some(&tip));
        }

        // Only emit IPC events when a WebView window is actually open
        if app.get_webview_window(MAIN_WINDOW_LABEL).is_some() {
            let _ = app.emit(
                "state-updated",
                FullStatePayload {
                    config: cfg.clone(),
                    snapshot: snap,
                },
            );
        }

        if let Some(ev) = due_event {
            let app_clone = app.clone();
            let theme = cfg.theme;
            let _ = app.run_on_main_thread(move || {
                let _ = open_reminder_window(&app_clone, &ev, theme);
            });
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let config_path = AppConfig::default_path();
    let cfg = AppConfig::load_from(&config_path);
    let now = chrono::Utc::now().timestamp();
    let scheduler = BreakScheduler::new(&cfg, now);
    let initial_theme = cfg.theme;

    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--silent"]),
        ))
        .manage(AppState {
            config: Mutex::new(cfg),
            scheduler: Mutex::new(scheduler),
            config_path,
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            update_config,
            preview_reminder,
            dismiss_reminder,
            close_main_window
        ])
        .setup(move |app| {
            let handle = app.handle();
            setup_tray(handle)?;
            spawn_scheduler_loop(handle.clone());

            // Open main window on normal launch; stay silent in tray when launched with --silent (autostart)
            let silent = std::env::args().any(|arg| arg == "--silent");
            if !silent {
                let _ = open_main_window(handle, "home", initial_theme);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building EyeEase")
        .run(|_app, event| {
            // Keep Rust tray & scheduler alive even when all WebView windows are destroyed
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
                if code.is_none() {
                    api.prevent_exit();
                }
            }
        });
}
