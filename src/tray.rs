#![cfg(target_os = "windows")]

use crate::config::{AppConfig, ReminderMode};
use crate::scheduler::SchedulerSnapshot;
use crate::win_api::to_wide;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos, LoadIconW, LoadImageW,
    PostMessageW, SetForegroundWindow, TrackPopupMenu, HICON, HMENU, IDI_APPLICATION, IMAGE_ICON,
    LR_DEFAULTSIZE, MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, TPM_BOTTOMALIGN,
    TPM_RIGHTALIGN, WM_APP, WM_NULL,
};

pub const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
pub const WM_WAKE_APP: u32 = WM_APP + 2;

// Tray menu command IDs
pub const CMD_EYE_TOAST: usize = 1001;
pub const CMD_EYE_MODAL: usize = 1002;
pub const CMD_EYE_OVERLAY: usize = 1003;
pub const CMD_REST_TOAST: usize = 1004;
pub const CMD_REST_MODAL: usize = 1005;
pub const CMD_REST_OVERLAY: usize = 1006;
pub const CMD_TOGGLE_FULLSCREEN: usize = 1010;
pub const CMD_TOGGLE_IDLE: usize = 1011;
pub const CMD_TOGGLE_STOP: usize = 1012;
pub const CMD_TOGGLE_TEMP_1H: usize = 1013;
pub const CMD_OPEN_HOME: usize = 1020;
pub const CMD_OPEN_SETTINGS: usize = 1021;
pub const CMD_QUIT: usize = 1099;

pub struct TrayIcon {
    hwnd: HWND,
    owned_icon: Option<HICON>,
    last_tip: String,
    added: bool,
}

impl TrayIcon {
    pub fn new(hwnd: HWND) -> Self {
        let mut owned_icon = None;
        let icon = unsafe {
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            // Resource ID 1 is the icon embedded by winresource
            if let Ok(handle) = LoadImageW(
                hinst,
                PCWSTR(1usize as *const u16),
                IMAGE_ICON,
                16,
                16,
                LR_DEFAULTSIZE,
            ) {
                let hicon = HICON(handle.0);
                owned_icon = Some(hicon);
                hicon
            } else {
                LoadIconW(None, IDI_APPLICATION).unwrap_or_default()
            }
        };

        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_TRAY_CALLBACK,
            hIcon: icon,
            ..Default::default()
        };
        write_tip(&mut nid.szTip, "EyeEase");

        let added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid).as_bool() };

        Self {
            hwnd,
            owned_icon,
            last_tip: "EyeEase".to_string(),
            added,
        }
    }

    pub fn update_tooltip(&mut self, snap: &SchedulerSnapshot) {
        if !self.added {
            return;
        }
        let tip = if snap.manual_paused {
            "EyeEase · STOP (已暂停)".to_string()
        } else if snap.temp_paused_remaining_seconds > 0 {
            let mins = (snap.temp_paused_remaining_seconds + 59) / 60;
            format!("EyeEase · 免打扰 ({mins}m)")
        } else {
            let eye = if snap.eye_enabled {
                format!("护眼 {:02}:{:02}", snap.eye_remaining_seconds / 60, snap.eye_remaining_seconds % 60)
            } else {
                "护眼 关".to_string()
            };
            let rest = if snap.rest_enabled {
                format!("休息 {:02}:{:02}", snap.rest_remaining_seconds / 60, snap.rest_remaining_seconds % 60)
            } else {
                "休息 关".to_string()
            };
            format!("EyeEase · {eye} | {rest}")
        };

        if tip == self.last_tip {
            return;
        }
        self.last_tip = tip.clone();

        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_TIP,
            ..Default::default()
        };
        write_tip(&mut nid.szTip, &tip);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    /// Static method so caller drops any RefCell borrow BEFORE TrackPopupMenu's modal message loop runs!
    pub fn show_context_menu_for(
        hwnd: HWND,
        cfg: &AppConfig,
        is_manual_paused: bool,
        is_temp_paused: bool,
    ) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };

            let eye_sub = build_mode_submenu(
                cfg.eye.mode,
                CMD_EYE_TOAST,
                CMD_EYE_MODAL,
                CMD_EYE_OVERLAY,
            );
            let rest_sub = build_mode_submenu(
                cfg.rest.mode,
                CMD_REST_TOAST,
                CMD_REST_MODAL,
                CMD_REST_OVERLAY,
            );

            if let Some(sub) = eye_sub {
                append_popup(menu, sub, "护眼提醒方式");
            }
            if let Some(sub) = rest_sub {
                append_popup(menu, sub, "休息提醒方式");
            }
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

            append_check(menu, CMD_TOGGLE_FULLSCREEN, "全屏时自动暂停", cfg.pause_on_fullscreen);
            let idle_label = format!("离开 {} 分钟自动重置", cfg.idle_reset_minutes);
            append_check(menu, CMD_TOGGLE_IDLE, &idle_label, cfg.idle_reset_enabled);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

            let stop_label = if is_manual_paused {
                "恢复提醒 (Resume)"
            } else {
                "STOP (一键暂停)"
            };
            append_check(menu, CMD_TOGGLE_STOP, stop_label, is_manual_paused);

            let temp_label = if is_temp_paused {
                "取消 1 小时免打扰"
            } else {
                "临时免打扰 1 小时"
            };
            append_check(menu, CMD_TOGGLE_TEMP_1H, temp_label, is_temp_paused);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

            append_item(menu, CMD_OPEN_HOME, "打开主界面");
            append_item(menu, CMD_OPEN_SETTINGS, "设置...");
            append_item(menu, CMD_QUIT, "退出");

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);
            let _ = TrackPopupMenu(
                menu,
                TPM_RIGHTALIGN | TPM_BOTTOMALIGN,
                pt.x,
                pt.y,
                0,
                hwnd,
                None,
            );
            let _ = PostMessageW(
                hwnd,
                WM_NULL,
                windows::Win32::Foundation::WPARAM(0),
                windows::Win32::Foundation::LPARAM(0),
            );
            // DestroyMenu recursively frees attached submenus too
            let _ = DestroyMenu(menu);
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        if self.added {
            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                ..Default::default()
            };
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            self.added = false;
        }
        if let Some(hicon) = self.owned_icon.take() {
            unsafe {
                let _ = DestroyIcon(hicon);
            }
        }
    }
}

unsafe fn build_mode_submenu(
    current: ReminderMode,
    id_toast: usize,
    id_modal: usize,
    id_overlay: usize,
) -> Option<HMENU> {
    let sub = CreatePopupMenu().ok()?;
    append_check(sub, id_toast, "角落轻浮窗", current == ReminderMode::Toast);
    append_check(sub, id_modal, "居中弹窗", current == ReminderMode::Modal);
    append_check(sub, id_overlay, "全屏遮罩", current == ReminderMode::Overlay);
    Some(sub)
}

unsafe fn append_popup(parent: HMENU, sub: HMENU, label: &str) {
    let wide = to_wide(label);
    let _ = AppendMenuW(parent, MF_POPUP, sub.0 as usize, PCWSTR(wide.as_ptr()));
}

unsafe fn append_item(menu: HMENU, id: usize, label: &str) {
    let wide = to_wide(label);
    let _ = AppendMenuW(menu, MF_STRING, id, PCWSTR(wide.as_ptr()));
}

unsafe fn append_check(menu: HMENU, id: usize, label: &str, checked: bool) {
    let wide = to_wide(label);
    let flags = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
    let _ = AppendMenuW(menu, flags, id, PCWSTR(wide.as_ptr()));
}

fn write_tip(buf: &mut [u16; 128], text: &str) {
    buf.fill(0);
    for (i, ch) in text.encode_utf16().take(127).enumerate() {
        buf[i] = ch;
    }
}
