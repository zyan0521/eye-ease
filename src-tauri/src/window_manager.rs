use crate::config::{ReminderMode, ThemeMode};
use crate::platform_win::{apply_no_activate, apply_window_mica};
use crate::scheduler::{BreakKind, ReminderEvent};
use tauri::{AppHandle, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};

pub const MAIN_WINDOW_LABEL: &str = "main";
pub const REMINDER_WINDOW_LABEL: &str = "reminder-active";

/// Open or focus the main control/settings window on demand.
/// Closing this window destroys its WebView so background idle memory stays ~5-15 MB.
pub fn open_main_window(app: &AppHandle, page: &str, theme: ThemeMode) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        let _ = existing.unminimize();
        let _ = existing.show();
        let _ = existing.set_focus();
        let _ = existing.eval(&format!("window.location.hash = '#/main?page={page}';"));
        return Ok(());
    }

    let url = WebviewUrl::App(format!("index.html#/main?page={page}").into());
    let win = WebviewWindowBuilder::new(app, MAIN_WINDOW_LABEL, url)
        .title("EyeEase")
        .inner_size(560.0, 440.0)
        .min_inner_size(480.0, 380.0)
        .resizable(true)
        .decorations(false)
        .transparent(true)
        .center()
        .build()
        .map_err(|e| format!("create main window failed: {e}"))?;

    apply_window_mica(&win, theme == ThemeMode::Dark);
    let _ = win.show();
    let _ = win.set_focus();
    Ok(())
}

/// Close and destroy any active reminder window so its WebView memory is freed immediately.
pub fn close_reminder_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(REMINDER_WINDOW_LABEL) {
        let _ = win.destroy();
    }
}

/// Spawn the appropriate on-demand reminder window for the given ReminderEvent.
pub fn open_reminder_window(
    app: &AppHandle,
    event: &ReminderEvent,
    theme: ThemeMode,
) -> Result<(), String> {
    close_reminder_window(app);

    let kind_str = match event.kind {
        BreakKind::Eye => "eye",
        BreakKind::Rest => "rest",
    };
    let mode_str = match event.mode {
        ReminderMode::Toast => "toast",
        ReminderMode::Modal => "modal",
        ReminderMode::Overlay => "overlay",
    };
    let url = WebviewUrl::App(
        format!(
            "index.html#/reminder?kind={kind_str}&mode={mode_str}&duration={}",
            event.duration_seconds
        )
        .into(),
    );

    match event.mode {
        ReminderMode::Toast => {
            let toast_w = 340.0_f64;
            let toast_h = 168.0_f64;
            let win = WebviewWindowBuilder::new(app, REMINDER_WINDOW_LABEL, url)
                .title("EyeEase Reminder")
                .inner_size(toast_w, toast_h)
                .resizable(false)
                .decorations(false)
                .transparent(true)
                .always_on_top(true)
                .skip_taskbar(true)
                .focused(false)
                .visible(false)
                .build()
                .map_err(|e| format!("create toast window failed: {e}"))?;

            // Position cleanly in bottom-right corner above the taskbar
            if let Ok(Some(monitor)) = win.primary_monitor() {
                let scale = monitor.scale_factor();
                let size = monitor.size();
                let pos = monitor.position();
                let margin = (18.0 * scale) as i32;
                let taskbar_offset = (56.0 * scale) as i32;
                let w_px = (toast_w * scale) as i32;
                let h_px = (toast_h * scale) as i32;
                let x = pos.x + (size.width as i32) - w_px - margin;
                let y = pos.y + (size.height as i32) - h_px - taskbar_offset;
                let _ = win.set_position(PhysicalPosition::new(x, y));
            }

            apply_no_activate(&win);
            let _ = win.show();
        }
        ReminderMode::Modal => {
            let win = WebviewWindowBuilder::new(app, REMINDER_WINDOW_LABEL, url)
                .title("EyeEase Reminder")
                .inner_size(400.0, 260.0)
                .resizable(false)
                .decorations(false)
                .transparent(true)
                .always_on_top(true)
                .skip_taskbar(true)
                .center()
                .build()
                .map_err(|e| format!("create modal window failed: {e}"))?;

            apply_window_mica(&win, theme == ThemeMode::Dark);
            let _ = win.show();
            let _ = win.set_focus();
        }
        ReminderMode::Overlay => {
            let win = WebviewWindowBuilder::new(app, REMINDER_WINDOW_LABEL, url)
                .title("EyeEase Break")
                .fullscreen(true)
                .resizable(false)
                .decorations(false)
                .transparent(true)
                .always_on_top(true)
                .skip_taskbar(true)
                .build()
                .map_err(|e| format!("create overlay window failed: {e}"))?;

            let _ = win.show();
            let _ = win.set_focus();
        }
    }

    Ok(())
}
