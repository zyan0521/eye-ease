#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod scheduler;

#[cfg(target_os = "windows")]
mod d2d;
#[cfg(target_os = "windows")]
mod tray;
#[cfg(target_os = "windows")]
mod ui_main;
#[cfg(target_os = "windows")]
mod ui_reminder;
#[cfg(target_os = "windows")]
mod win_api;

#[cfg(not(target_os = "windows"))]
fn main() {
    println!("EyeEase is a Windows native application. Run `cargo test` to verify core logic.");
}

#[cfg(target_os = "windows")]
fn main() {
    win_main::run();
}

#[cfg(target_os = "windows")]
mod win_main {
    use crate::config::{AppConfig, BreakKind, ReminderMode};
    use crate::d2d::{D2dFactories, WindowSurface};
    use crate::scheduler::{BreakScheduler, ReminderEvent};
    use crate::tray::{
        TrayIcon, CMD_EYE_MODAL, CMD_EYE_OVERLAY, CMD_EYE_TOAST, CMD_OPEN_HOME, CMD_OPEN_SETTINGS,
        CMD_QUIT, CMD_REST_MODAL, CMD_REST_OVERLAY, CMD_REST_TOAST, CMD_TOGGLE_FULLSCREEN,
        CMD_TOGGLE_IDLE, CMD_TOGGLE_STOP, CMD_TOGGLE_TEMP_1H, WM_TRAY_CALLBACK, WM_WAKE_APP,
    };
    use crate::ui_main::{EditorState, HitAction, MainUiState, Page, MAIN_H, MAIN_W};
    use crate::ui_reminder::{ReminderHit, ReminderUi, MODAL_H, MODAL_W, TOAST_H, TOAST_W};
    use crate::win_api::{
        apply_acrylic_blur_behind, apply_win11_mica, enable_per_monitor_dpi_v2, get_idle_seconds,
        get_system_accent_rgb, get_window_dpi, is_autostart_enabled, is_fullscreen_or_dnd,
        set_autostart, to_wide, trim_working_set,
    };
    use std::cell::RefCell;
    use std::time::{SystemTime, UNIX_EPOCH};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, D2DERR_RECREATE_TARGET, ERROR_ALREADY_EXISTS, HANDLE, HWND,
        LPARAM, LRESULT, RECT, WPARAM,
    };
    use windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U;
    use windows::Win32::Graphics::Gdi::{InvalidateRect, ValidateRect};
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::Controls::WM_MOUSELEAVE;
    use windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, ReleaseCapture, SetCapture, TrackMouseEvent, UnregisterHotKey,
        HOT_KEY_MODIFIERS, TME_LEAVE, TRACKMOUSEEVENT, VK_BACK, VK_ESCAPE, VK_RETURN, VK_TAB,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW,
        GetClientRect, GetMessageW, GetSystemMetrics, KillTimer, LoadCursorW, LoadIconW,
        PostMessageW, PostQuitMessage, RegisterClassW, SetForegroundWindow, SetTimer, ShowWindow,
        SystemParametersInfoW, TranslateMessage, CW_USEDEFAULT, HICON, IDC_ARROW, MSG,
        SM_CXSCREEN, SM_CYSCREEN, SPI_GETWORKAREA, SW_RESTORE, SW_SHOW, SW_SHOWNOACTIVATE,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CAPTURECHANGED,
        WM_CHAR, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_DPICHANGED, WM_HOTKEY, WM_KEYDOWN,
        WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP, WM_SIZE, WM_TIMER,
        WNDCLASSW, WS_CAPTION, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_MINIMIZEBOX,
        WS_OVERLAPPED, WS_POPUP, WS_SYSMENU,
    };

    const CONTROLLER_CLASS: &str = "EyeEaseControllerClass_v1";
    const MAIN_CLASS: &str = "EyeEaseMainWindowClass_v1";
    const REMINDER_CLASS: &str = "EyeEaseReminderWindowClass_v1";

    const TIMER_SCHEDULER_1S: usize = 1;
    const TIMER_TRIM_MEM: usize = 2;
    const TIMER_REMINDER_1S: usize = 10;
    const TIMER_REMINDER_ANIM: usize = 11;
    const HOTKEY_REMINDER_ESC: i32 = 1;

    struct HandleGuard(HANDLE);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    struct ComGuard;
    impl Drop for ComGuard {
        fn drop(&mut self) {
            unsafe {
                CoUninitialize();
            }
        }
    }

    struct MainWinData {
        hwnd: HWND,
        surface: Option<WindowSurface>,
        ui: MainUiState,
        tracking_mouse: bool,
        pressed_action: Option<HitAction>,
    }

    struct ReminderWinData {
        hwnd: HWND,
        surface: Option<WindowSurface>,
        ui: ReminderUi,
        tracking_mouse: bool,
        pressed_hit: Option<ReminderHit>,
        esc_hotkey_registered: bool,
    }

    struct AppCore {
        controller_hwnd: HWND,
        factories: D2dFactories,
        config_path: std::path::PathBuf,
        config: AppConfig,
        scheduler: BreakScheduler,
        accent_rgb: (f32, f32, f32),
        tray: Option<TrayIcon>,
        main_win: Option<MainWinData>,
        real_reminder: Option<ReminderWinData>,
        preview_reminder: Option<ReminderWinData>,
    }

    thread_local! {
        static APP: RefCell<Option<AppCore>> = const { RefCell::new(None) };
    }

    fn now_secs() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }

    fn loword_i16(l: isize) -> f32 {
        (l as u16 as i16) as f32
    }

    fn hiword_i16(l: isize) -> f32 {
        (((l >> 16) as u16) as i16) as f32
    }

    fn request_mouse_leave(hwnd: HWND) {
        let mut tme = TRACKMOUSEEVENT {
            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: hwnd,
            dwHoverTime: 0,
        };
        unsafe {
            let _ = TrackMouseEvent(&mut tme);
        }
    }

    pub fn run() {
        enable_per_monitor_dpi_v2();

        // Single-instance check: if already running, wake existing instance and exit cleanly
        let mutex_name = to_wide("EyeEase_SingleInstance_Rust_v1");
        let _mutex_guard = unsafe { CreateMutexW(None, true, PCWSTR(mutex_name.as_ptr())) }
            .ok()
            .map(HandleGuard);
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            let cls = to_wide(CONTROLLER_CLASS);
            if let Ok(existing) = unsafe { FindWindowW(PCWSTR(cls.as_ptr()), PCWSTR::null()) } {
                unsafe {
                    let _ = PostMessageW(existing, WM_WAKE_APP, WPARAM(0), LPARAM(0));
                }
            }
            return;
        }

        let com_ok = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        let _com_guard = com_ok.then_some(ComGuard);

        let Ok(factories) = D2dFactories::new() else {
            return;
        };

        register_window_classes();

        let ctrl_cls = to_wide(CONTROLLER_CLASS);
        let hinst = unsafe { GetModuleHandleW(None).unwrap_or_default() };
        let Ok(controller_hwnd) = (unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(ctrl_cls.as_ptr()),
                PCWSTR::null(),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                None,
                None,
                hinst,
                None,
            )
        }) else {
            return;
        };

        let config_path = AppConfig::default_path();
        let mut config = AppConfig::load_from(&config_path);

        // Sync autostart toggle with real Windows Registry
        let reg_auto = is_autostart_enabled();
        if config.autostart != reg_auto {
            config.autostart = reg_auto;
            config.save_to(&config_path);
        } else if reg_auto {
            set_autostart(true);
        }

        let scheduler = BreakScheduler::new(&config, now_secs());
        let accent_rgb = get_system_accent_rgb();
        let tray = TrayIcon::new(controller_hwnd);

        APP.with(|cell| {
            *cell.borrow_mut() = Some(AppCore {
                controller_hwnd,
                factories,
                config_path,
                config,
                scheduler,
                accent_rgb,
                tray: Some(tray),
                main_win: None,
                real_reminder: None,
                preview_reminder: None,
            });
        });

        // Start 1-second background scheduler timer on controller HWND
        unsafe {
            let _ = SetTimer(controller_hwnd, TIMER_SCHEDULER_1S, 1000, None);
        }

        let silent = std::env::args().any(|a| a.eq_ignore_ascii_case("--silent"));
        if !silent {
            open_main_window(Some(false));
        } else {
            trim_working_set();
        }

        let mut msg = MSG::default();
        unsafe {
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        APP.with(|cell| {
            *cell.borrow_mut() = None;
        });
    }

    fn register_window_classes() {
        let hinst = unsafe { GetModuleHandleW(None).unwrap_or_default() };
        let cursor = unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() };
        let app_icon = unsafe {
            LoadIconW(hinst, PCWSTR(1usize as *const u16)).unwrap_or_default()
        };

        for (name, proc, icon) in [
            (
                CONTROLLER_CLASS,
                controller_wndproc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
                HICON::default(),
            ),
            (MAIN_CLASS, main_wndproc, app_icon),
            (REMINDER_CLASS, reminder_wndproc, HICON::default()),
        ] {
            let wide = to_wide(name);
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: hinst.into(),
                hCursor: cursor,
                hIcon: icon,
                lpszClassName: PCWSTR(wide.as_ptr()),
                ..Default::default()
            };
            unsafe {
                RegisterClassW(&wc);
            }
        }
    }

    fn open_main_window(open_settings: Option<bool>) {
        let existing_hwnd = APP.with(|cell| {
            let mut opt = cell.borrow_mut();
            let app = opt.as_mut()?;
            if let Some(mw) = app.main_win.as_mut() {
                if let Some(settings) = open_settings {
                    mw.ui.page = if settings { Page::Settings } else { Page::Home };
                    mw.ui.editor = None;
                }
                return Some(mw.hwnd);
            }
            None
        });

        if let Some(hwnd) = existing_hwnd {
            unsafe {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
                let _ = InvalidateRect(hwnd, None, false);
            }
            return;
        }

        // Create crisp fixed-size Win11 window (Minimize & Close ONLY, no Maximize!)
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let cls = to_wide(MAIN_CLASS);
        let title = to_wide("EyeEase");
        let hinst = unsafe { GetModuleHandleW(None).unwrap_or_default() };

        let Ok(hwnd) = (unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(cls.as_ptr()),
                PCWSTR(title.as_ptr()),
                style,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                MAIN_W as i32,
                MAIN_H as i32,
                None,
                None,
                hinst,
                None,
            )
        }) else {
            return;
        };

        // Adjust outer window rect for exact 560x365 logical DIPs at current monitor DPI & center it
        let dpi = get_window_dpi(hwnd);
        let scale = dpi / 96.0;
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: (MAIN_W * scale).round() as i32,
            bottom: (MAIN_H * scale).round() as i32,
        };
        unsafe {
            let _ = AdjustWindowRectExForDpi(&mut rc, style, false, WINDOW_EX_STYLE(0), dpi as u32);
            let win_w = rc.right - rc.left;
            let win_h = rc.bottom - rc.top;
            let screen_w = GetSystemMetrics(SM_CXSCREEN);
            let screen_h = GetSystemMetrics(SM_CYSCREEN);
            let x = (screen_w - win_w) / 2;
            let y = (screen_h - win_h) / 2;
            let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
                hwnd,
                None,
                x,
                y,
                win_w,
                win_h,
                windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER,
            );
        }

        let dark = APP.with(|cell| {
            let mut opt = cell.borrow_mut();
            let app = opt.as_mut().unwrap();
            let surface = app.factories.create_surface(hwnd).ok();
            app.main_win = Some(MainWinData {
                hwnd,
                surface,
                ui: MainUiState::new(open_settings.unwrap_or(false)),
                tracking_mouse: false,
                pressed_action: None,
            });
            app.config.dark_theme
        });

        apply_win11_mica(hwnd, dark);

        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
            let _ = InvalidateRect(hwnd, None, false);
        }
    }

    fn spawn_reminder_window(ev: ReminderEvent, is_preview: bool) {
        // Close existing window of the same channel (preview and real reminders are strictly isolated)
        let prev_hwnd = APP.with(|cell| {
            let opt = cell.borrow();
            let app = opt.as_ref()?;
            if is_preview {
                app.preview_reminder.as_ref().map(|w| w.hwnd)
            } else {
                app.real_reminder.as_ref().map(|w| w.hwnd)
            }
        });
        if let Some(h) = prev_hwnd {
            unsafe {
                let _ = DestroyWindow(h);
            }
        }

        let (dark, cls, hinst) = APP.with(|cell| {
            let d = cell.borrow().as_ref().map(|a| a.config.dark_theme).unwrap_or(false);
            (d, to_wide(REMINDER_CLASS), unsafe { GetModuleHandleW(None).unwrap_or_default() })
        });

        let ex_style = match ev.mode {
            ReminderMode::Toast => WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            ReminderMode::Modal | ReminderMode::Overlay => WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        };

        let Ok(hwnd) = (unsafe {
            CreateWindowExW(
                ex_style,
                PCWSTR(cls.as_ptr()),
                PCWSTR::null(),
                WS_POPUP,
                0,
                0,
                100,
                100,
                None,
                None,
                hinst,
                None,
            )
        }) else {
            if !is_preview {
                APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        app.scheduler.finish_reminder(ev.kind, &app.config, now_secs());
                    }
                });
            }
            return;
        };

        let dpi = get_window_dpi(hwnd);
        let scale = dpi / 96.0;
        let (x, y, w, h) = match ev.mode {
            ReminderMode::Toast => {
                let mut wa = RECT::default();
                unsafe {
                    let _ = SystemParametersInfoW(
                        SPI_GETWORKAREA,
                        0,
                        Some(&mut wa as *mut RECT as *mut core::ffi::c_void),
                        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
                    );
                }
                let ww = (TOAST_W * scale).round() as i32;
                let wh = (TOAST_H * scale).round() as i32;
                let margin = (14.0 * scale).round() as i32;
                (wa.right - ww - margin, wa.bottom - wh - margin, ww, wh)
            }
            ReminderMode::Modal => {
                let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) };
                let sh = unsafe { GetSystemMetrics(SM_CYSCREEN) };
                let ww = (MODAL_W * scale).round() as i32;
                let wh = (MODAL_H * scale).round() as i32;
                ((sw - ww) / 2, (sh - wh) / 2, ww, wh)
            }
            ReminderMode::Overlay => {
                let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) };
                let sh = unsafe { GetSystemMetrics(SM_CYSCREEN) };
                (0, 0, sw, sh)
            }
        };

        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
                hwnd,
                None,
                x,
                y,
                w,
                h,
                windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER,
            );
        }

        match ev.mode {
            ReminderMode::Overlay => apply_acrylic_blur_behind(hwnd, dark),
            ReminderMode::Modal | ReminderMode::Toast => apply_win11_mica(hwnd, dark),
        }

        let is_overlay = ev.mode == ReminderMode::Overlay;
        let is_toast = ev.mode == ReminderMode::Toast;
        let esc_hotkey_registered = if !is_toast {
            unsafe {
                RegisterHotKey(
                    hwnd,
                    HOTKEY_REMINDER_ESC,
                    HOT_KEY_MODIFIERS(0),
                    VK_ESCAPE.0 as u32,
                )
                .is_ok()
            }
        } else {
            false
        };

        APP.with(|cell| {
            let mut opt = cell.borrow_mut();
            let app = opt.as_mut().unwrap();
            let surface = app.factories.create_surface(hwnd).ok();
            let data = ReminderWinData {
                hwnd,
                surface,
                ui: ReminderUi::new(ev, is_preview, dark),
                tracking_mouse: false,
                pressed_hit: None,
                esc_hotkey_registered,
            };
            if is_preview {
                app.preview_reminder = Some(data);
            } else {
                app.real_reminder = Some(data);
            }
        });

        unsafe {
            let _ = SetTimer(hwnd, TIMER_REMINDER_1S, 1000, None);
            if is_overlay {
                let _ = SetTimer(hwnd, TIMER_REMINDER_ANIM, 33, None); // ~30fps smooth fade & breathing
            }
            if is_toast {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            } else {
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = SetForegroundWindow(hwnd);
            }
            let _ = InvalidateRect(hwnd, None, false);
        }
    }

    fn dismiss_real_reminder_if_open() {
        let hwnd = APP.with(|cell| {
            cell.borrow()
                .as_ref()
                .and_then(|a| a.real_reminder.as_ref().map(|w| w.hwnd))
        });
        if let Some(h) = hwnd {
            unsafe {
                let _ = DestroyWindow(h);
            }
        }
    }

    fn schedule_trim_if_idle() {
        APP.with(|cell| {
            if let Some(app) = cell.borrow().as_ref() {
                if app.main_win.is_none()
                    && app.real_reminder.is_none()
                    && app.preview_reminder.is_none()
                {
                    unsafe {
                        let _ = SetTimer(app.controller_hwnd, TIMER_TRIM_MEM, 350, None);
                    }
                }
            }
        });
    }

    fn repaint_main() {
        let hwnd = APP.with(|cell| cell.borrow().as_ref().and_then(|a| a.main_win.as_ref().map(|w| w.hwnd)));
        if let Some(h) = hwnd {
            unsafe {
                let _ = InvalidateRect(h, None, false);
            }
        }
    }

    fn update_config_with<F: FnOnce(&mut AppConfig)>(f: F) {
        let (theme_changed_hwnd, dismiss_hwnd) = APP.with(|cell| {
            let mut opt = cell.borrow_mut();
            let Some(app) = opt.as_mut() else {
                return (None, None);
            };
            let old = app.config.clone();
            f(&mut app.config);
            app.config.sanitize();
            app.config.save_to(&app.config_path);

            if old.autostart != app.config.autostart {
                set_autostart(app.config.autostart);
            }
            app.scheduler.apply_config(&old, &app.config, now_secs());

            let active = app.scheduler.active_reminder_kind();
            let should_dismiss = (old.eye.enabled && !app.config.eye.enabled && active == Some(BreakKind::Eye))
                || (old.rest.enabled && !app.config.rest.enabled && active == Some(BreakKind::Rest));
            let dismiss_h = if should_dismiss {
                app.real_reminder.as_ref().map(|w| w.hwnd)
            } else {
                None
            };

            let snap = app.scheduler.snapshot(&app.config, now_secs());
            if let Some(tray) = app.tray.as_mut() {
                tray.update_tooltip(&snap);
            }

            let theme_h = if old.dark_theme != app.config.dark_theme {
                app.main_win.as_ref().map(|w| (w.hwnd, app.config.dark_theme))
            } else {
                None
            };
            (theme_h, dismiss_h)
        });

        if let Some(h) = dismiss_hwnd {
            unsafe {
                let _ = DestroyWindow(h);
            }
        }
        if let Some((hwnd, dark)) = theme_changed_hwnd {
            apply_win11_mica(hwnd, dark);
        }
        repaint_main();
    }

    unsafe extern "system" fn controller_wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_TIMER => {
                if wparam.0 == TIMER_SCHEDULER_1S {
                    let (due, dismiss_hwnd) = APP.with(|cell| {
                        let mut opt = cell.borrow_mut();
                        let Some(app) = opt.as_mut() else {
                            return (None, None);
                        };
                        let now = now_secs();
                        let idle = get_idle_seconds();
                        let own_visible =
                            app.real_reminder.is_some() || app.preview_reminder.is_some();
                        let fs = !own_visible && is_fullscreen_or_dnd();

                        let res = app.scheduler.tick(&app.config, now, idle, fs);
                        let snap = app.scheduler.snapshot(&app.config, now);
                        if let Some(tray) = app.tray.as_mut() {
                            tray.update_tooltip(&snap);
                        }
                        let dismiss_h = if res.dismiss_active_reminder {
                            app.real_reminder.as_ref().map(|w| w.hwnd)
                        } else {
                            None
                        };
                        (res.due_event, dismiss_h)
                    });

                    if let Some(h) = dismiss_hwnd {
                        let _ = DestroyWindow(h);
                    }
                    repaint_main();
                    if let Some(ev) = due {
                        spawn_reminder_window(ev, false);
                    }
                    return LRESULT(0);
                } else if wparam.0 == TIMER_TRIM_MEM {
                    let _ = KillTimer(hwnd, TIMER_TRIM_MEM);
                    let should_trim = APP.with(|cell| {
                        cell.borrow().as_ref().is_some_and(|a| {
                            a.main_win.is_none()
                                && a.real_reminder.is_none()
                                && a.preview_reminder.is_none()
                        })
                    });
                    if should_trim {
                        trim_working_set();
                    }
                    return LRESULT(0);
                }
            }
            WM_WAKE_APP => {
                open_main_window(None);
                return LRESULT(0);
            }
            WM_TRAY_CALLBACK => {
                let evt = (lparam.0 & 0xFFFF) as u32;
                if evt == WM_LBUTTONUP {
                    open_main_window(None);
                    return LRESULT(0);
                } else if evt == WM_RBUTTONUP {
                    // Snapshot state and DROP the RefCell borrow before TrackPopupMenu!
                    let menu_state = APP.with(|cell| {
                        let opt = cell.borrow();
                        let app = opt.as_ref()?;
                        let now = now_secs();
                        Some((
                            app.config.clone(),
                            app.scheduler.is_manual_paused(),
                            app.scheduler.is_temp_paused(now),
                        ))
                    });
                    if let Some((cfg, manual_paused, temp_paused)) = menu_state {
                        TrayIcon::show_context_menu_for(hwnd, &cfg, manual_paused, temp_paused);
                    }
                    return LRESULT(0);
                }
            }
            WM_COMMAND => {
                let cmd = wparam.0 & 0xFFFF;
                match cmd {
                    CMD_EYE_TOAST => update_config_with(|c| c.eye.mode = ReminderMode::Toast),
                    CMD_EYE_MODAL => update_config_with(|c| c.eye.mode = ReminderMode::Modal),
                    CMD_EYE_OVERLAY => update_config_with(|c| c.eye.mode = ReminderMode::Overlay),
                    CMD_REST_TOAST => update_config_with(|c| c.rest.mode = ReminderMode::Toast),
                    CMD_REST_MODAL => update_config_with(|c| c.rest.mode = ReminderMode::Modal),
                    CMD_REST_OVERLAY => update_config_with(|c| c.rest.mode = ReminderMode::Overlay),
                    CMD_TOGGLE_FULLSCREEN => {
                        update_config_with(|c| c.pause_on_fullscreen = !c.pause_on_fullscreen)
                    }
                    CMD_TOGGLE_IDLE => {
                        update_config_with(|c| c.idle_reset_enabled = !c.idle_reset_enabled)
                    }
                    CMD_TOGGLE_STOP => {
                        let paused_now = APP.with(|cell| {
                            if let Some(app) = cell.borrow_mut().as_mut() {
                                let now = now_secs();
                                app.scheduler.toggle_manual_paused(now);
                                let snap = app.scheduler.snapshot(&app.config, now);
                                if let Some(tray) = app.tray.as_mut() {
                                    tray.update_tooltip(&snap);
                                }
                                return app.scheduler.is_manual_paused();
                            }
                            false
                        });
                        if paused_now {
                            dismiss_real_reminder_if_open();
                        }
                        repaint_main();
                    }
                    CMD_TOGGLE_TEMP_1H => {
                        let temp_now = APP.with(|cell| {
                            if let Some(app) = cell.borrow_mut().as_mut() {
                                let now = now_secs();
                                if app.scheduler.is_temp_paused(now) {
                                    app.scheduler.set_temp_pause(None, now);
                                } else {
                                    app.scheduler.set_temp_pause(Some(60), now);
                                }
                                let snap = app.scheduler.snapshot(&app.config, now);
                                if let Some(tray) = app.tray.as_mut() {
                                    tray.update_tooltip(&snap);
                                }
                                return app.scheduler.is_temp_paused(now);
                            }
                            false
                        });
                        if temp_now {
                            dismiss_real_reminder_if_open();
                        }
                        repaint_main();
                    }
                    CMD_OPEN_HOME => open_main_window(Some(false)),
                    CMD_OPEN_SETTINGS => open_main_window(Some(true)),
                    CMD_QUIT => {
                        let _ = KillTimer(hwnd, TIMER_SCHEDULER_1S);
                        let _ = KillTimer(hwnd, TIMER_TRIM_MEM);
                        let open_windows: Vec<HWND> = APP.with(|cell| {
                            let mut v = Vec::new();
                            if let Some(app) = cell.borrow_mut().as_mut() {
                                if let Some(w) = app.main_win.as_ref() {
                                    v.push(w.hwnd);
                                }
                                if let Some(w) = app.real_reminder.as_ref() {
                                    v.push(w.hwnd);
                                }
                                if let Some(w) = app.preview_reminder.as_ref() {
                                    v.push(w.hwnd);
                                }
                                // Remove tray icon while controller_hwnd is still alive
                                app.tray = None;
                            }
                            v
                        });
                        for w in open_windows {
                            let _ = DestroyWindow(w);
                        }
                        let _ = DestroyWindow(hwnd);
                        PostQuitMessage(0);
                    }
                    _ => {}
                }
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    unsafe extern "system" fn main_wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_PAINT => {
                let mut recreate = false;
                APP.with(|cell| {
                    let mut opt = cell.borrow_mut();
                    let Some(app) = opt.as_mut() else { return };
                    let snap = app.scheduler.snapshot(&app.config, now_secs());
                    let accent = app.accent_rgb;
                    let cfg = app.config.clone();
                    if let Some(mw) = app.main_win.as_mut() {
                        if mw.surface.is_none() {
                            mw.surface = app.factories.create_surface(hwnd).ok();
                        }
                        if let Some(surface) = mw.surface.as_ref() {
                            if let Err(e) = mw.ui.render(surface, &app.factories, &cfg, &snap, accent) {
                                if e.code() == D2DERR_RECREATE_TARGET {
                                    mw.surface = None;
                                    recreate = true;
                                }
                            }
                        }
                    }
                });
                let _ = ValidateRect(hwnd, None);
                if recreate {
                    let _ = InvalidateRect(hwnd, None, false);
                }
                return LRESULT(0);
            }
            WM_SIZE => {
                APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        if let Some(mw) = app.main_win.as_mut() {
                            if let Some(surface) = mw.surface.as_ref() {
                                let mut rc = RECT::default();
                                let _ = GetClientRect(hwnd, &mut rc);
                                let _ = surface.rt.Resize(&D2D_SIZE_U {
                                    width: (rc.right - rc.left).max(1) as u32,
                                    height: (rc.bottom - rc.top).max(1) as u32,
                                });
                            }
                        }
                    }
                });
                return LRESULT(0);
            }
            WM_DPICHANGED => {
                let dpi = (wparam.0 & 0xFFFF) as f32;
                if lparam.0 != 0 {
                    let suggested = *(lparam.0 as *const RECT);
                    let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
                        hwnd,
                        None,
                        suggested.left,
                        suggested.top,
                        suggested.right - suggested.left,
                        suggested.bottom - suggested.top,
                        windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER
                            | windows::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE,
                    );
                }
                if dpi > 0.0 {
                    APP.with(|cell| {
                        if let Some(app) = cell.borrow_mut().as_mut() {
                            if let Some(mw) = app.main_win.as_mut() {
                                if let Some(surface) = mw.surface.as_ref() {
                                    surface.rt.SetDpi(dpi, dpi);
                                }
                            }
                        }
                    });
                }
                let _ = InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            WM_MOUSEMOVE => {
                let scale = get_window_dpi(hwnd) / 96.0;
                let x = loword_i16(lparam.0) / scale;
                let y = hiword_i16(lparam.0) / scale;
                let need_track = APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        if let Some(mw) = app.main_win.as_mut() {
                            mw.ui.hover_pos = Some((x, y));
                            if !mw.tracking_mouse {
                                mw.tracking_mouse = true;
                                return true;
                            }
                        }
                    }
                    false
                });
                if need_track {
                    request_mouse_leave(hwnd);
                }
                let _ = InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            WM_MOUSELEAVE => {
                APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        if let Some(mw) = app.main_win.as_mut() {
                            mw.tracking_mouse = false;
                            mw.ui.hover_pos = None;
                        }
                    }
                });
                let _ = InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            WM_LBUTTONDOWN => {
                let scale = get_window_dpi(hwnd) / 96.0;
                let x = loword_i16(lparam.0) / scale;
                let y = hiword_i16(lparam.0) / scale;
                let pressed = APP.with(|cell| {
                    let mut opt = cell.borrow_mut();
                    let app = opt.as_mut()?;
                    let mw = app.main_win.as_mut()?;
                    let act = mw.ui.hit_test(x, y);
                    mw.pressed_action = act;
                    act
                });
                if pressed.is_some() {
                    SetCapture(hwnd);
                }
                return LRESULT(0);
            }
            WM_LBUTTONUP => {
                let scale = get_window_dpi(hwnd) / 96.0;
                let x = loword_i16(lparam.0) / scale;
                let y = hiword_i16(lparam.0) / scale;
                let action = APP.with(|cell| {
                    let mut opt = cell.borrow_mut();
                    let app = opt.as_mut()?;
                    let mw = app.main_win.as_mut()?;
                    let pressed = mw.pressed_action.take()?;
                    let released = mw.ui.hit_test(x, y)?;
                    if pressed == released {
                        Some(released)
                    } else {
                        None
                    }
                });
                let _ = ReleaseCapture();
                if let Some(act) = action {
                    handle_main_action(act);
                }
                return LRESULT(0);
            }
            WM_CAPTURECHANGED => {
                APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        if let Some(mw) = app.main_win.as_mut() {
                            mw.pressed_action = None;
                        }
                    }
                });
                return LRESULT(0);
            }
            WM_CHAR => {
                if let Some(ch) = char::from_u32(wparam.0 as u32) {
                    if ch.is_ascii_digit() {
                        let handled = APP.with(|cell| {
                            if let Some(app) = cell.borrow_mut().as_mut() {
                                if let Some(mw) = app.main_win.as_mut() {
                                    if let Some(ed) = mw.ui.editor.as_mut() {
                                        ed.push_digit(ch);
                                        return true;
                                    }
                                }
                            }
                            false
                        });
                        if handled {
                            repaint_main();
                            return LRESULT(0);
                        }
                    }
                }
            }
            WM_KEYDOWN => {
                let vk = wparam.0 as u16;
                if vk == VK_ESCAPE.0 {
                    APP.with(|cell| {
                        if let Some(app) = cell.borrow_mut().as_mut() {
                            if let Some(mw) = app.main_win.as_mut() {
                                if mw.ui.editor.is_some() {
                                    mw.ui.editor = None;
                                } else if mw.ui.page == Page::Settings {
                                    mw.ui.page = Page::Home;
                                }
                            }
                        }
                    });
                    repaint_main();
                    return LRESULT(0);
                } else if vk == VK_BACK.0 {
                    let handled = APP.with(|cell| {
                        if let Some(app) = cell.borrow_mut().as_mut() {
                            if let Some(mw) = app.main_win.as_mut() {
                                if let Some(ed) = mw.ui.editor.as_mut() {
                                    ed.backspace();
                                    return true;
                                }
                            }
                        }
                        false
                    });
                    if handled {
                        repaint_main();
                        return LRESULT(0);
                    }
                } else if vk == VK_TAB.0 {
                    let handled = APP.with(|cell| {
                        if let Some(app) = cell.borrow_mut().as_mut() {
                            if let Some(mw) = app.main_win.as_mut() {
                                if let Some(ed) = mw.ui.editor.as_mut() {
                                    ed.toggle_focus_field();
                                    return true;
                                }
                            }
                        }
                        false
                    });
                    if handled {
                        repaint_main();
                        return LRESULT(0);
                    }
                } else if vk == VK_RETURN.0 {
                    let has_editor = APP.with(|cell| {
                        cell.borrow()
                            .as_ref()
                            .and_then(|a| a.main_win.as_ref())
                            .is_some_and(|mw| mw.ui.editor.is_some())
                    });
                    if has_editor {
                        handle_main_action(HitAction::EditorSave);
                        return LRESULT(0);
                    }
                }
            }
            WM_CLOSE => {
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            WM_DESTROY => {
                APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        app.main_win = None;
                    }
                });
                schedule_trim_if_idle();
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    fn handle_main_action(action: HitAction) {
        match action {
            HitAction::Noop => {}
            HitAction::ToggleTheme => update_config_with(|c| c.dark_theme = !c.dark_theme),
            HitAction::ToggleStop => {
                let paused_now = APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        let now = now_secs();
                        app.scheduler.toggle_manual_paused(now);
                        let snap = app.scheduler.snapshot(&app.config, now);
                        if let Some(tray) = app.tray.as_mut() {
                            tray.update_tooltip(&snap);
                        }
                        return app.scheduler.is_manual_paused();
                    }
                    false
                });
                if paused_now {
                    dismiss_real_reminder_if_open();
                }
                repaint_main();
            }
            HitAction::OpenSettings => {
                APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        if let Some(mw) = app.main_win.as_mut() {
                            mw.ui.page = Page::Settings;
                            mw.ui.editor = None;
                        }
                    }
                });
                repaint_main();
            }
            HitAction::BackHome => {
                APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        if let Some(mw) = app.main_win.as_mut() {
                            mw.ui.page = Page::Home;
                        }
                    }
                });
                repaint_main();
            }
            HitAction::ToggleEye => update_config_with(|c| c.eye.enabled = !c.eye.enabled),
            HitAction::ToggleRest => update_config_with(|c| c.rest.enabled = !c.rest.enabled),
            HitAction::OpenEditor(kind) => {
                APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        let (iv, dur_val) = match kind {
                            BreakKind::Eye => (app.config.eye.interval_minutes, app.config.eye.duration_seconds),
                            BreakKind::Rest => (
                                app.config.rest.interval_minutes,
                                (app.config.rest.duration_seconds / 60).max(1),
                            ),
                        };
                        if let Some(mw) = app.main_win.as_mut() {
                            mw.ui.editor = Some(EditorState::new(kind, iv, dur_val));
                        }
                    }
                });
                repaint_main();
            }
            HitAction::CloseEditor => {
                APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        if let Some(mw) = app.main_win.as_mut() {
                            mw.ui.editor = None;
                        }
                    }
                });
                repaint_main();
            }
            HitAction::EditorFocusField(field) => {
                APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        if let Some(mw) = app.main_win.as_mut() {
                            if let Some(ed) = mw.ui.editor.as_mut() {
                                ed.focus_field(field);
                            }
                        }
                    }
                });
                repaint_main();
            }
            HitAction::EditorPreset(mins) => {
                APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        if let Some(mw) = app.main_win.as_mut() {
                            if let Some(ed) = mw.ui.editor.as_mut() {
                                ed.set_interval(mins);
                            }
                        }
                    }
                });
                repaint_main();
            }
            HitAction::EditorIntervalStep(dir) => {
                APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        if let Some(mw) = app.main_win.as_mut() {
                            if let Some(ed) = mw.ui.editor.as_mut() {
                                ed.commit_buffers();
                                let v = ed.interval_minutes as i32;
                                let next = if dir < 0 {
                                    if v <= 10 { v - 1 } else { v - 5 }
                                } else if v < 10 {
                                    v + 1
                                } else {
                                    v + 5
                                };
                                ed.set_interval(next.clamp(1, 240) as u32);
                            }
                        }
                    }
                });
                repaint_main();
            }
            HitAction::EditorDurationDelta(delta) => {
                APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        if let Some(mw) = app.main_win.as_mut() {
                            if let Some(ed) = mw.ui.editor.as_mut() {
                                ed.commit_buffers();
                                let next = (ed.duration_value as i32 + delta).max(1) as u32;
                                ed.set_duration(next);
                            }
                        }
                    }
                });
                repaint_main();
            }
            HitAction::EditorSave => {
                let saved = APP.with(|cell| {
                    let mut opt = cell.borrow_mut();
                    let app = opt.as_mut()?;
                    let mw = app.main_win.as_mut()?;
                    let mut ed = mw.ui.editor.take()?;
                    ed.commit_buffers();
                    Some(ed)
                });
                if let Some(ed) = saved {
                    update_config_with(|c| match ed.kind {
                        BreakKind::Eye => {
                            c.eye.interval_minutes = ed.interval_minutes;
                            c.eye.duration_seconds = ed.duration_value;
                        }
                        BreakKind::Rest => {
                            c.rest.interval_minutes = ed.interval_minutes;
                            c.rest.duration_seconds = ed.duration_value * 60;
                        }
                    });
                }
            }
            HitAction::SetMode(kind, mode) => update_config_with(|c| match kind {
                BreakKind::Eye => c.eye.mode = mode,
                BreakKind::Rest => c.rest.mode = mode,
            }),
            HitAction::Preview(kind) => {
                let ev = APP.with(|cell| {
                    let opt = cell.borrow();
                    let app = opt.as_ref()?;
                    let track = match kind {
                        BreakKind::Eye => &app.config.eye,
                        BreakKind::Rest => &app.config.rest,
                    };
                    Some(ReminderEvent {
                        kind,
                        mode: track.mode,
                        duration_seconds: track.duration_seconds,
                    })
                });
                if let Some(e) = ev {
                    spawn_reminder_window(e, true);
                }
            }
            HitAction::ToggleFullscreenPause => {
                update_config_with(|c| c.pause_on_fullscreen = !c.pause_on_fullscreen)
            }
            HitAction::CycleIdleMinutes => update_config_with(|c| {
                c.idle_reset_minutes = match c.idle_reset_minutes {
                    3 => 5,
                    5 => 10,
                    10 => 15,
                    _ => 3,
                };
            }),
            HitAction::ToggleIdleReset => {
                update_config_with(|c| c.idle_reset_enabled = !c.idle_reset_enabled)
            }
            HitAction::ToggleAutostart => update_config_with(|c| c.autostart = !c.autostart),
        }
    }

    fn find_reminder_mut<F, R>(hwnd: HWND, f: F) -> Option<R>
    where
        F: FnOnce(&mut AppCore, &mut ReminderWinData) -> R,
    {
        APP.with(|cell| {
            let mut opt = cell.borrow_mut();
            let app = opt.as_mut()?;
            if app.real_reminder.as_ref().is_some_and(|w| w.hwnd == hwnd) {
                let mut rw = app.real_reminder.take().unwrap();
                let res = f(app, &mut rw);
                app.real_reminder = Some(rw);
                return Some(res);
            }
            if app.preview_reminder.as_ref().is_some_and(|w| w.hwnd == hwnd) {
                let mut pw = app.preview_reminder.take().unwrap();
                let res = f(app, &mut pw);
                app.preview_reminder = Some(pw);
                return Some(res);
            }
            None
        })
    }

    fn begin_close_reminder(hwnd: HWND) {
        let (should_destroy_now, need_unreg) = find_reminder_mut(hwnd, |_app, rw| {
            let unreg = rw.esc_hotkey_registered;
            rw.esc_hotkey_registered = false;
            if rw.ui.event.mode == ReminderMode::Overlay && !rw.ui.fading_out {
                rw.ui.fading_out = true;
                rw.ui.fade_out_elapsed = 0.0;
                (false, unreg)
            } else {
                (true, unreg)
            }
        })
        .unwrap_or((true, false));

        if need_unreg {
            unsafe {
                let _ = UnregisterHotKey(hwnd, HOTKEY_REMINDER_ESC);
            }
        }
        if should_destroy_now {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
    }

    unsafe extern "system" fn reminder_wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_PAINT => {
                let scale = get_window_dpi(hwnd) / 96.0;
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let dip_w = (rc.right - rc.left) as f32 / scale;
                let dip_h = (rc.bottom - rc.top) as f32 / scale;

                let mut recreate = false;
                find_reminder_mut(hwnd, |app, rw| {
                    if rw.surface.is_none() {
                        rw.surface = app.factories.create_surface(hwnd).ok();
                    }
                    if let Some(surface) = rw.surface.as_ref() {
                        if let Err(e) =
                            rw.ui.render(surface, &app.factories, dip_w, dip_h, app.accent_rgb)
                        {
                            if e.code() == D2DERR_RECREATE_TARGET {
                                rw.surface = None;
                                recreate = true;
                            }
                        }
                    }
                });
                let _ = ValidateRect(hwnd, None);
                if recreate {
                    let _ = InvalidateRect(hwnd, None, false);
                }
                return LRESULT(0);
            }
            WM_SIZE => {
                find_reminder_mut(hwnd, |_app, rw| {
                    if let Some(surface) = rw.surface.as_ref() {
                        let mut rc = RECT::default();
                        let _ = GetClientRect(hwnd, &mut rc);
                        let _ = surface.rt.Resize(&D2D_SIZE_U {
                            width: (rc.right - rc.left).max(1) as u32,
                            height: (rc.bottom - rc.top).max(1) as u32,
                        });
                    }
                });
                return LRESULT(0);
            }
            WM_DPICHANGED => {
                let dpi = (wparam.0 & 0xFFFF) as f32;
                if dpi > 0.0 {
                    find_reminder_mut(hwnd, |_app, rw| {
                        if let Some(surface) = rw.surface.as_ref() {
                            surface.rt.SetDpi(dpi, dpi);
                        }
                    });
                }
                let _ = InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            WM_TIMER => {
                if wparam.0 == TIMER_REMINDER_1S {
                    let should_close =
                        find_reminder_mut(hwnd, |_app, rw| rw.ui.tick_1s()).unwrap_or(false);
                    let _ = InvalidateRect(hwnd, None, false);
                    if should_close {
                        begin_close_reminder(hwnd);
                    }
                    return LRESULT(0);
                } else if wparam.0 == TIMER_REMINDER_ANIM {
                    let done_fade =
                        find_reminder_mut(hwnd, |_app, rw| rw.ui.tick_anim(0.033)).unwrap_or(false);
                    let _ = InvalidateRect(hwnd, None, false);
                    if done_fade {
                        let _ = DestroyWindow(hwnd);
                    }
                    return LRESULT(0);
                }
            }
            WM_MOUSEMOVE => {
                let scale = get_window_dpi(hwnd) / 96.0;
                let x = loword_i16(lparam.0) / scale;
                let y = hiword_i16(lparam.0) / scale;
                let need_track = find_reminder_mut(hwnd, |_app, rw| {
                    rw.ui.hover_pos = Some((x, y));
                    if !rw.tracking_mouse {
                        rw.tracking_mouse = true;
                        true
                    } else {
                        false
                    }
                })
                .unwrap_or(false);
                if need_track {
                    request_mouse_leave(hwnd);
                }
                let _ = InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            WM_MOUSELEAVE => {
                find_reminder_mut(hwnd, |_app, rw| {
                    rw.tracking_mouse = false;
                    rw.ui.hover_pos = None;
                });
                let _ = InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            WM_LBUTTONDOWN => {
                let scale = get_window_dpi(hwnd) / 96.0;
                let x = loword_i16(lparam.0) / scale;
                let y = hiword_i16(lparam.0) / scale;
                let pressed = find_reminder_mut(hwnd, |_app, rw| {
                    let hit = rw.ui.hit_test(x, y);
                    rw.pressed_hit = hit;
                    hit
                })
                .flatten();
                if pressed.is_some() {
                    SetCapture(hwnd);
                }
                return LRESULT(0);
            }
            WM_LBUTTONUP => {
                let scale = get_window_dpi(hwnd) / 96.0;
                let x = loword_i16(lparam.0) / scale;
                let y = hiword_i16(lparam.0) / scale;
                let hit = find_reminder_mut(hwnd, |_app, rw| {
                    let pressed = rw.pressed_hit.take()?;
                    let released = rw.ui.hit_test(x, y)?;
                    if pressed == released {
                        Some(released)
                    } else {
                        None
                    }
                })
                .flatten();
                let _ = ReleaseCapture();
                match hit {
                    Some(ReminderHit::StartBreak) => {
                        find_reminder_mut(hwnd, |_app, rw| {
                            rw.ui.resting = true;
                        });
                        let _ = InvalidateRect(hwnd, None, false);
                    }
                    Some(ReminderHit::Skip) => {
                        begin_close_reminder(hwnd);
                    }
                    None => {}
                }
                return LRESULT(0);
            }
            WM_CAPTURECHANGED => {
                find_reminder_mut(hwnd, |_app, rw| {
                    rw.pressed_hit = None;
                });
                return LRESULT(0);
            }
            WM_HOTKEY => {
                if wparam.0 == HOTKEY_REMINDER_ESC as usize {
                    begin_close_reminder(hwnd);
                    return LRESULT(0);
                }
            }
            WM_KEYDOWN => {
                if wparam.0 == VK_ESCAPE.0 as usize {
                    begin_close_reminder(hwnd);
                    return LRESULT(0);
                }
            }
            WM_CLOSE => {
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            WM_DESTROY => {
                let _ = KillTimer(hwnd, TIMER_REMINDER_1S);
                let _ = KillTimer(hwnd, TIMER_REMINDER_ANIM);
                // Guaranteed cleanup: unregister global Esc hotkey and release scheduler state!
                let need_unreg = APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        if app.real_reminder.as_ref().is_some_and(|w| w.hwnd == hwnd) {
                            if let Some(rw) = app.real_reminder.take() {
                                let now = now_secs();
                                app.scheduler.finish_reminder(rw.ui.event.kind, &app.config, now);
                                let snap = app.scheduler.snapshot(&app.config, now);
                                if let Some(tray) = app.tray.as_mut() {
                                    tray.update_tooltip(&snap);
                                }
                                return rw.esc_hotkey_registered;
                            }
                        } else if app.preview_reminder.as_ref().is_some_and(|w| w.hwnd == hwnd) {
                            if let Some(pw) = app.preview_reminder.take() {
                                return pw.esc_hotkey_registered;
                            }
                        }
                    }
                    false
                });
                if need_unreg {
                    let _ = UnregisterHotKey(hwnd, HOTKEY_REMINDER_ESC);
                }
                repaint_main();
                schedule_trim_if_idle();
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}
