use tauri::WebviewWindow;

/// Returns seconds since the last keyboard or mouse input.
#[cfg(target_os = "windows")]
pub fn get_idle_seconds() -> u64 {
    use windows::Win32::System::SystemInformation::GetTickCount64;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

    unsafe {
        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if GetLastInputInfo(&mut info).as_bool() {
            let now_ms = GetTickCount64();
            let last_ms = info.dwTime as u64;
            // Handle 32-bit dwTime wrap-around safely
            let now_32 = now_ms as u32;
            let diff_ms = now_32.wrapping_sub(info.dwTime) as u64;
            let _ = last_ms;
            return diff_ms / 1000;
        }
    }
    0
}

#[cfg(not(target_os = "windows"))]
pub fn get_idle_seconds() -> u64 {
    0
}

/// Returns true when Windows reports a fullscreen game, presentation, or DND quiet state.
#[cfg(target_os = "windows")]
pub fn is_fullscreen_or_dnd() -> bool {
    use windows::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
    };

    unsafe {
        if let Ok(state) = SHQueryUserNotificationState() {
            return state == QUNS_BUSY
                || state == QUNS_RUNNING_D3D_FULL_SCREEN
                || state == QUNS_PRESENTATION_MODE;
        }
    }
    false
}

#[cfg(not(target_os = "windows"))]
pub fn is_fullscreen_or_dnd() -> bool {
    false
}

/// Apply native Windows 11 Mica backdrop (falls back gracefully on Windows 10).
#[cfg(target_os = "windows")]
pub fn apply_window_mica(window: &WebviewWindow, dark: bool) {
    let _ = window_vibrancy::apply_mica(window, Some(dark))
        .or_else(|_| window_vibrancy::apply_acrylic(window, None));
}

#[cfg(not(target_os = "windows"))]
pub fn apply_window_mica(_window: &WebviewWindow, _dark: bool) {}

/// Apply WS_EX_NOACTIVATE so the corner toast never steals keyboard focus while typing.
#[cfg(target_os = "windows")]
pub fn apply_no_activate(window: &WebviewWindow) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    };

    if let Ok(hwnd_raw) = window.hwnd() {
        unsafe {
            let hwnd = HWND(hwnd_raw.0);
            let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let new_style = ex_style | (WS_EX_NOACTIVATE.0 as isize) | (WS_EX_TOOLWINDOW.0 as isize);
            let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_style);
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn apply_no_activate(_window: &WebviewWindow) {}
