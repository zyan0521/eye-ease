#![cfg(target_os = "windows")]

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND};
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_DWORD, REG_SZ, REG_VALUE_TYPE,
};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};

pub fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

pub fn enable_per_monitor_dpi_v2() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub fn get_window_dpi(hwnd: HWND) -> f32 {
    unsafe {
        let dpi = GetDpiForWindow(hwnd);
        if dpi == 0 {
            96.0
        } else {
            dpi as f32
        }
    }
}

pub fn get_idle_seconds() -> u64 {
    unsafe {
        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if GetLastInputInfo(&mut info).as_bool() {
            let now32 = GetTickCount64() as u32;
            let diff_ms = now32.wrapping_sub(info.dwTime) as u64;
            return diff_ms / 1000;
        }
    }
    0
}

pub fn is_fullscreen_or_dnd() -> bool {
    unsafe {
        if let Ok(state) = SHQueryUserNotificationState() {
            return state == QUNS_BUSY
                || state == QUNS_RUNNING_D3D_FULL_SCREEN
                || state == QUNS_PRESENTATION_MODE;
        }
    }
    false
}

/// Reads the user's Windows 11 System Accent Color (HKCU\SOFTWARE\Microsoft\Windows\DWM\AccentColor).
/// Falls back to classic Win11 Accent Blue (0, 103, 192).
pub fn get_system_accent_rgb() -> (f32, f32, f32) {
    unsafe {
        let subkey = to_wide("SOFTWARE\\Microsoft\\Windows\\DWM");
        let val_name = to_wide("AccentColor");
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), 0, KEY_READ, &mut hkey).is_ok()
        {
            let mut data: u32 = 0;
            let mut size = std::mem::size_of::<u32>() as u32;
            let mut kind = REG_VALUE_TYPE(0);
            let ok = RegQueryValueExW(
                hkey,
                PCWSTR(val_name.as_ptr()),
                None,
                Some(&mut kind),
                Some(&mut data as *mut u32 as *mut u8),
                Some(&mut size),
            )
            .is_ok();
            let _ = RegCloseKey(hkey);
            if ok && kind == REG_DWORD {
                // Stored as 0xAABBGGRR
                let r = (data & 0xFF) as f32 / 255.0;
                let g = ((data >> 8) & 0xFF) as f32 / 255.0;
                let b = ((data >> 16) & 0xFF) as f32 / 255.0;
                return (r, g, b);
            }
        }
    }
    (0.0, 103.0 / 255.0, 192.0 / 255.0)
}

/// Enables native Windows 11 Mica backdrop, rounded corners, and dark/light titlebar attribute.
pub fn apply_win11_mica(hwnd: HWND, dark: bool) {
    unsafe {
        let dark_val: BOOL = if dark { BOOL(1) } else { BOOL(0) };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_val as *const _ as *const _,
            std::mem::size_of::<BOOL>() as u32,
        );

        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const _,
            std::mem::size_of_val(&corner) as u32,
        );

        // Extend glass sheet into entire client area so transparent Direct2D clear shows Mica
        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

        // DWMSBT_MAINWINDOW (2) = Mica on Windows 11 22H2+
        let backdrop_mica: u32 = 2;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &backdrop_mica as *const _ as *const _,
            std::mem::size_of::<u32>() as u32,
        );
    }
}

#[repr(C)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct WindowCompositionAttribData {
    attrib: u32,
    pv_data: *mut core::ffi::c_void,
    cb_data: usize,
}

/// Enables native Windows DWM GPU Acrylic Blur-Behind for fullscreen overlay windows.
pub fn apply_acrylic_blur_behind(hwnd: HWND, dark: bool) {
    unsafe {
        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

        let user32_name = to_wide("user32.dll");
        let Ok(user32) = GetModuleHandleW(PCWSTR(user32_name.as_ptr())) else {
            return;
        };
        let proc_name = b"SetWindowCompositionAttribute\0";
        let Some(func_ptr) = GetProcAddress(user32, windows::core::PCSTR(proc_name.as_ptr())) else {
            return;
        };

        type SetWcaFn = unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> BOOL;
        let set_wca: SetWcaFn = std::mem::transmute(func_ptr);

        // AABBGGRR: gentle low-alpha acrylic tint so blurred desktop remains faintly visible
        let tint: u32 = if dark { 0x62181614 } else { 0x58EFF3F6 };
        let mut policy = AccentPolicy {
            accent_state: 4, // ACCENT_ENABLE_ACRYLICBLURBEHIND
            accent_flags: 2,
            gradient_color: tint,
            animation_id: 0,
        };
        let mut data = WindowCompositionAttribData {
            attrib: 19, // WCA_ACCENT_POLICY
            pv_data: &mut policy as *mut AccentPolicy as *mut core::ffi::c_void,
            cb_data: std::mem::size_of::<AccentPolicy>(),
        };
        let _ = set_wca(hwnd, &mut data);
    }
}

pub fn trim_working_set() {
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

const RUN_KEY: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run";
const APP_VAL: &str = "EyeEase";

pub fn is_autostart_enabled() -> bool {
    unsafe {
        let subkey = to_wide(RUN_KEY);
        let val = to_wide(APP_VAL);
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), 0, KEY_READ, &mut hkey).is_ok()
        {
            let mut size = 0u32;
            let exists = RegQueryValueExW(
                hkey,
                PCWSTR(val.as_ptr()),
                None,
                None,
                None,
                Some(&mut size),
            )
            .is_ok()
                && size > 2;
            let _ = RegCloseKey(hkey);
            return exists;
        }
    }
    false
}

pub fn set_autostart(enable: bool) {
    unsafe {
        let subkey = to_wide(RUN_KEY);
        let val = to_wide(APP_VAL);
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), 0, KEY_WRITE, &mut hkey)
            .is_err()
        {
            return;
        }

        if enable {
            if let Ok(exe) = std::env::current_exe() {
                let cmd = format!("\"{}\" --silent", exe.to_string_lossy());
                let wide = to_wide(&cmd);
                let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
                let _ = RegSetValueExW(hkey, PCWSTR(val.as_ptr()), 0, REG_SZ, Some(bytes));
            }
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(val.as_ptr()));
        }
        let _ = RegCloseKey(hkey);
    }
}
