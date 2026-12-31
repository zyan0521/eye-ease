use crate::config::{AppConfig, ReminderMode};
use crate::window_manager::open_main_window;
use crate::AppState;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

pub const TRAY_ID: &str = "eyeease-tray";

fn build_tray_menu(
    app: &AppHandle,
    cfg: &AppConfig,
    is_temp_paused: bool,
) -> tauri::Result<Menu<tauri::Wry>> {
    // Cascading submenu for Eye reminder mode
    let eye_toast = CheckMenuItem::with_id(
        app,
        "mode_eye_toast",
        "角落轻浮窗",
        true,
        cfg.eye.mode == ReminderMode::Toast,
        None::<&str>,
    )?;
    let eye_modal = CheckMenuItem::with_id(
        app,
        "mode_eye_modal",
        "居中弹窗",
        true,
        cfg.eye.mode == ReminderMode::Modal,
        None::<&str>,
    )?;
    let eye_overlay = CheckMenuItem::with_id(
        app,
        "mode_eye_overlay",
        "全屏遮罩",
        true,
        cfg.eye.mode == ReminderMode::Overlay,
        None::<&str>,
    )?;
    let eye_sub = Submenu::with_items(
        app,
        "护眼提醒方式",
        true,
        &[&eye_toast, &eye_modal, &eye_overlay],
    )?;

    // Cascading submenu for Rest reminder mode
    let rest_toast = CheckMenuItem::with_id(
        app,
        "mode_rest_toast",
        "角落轻浮窗",
        true,
        cfg.rest.mode == ReminderMode::Toast,
        None::<&str>,
    )?;
    let rest_modal = CheckMenuItem::with_id(
        app,
        "mode_rest_modal",
        "居中弹窗",
        true,
        cfg.rest.mode == ReminderMode::Modal,
        None::<&str>,
    )?;
    let rest_overlay = CheckMenuItem::with_id(
        app,
        "mode_rest_overlay",
        "全屏遮罩",
        true,
        cfg.rest.mode == ReminderMode::Overlay,
        None::<&str>,
    )?;
    let rest_sub = Submenu::with_items(
        app,
        "休息提醒方式",
        true,
        &[&rest_toast, &rest_modal, &rest_overlay],
    )?;

    let pause_fs = CheckMenuItem::with_id(
        app,
        "toggle_fullscreen_pause",
        "全屏时自动暂停",
        true,
        cfg.pause_on_fullscreen,
        None::<&str>,
    )?;
    let idle_reset = CheckMenuItem::with_id(
        app,
        "toggle_idle_reset",
        format!("离开 {} 分钟自动重置", cfg.idle_reset_minutes),
        true,
        cfg.idle_reset_enabled,
        None::<&str>,
    )?;
    let temp_pause = CheckMenuItem::with_id(
        app,
        "toggle_temp_pause",
        if is_temp_paused {
            "恢复提醒"
        } else {
            "临时免打扰 1 小时"
        },
        true,
        is_temp_paused,
        None::<&str>,
    )?;

    let open_home = MenuItem::with_id(app, "open_home", "打开主界面", true, None::<&str>)?;
    let open_settings = MenuItem::with_id(app, "open_settings", "设置...", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;

    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let sep3 = PredefinedMenuItem::separator(app)?;

    Menu::with_items(
        app,
        &[
            &eye_sub,
            &rest_sub,
            &sep1,
            &pause_fs,
            &idle_reset,
            &sep2,
            &temp_pause,
            &sep3,
            &open_home,
            &open_settings,
            &quit,
        ],
    )
}

pub fn refresh_tray_menu(app: &AppHandle) {
    let state = app.state::<AppState>();
    let (cfg, is_paused) = {
        let cfg = state.config.lock().unwrap().clone();
        let now = chrono::Utc::now().timestamp();
        let is_paused = state.scheduler.lock().unwrap().is_temp_paused(now);
        (cfg, is_paused)
    };

    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        if let Ok(menu) = build_tray_menu(app, &cfg, is_paused) {
            let _ = tray.set_menu(Some(menu));
        }
    }
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let state = app.state::<AppState>();
    let cfg = state.config.lock().unwrap().clone();
    let menu = build_tray_menu(app, &cfg, false)?;

    let icon = app
        .default_window_icon()
        .cloned()
        .expect("default window icon must be bundled");

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip("EyeEase")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                let theme = app.state::<AppState>().config.lock().unwrap().theme;
                let _ = open_main_window(app, "home", theme);
            }
        })
        .on_menu_event(|app, event| {
            let id = event.id().as_ref();
            let state = app.state::<AppState>();
            let now = chrono::Utc::now().timestamp();

            match id {
                "mode_eye_toast" => update_mode(app, true, ReminderMode::Toast),
                "mode_eye_modal" => update_mode(app, true, ReminderMode::Modal),
                "mode_eye_overlay" => update_mode(app, true, ReminderMode::Overlay),
                "mode_rest_toast" => update_mode(app, false, ReminderMode::Toast),
                "mode_rest_modal" => update_mode(app, false, ReminderMode::Modal),
                "mode_rest_overlay" => update_mode(app, false, ReminderMode::Overlay),
                "toggle_fullscreen_pause" => {
                    let mut cfg = state.config.lock().unwrap();
                    cfg.pause_on_fullscreen = !cfg.pause_on_fullscreen;
                    let _ = cfg.save_to(&state.config_path);
                    drop(cfg);
                    refresh_tray_menu(app);
                    crate::emit_state(app);
                }
                "toggle_idle_reset" => {
                    let mut cfg = state.config.lock().unwrap();
                    cfg.idle_reset_enabled = !cfg.idle_reset_enabled;
                    let _ = cfg.save_to(&state.config_path);
                    drop(cfg);
                    refresh_tray_menu(app);
                    crate::emit_state(app);
                }
                "toggle_temp_pause" => {
                    let mut sched = state.scheduler.lock().unwrap();
                    if sched.is_temp_paused(now) {
                        sched.set_temp_pause(None, now);
                    } else {
                        sched.set_temp_pause(Some(60), now);
                    }
                    drop(sched);
                    refresh_tray_menu(app);
                    crate::emit_state(app);
                }
                "open_home" => {
                    let theme = state.config.lock().unwrap().theme;
                    let _ = open_main_window(app, "home", theme);
                }
                "open_settings" => {
                    let theme = state.config.lock().unwrap().theme;
                    let _ = open_main_window(app, "settings", theme);
                }
                "quit" => {
                    app.exit(0);
                }
                _ => {}
            }
        })
        .build(app)?;

    Ok(())
}

fn update_mode(app: &AppHandle, is_eye: bool, mode: ReminderMode) {
    let state = app.state::<AppState>();
    {
        let mut cfg = state.config.lock().unwrap();
        if is_eye {
            cfg.eye.mode = mode;
        } else {
            cfg.rest.mode = mode;
        }
        let _ = cfg.save_to(&state.config_path);
    }
    refresh_tray_menu(app);
    crate::emit_state(app);
}
