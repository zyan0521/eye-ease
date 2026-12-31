#![cfg(target_os = "windows")]

use crate::config::{AppConfig, BreakKind, ReminderMode};
use crate::d2d::{rgba, Canvas, D2dFactories, Palette, RectF};
use crate::scheduler::SchedulerSnapshot;

pub const MAIN_W: f32 = 560.0;
pub const MAIN_H: f32 = 365.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorField {
    Interval,
    Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitAction {
    Noop,
    ToggleTheme,
    ToggleStop,
    OpenSettings,
    BackHome,
    ToggleEye,
    ToggleRest,
    OpenEditor(BreakKind),
    CloseEditor,
    EditorFocusField(EditorField),
    EditorPreset(u32),
    EditorIntervalStep(i32),
    EditorDurationDelta(i32),
    EditorSave,
    SetMode(BreakKind, ReminderMode),
    Preview(BreakKind),
    ToggleFullscreenPause,
    CycleIdleMinutes,
    ToggleIdleReset,
    ToggleAutostart,
}

#[derive(Debug, Clone)]
pub struct EditorState {
    pub kind: BreakKind,
    pub interval_minutes: u32,
    /// Seconds for Eye, Minutes for Rest while editing
    pub duration_value: u32,
    pub interval_buf: String,
    pub duration_buf: String,
    pub focused: Option<EditorField>,
    pub replace_on_first_digit: bool,
}

impl EditorState {
    pub fn new(kind: BreakKind, interval_minutes: u32, duration_value: u32) -> Self {
        Self {
            kind,
            interval_minutes,
            duration_value,
            interval_buf: interval_minutes.to_string(),
            duration_buf: duration_value.to_string(),
            focused: Some(EditorField::Interval),
            replace_on_first_digit: true,
        }
    }

    pub fn set_interval(&mut self, mins: u32) {
        let clamped = mins.clamp(1, 240);
        self.interval_minutes = clamped;
        self.interval_buf = clamped.to_string();
        self.replace_on_first_digit = true;
    }

    pub fn set_duration(&mut self, val: u32) {
        let (min_v, max_v) = if self.kind == BreakKind::Eye {
            (5, 300)
        } else {
            (1, 60)
        };
        let clamped = val.clamp(min_v, max_v);
        self.duration_value = clamped;
        self.duration_buf = clamped.to_string();
        self.replace_on_first_digit = true;
    }

    pub fn focus_field(&mut self, field: EditorField) {
        self.commit_buffers();
        self.focused = Some(field);
        self.replace_on_first_digit = true;
    }

    pub fn toggle_focus_field(&mut self) {
        let next = match self.focused {
            Some(EditorField::Interval) => EditorField::Duration,
            _ => EditorField::Interval,
        };
        self.focus_field(next);
    }

    pub fn push_digit(&mut self, ch: char) {
        if !ch.is_ascii_digit() {
            return;
        }
        let field = self.focused.unwrap_or(EditorField::Interval);
        self.focused = Some(field);
        let buf = match field {
            EditorField::Interval => &mut self.interval_buf,
            EditorField::Duration => &mut self.duration_buf,
        };
        if self.replace_on_first_digit {
            buf.clear();
            self.replace_on_first_digit = false;
        }
        if buf.len() < 3 {
            buf.push(ch);
        }
        if let Ok(v) = buf.parse::<u32>() {
            match field {
                EditorField::Interval => self.interval_minutes = v.clamp(1, 240),
                EditorField::Duration => {
                    let (min_v, max_v) = if self.kind == BreakKind::Eye {
                        (5, 300)
                    } else {
                        (1, 60)
                    };
                    self.duration_value = v.clamp(min_v, max_v);
                }
            }
        }
    }

    pub fn backspace(&mut self) {
        let field = self.focused.unwrap_or(EditorField::Interval);
        self.focused = Some(field);
        self.replace_on_first_digit = false;
        let buf = match field {
            EditorField::Interval => &mut self.interval_buf,
            EditorField::Duration => &mut self.duration_buf,
        };
        buf.pop();
        if let Ok(v) = buf.parse::<u32>() {
            match field {
                EditorField::Interval => self.interval_minutes = v.clamp(1, 240),
                EditorField::Duration => {
                    let (min_v, max_v) = if self.kind == BreakKind::Eye {
                        (5, 300)
                    } else {
                        (1, 60)
                    };
                    self.duration_value = v.clamp(min_v, max_v);
                }
            }
        }
    }

    pub fn commit_buffers(&mut self) {
        if let Ok(v) = self.interval_buf.parse::<u32>() {
            self.interval_minutes = v.clamp(1, 240);
        }
        self.interval_buf = self.interval_minutes.to_string();

        let (min_v, max_v) = if self.kind == BreakKind::Eye {
            (5, 300)
        } else {
            (1, 60)
        };
        if let Ok(v) = self.duration_buf.parse::<u32>() {
            self.duration_value = v.clamp(min_v, max_v);
        }
        self.duration_buf = self.duration_value.to_string();
    }
}

pub struct HitRegion {
    pub rect: RectF,
    pub action: HitAction,
}

pub struct MainUiState {
    pub page: Page,
    pub editor: Option<EditorState>,
    pub hover_pos: Option<(f32, f32)>,
    pub hit_regions: Vec<HitRegion>,
}

impl MainUiState {
    pub fn new(open_settings: bool) -> Self {
        Self {
            page: if open_settings { Page::Settings } else { Page::Home },
            editor: None,
            hover_pos: None,
            hit_regions: Vec::with_capacity(32),
        }
    }

    pub fn hit_test(&self, x: f32, y: f32) -> Option<HitAction> {
        for r in self.hit_regions.iter().rev() {
            if r.rect.contains(x, y) {
                return Some(r.action);
            }
        }
        None
    }

    pub fn render(
        &mut self,
        surface: &crate::d2d::WindowSurface,
        factories: &D2dFactories,
        cfg: &AppConfig,
        snap: &SchedulerSnapshot,
        accent_rgb: (f32, f32, f32),
    ) -> windows::core::Result<()> {
        self.hit_regions.clear();
        let p = Palette::for_theme(cfg.dark_theme, accent_rgb);
        let c = Canvas::new(surface, factories);

        unsafe {
            surface.rt.BeginDraw();
            c.set_identity_transform();
            surface.rt.Clear(Some(&rgba(0.0, 0.0, 0.0, 0.0)));
        }

        match self.page {
            Page::Home => self.draw_home(&c, cfg, snap, &p),
            Page::Settings => self.draw_settings(&c, cfg, &p),
        }

        unsafe { surface.rt.EndDraw(None, None) }
    }

    fn is_hovered(&self, r: RectF) -> bool {
        self.hover_pos.is_some_and(|(x, y)| r.contains(x, y))
    }

    fn add_hit(&mut self, rect: RectF, action: HitAction) {
        self.hit_regions.push(HitRegion { rect, action });
    }

    fn draw_home(&mut self, c: &Canvas<'_>, cfg: &AppConfig, snap: &SchedulerSnapshot, p: &Palette) {
        // Header row (y = 14..48)
        c.draw_text_left("健康提醒", RectF::new(22.0, 14.0, 160.0, 34.0), 20.0, true, p.text);

        // Top-right controls: Sun/Moon — STOP — Settings
        let theme_r = RectF::new(364.0, 15.0, 34.0, 32.0);
        let stop_r = RectF::new(404.0, 15.0, 58.0, 32.0);
        let settings_r = RectF::new(468.0, 15.0, 70.0, 32.0);

        // Theme button
        let theme_bg = if self.is_hovered(theme_r) { p.subtle_hover } else { p.subtle_bg };
        c.fill_round_rect(theme_r, 5.0, theme_bg);
        c.draw_theme_icon(theme_r.x + 17.0, theme_r.y + 16.0, cfg.dark_theme, p.text);
        self.add_hit(theme_r, HitAction::ToggleTheme);

        // STOP button (accent fill when manually paused)
        let (stop_bg, stop_fg) = if snap.manual_paused {
            (p.accent, p.accent_text)
        } else if self.is_hovered(stop_r) {
            (p.subtle_hover, p.text)
        } else {
            (p.subtle_bg, p.text)
        };
        c.fill_round_rect(stop_r, 5.0, stop_bg);
        c.draw_text_center("STOP", stop_r, 12.0, true, stop_fg);
        self.add_hit(stop_r, HitAction::ToggleStop);

        // Settings button (gear + label)
        let set_bg = if self.is_hovered(settings_r) { p.subtle_hover } else { p.subtle_bg };
        c.fill_round_rect(settings_r, 5.0, set_bg);
        c.draw_gear_icon(settings_r.x + 18.0, settings_r.y + 16.0, p.text);
        c.draw_text_left(
            "设置",
            RectF::new(settings_r.x + 31.0, settings_r.y, 38.0, settings_r.h),
            13.0,
            false,
            p.text,
        );
        self.add_hit(settings_r, HitAction::OpenSettings);

        // Two equal side-by-side cards (w = 251 each, gap = 14, y = 64..343)
        let eye_card = RectF::new(22.0, 64.0, 251.0, 279.0);
        let rest_card = RectF::new(287.0, 64.0, 251.0, 279.0);

        self.draw_track_card(c, eye_card, BreakKind::Eye, "护眼", cfg, snap, p);
        self.draw_track_card(c, rest_card, BreakKind::Rest, "休息", cfg, snap, p);

        // Floating schedule editor overlay (drawn on top so it never distorts card layout)
        if let Some(ed) = self.editor.clone() {
            self.draw_editor_overlay(c, &ed, p);
        }
    }

    fn draw_track_card(
        &mut self,
        c: &Canvas<'_>,
        card: RectF,
        kind: BreakKind,
        title: &str,
        cfg: &AppConfig,
        snap: &SchedulerSnapshot,
        p: &Palette,
    ) {
        let track = match kind {
            BreakKind::Eye => &cfg.eye,
            BreakKind::Rest => &cfg.rest,
        };
        let remaining = match kind {
            BreakKind::Eye => snap.eye_remaining_seconds,
            BreakKind::Rest => snap.rest_remaining_seconds,
        };
        let active = track.enabled
            && !snap.manual_paused
            && snap.temp_paused_remaining_seconds == 0
            && !snap.paused_by_fullscreen;

        c.fill_round_rect(card, 10.0, p.card_bg);
        c.stroke_round_rect(card, 10.0, 1.0, p.card_border);

        // Row 1: Title + Win11 ToggleSwitch
        c.draw_text_left(
            title,
            RectF::new(card.x + 20.0, card.y + 18.0, 120.0, 24.0),
            16.0,
            true,
            p.text,
        );
        let toggle_r = RectF::new(card.x + card.w - 60.0, card.y + 20.0, 40.0, 20.0);
        c.draw_win11_toggle(toggle_r, track.enabled, p);
        self.add_hit(
            toggle_r,
            if kind == BreakKind::Eye {
                HitAction::ToggleEye
            } else {
                HitAction::ToggleRest
            },
        );

        // Row 2: 44px Bold Hero Countdown + Status Subtitle
        let cd_text = if track.enabled {
            format!("{:02}:{:02}", remaining / 60, remaining % 60)
        } else {
            "已关闭".to_string()
        };
        let cd_color = if active { p.text } else { p.text_sec };
        let cd_size = if track.enabled { 44.0 } else { 28.0 };
        c.draw_text_left(
            &cd_text,
            RectF::new(card.x + 20.0, card.y + 84.0, card.w - 40.0, 54.0),
            cd_size,
            true,
            cd_color,
        );

        let status = if !track.enabled {
            "打开开关即开始计时".to_string()
        } else if snap.manual_paused {
            "STOP 已暂停".to_string()
        } else if snap.temp_paused_remaining_seconds > 0 {
            format!("免打扰 ({}m)", (snap.temp_paused_remaining_seconds + 59) / 60)
        } else if snap.paused_by_fullscreen {
            "全屏自动暂停中".to_string()
        } else {
            track.mode.display_name().to_string()
        };
        c.draw_text_left(
            &status,
            RectF::new(card.x + 20.0, card.y + 146.0, card.w - 40.0, 22.0),
            13.0,
            false,
            p.text_sec,
        );

        // Divider + Schedule Row Button
        let div_y = card.y + 204.0;
        c.draw_line(card.x + 20.0, div_y, card.x + card.w - 20.0, div_y, 1.0, p.divider);

        let sched_r = RectF::new(card.x + 20.0, div_y + 16.0, card.w - 40.0, 38.0);
        let sched_bg = if self.is_hovered(sched_r) {
            p.subtle_hover
        } else {
            p.subtle_bg
        };
        c.fill_round_rect(sched_r, 6.0, sched_bg);

        let dur_label = match kind {
            BreakKind::Eye => format!("{}s", track.duration_seconds),
            BreakKind::Rest => format!("{}m", (track.duration_seconds / 60).max(1)),
        };
        let summary = format!("{}m  /  {}", track.interval_minutes, dur_label);
        c.draw_text_left(
            &summary,
            RectF::new(sched_r.x + 12.0, sched_r.y, sched_r.w - 42.0, sched_r.h),
            14.0,
            true,
            p.text,
        );
        c.draw_sliders_icon(sched_r.x + sched_r.w - 18.0, sched_r.y + 19.0, p.text_sec);
        self.add_hit(sched_r, HitAction::OpenEditor(kind));
    }

    fn draw_editor_overlay(&mut self, c: &Canvas<'_>, ed: &EditorState, p: &Palette) {
        // Subtle scrim over background so clicking outside closes editor
        let full = RectF::new(0.0, 0.0, MAIN_W, MAIN_H);
        c.fill_round_rect(full, 0.0, rgba(0.0, 0.0, 0.0, 0.22));
        self.add_hit(full, HitAction::CloseEditor);

        let box_r = RectF::new(110.0, 68.0, 340.0, 224.0);
        c.fill_round_rect(box_r, 10.0, p.popup_bg);
        c.stroke_round_rect(box_r, 10.0, 1.0, p.strong_border);
        // Absorb clicks inside the dialog box
        self.add_hit(box_r, HitAction::Noop);

        let title = if ed.kind == BreakKind::Eye {
            "调整护眼时间"
        } else {
            "调整休息时间"
        };
        c.draw_text_left(
            title,
            RectF::new(box_r.x + 18.0, box_r.y + 14.0, 200.0, 24.0),
            15.0,
            true,
            p.text,
        );

        // Quick preset buttons
        let presets: [u32; 4] = if ed.kind == BreakKind::Eye {
            [15, 20, 30, 45]
        } else {
            [45, 60, 90, 120]
        };
        for (i, &mins) in presets.iter().enumerate() {
            let pr = RectF::new(box_r.x + 18.0 + (i as f32) * 77.0, box_r.y + 48.0, 71.0, 30.0);
            let active = ed.interval_minutes == mins;
            let (bg, fg) = if active {
                (p.accent, p.accent_text)
            } else if self.is_hovered(pr) {
                (p.subtle_hover, p.text)
            } else {
                (p.subtle_bg, p.text)
            };
            c.fill_round_rect(pr, 5.0, bg);
            c.draw_text_center(&format!("{mins}m"), pr, 12.0, true, fg);
            self.add_hit(pr, HitAction::EditorPreset(mins));
        }

        // Row: Interval stepper (minutes, adaptive ±1m when <=10m else ±5m) + direct keyboard input
        let row1_y = box_r.y + 94.0;
        c.draw_text_left(
            "提醒间隔（分钟）",
            RectF::new(box_r.x + 18.0, row1_y, 140.0, 30.0),
            13.0,
            false,
            p.text_sec,
        );
        let iv_focused = ed.focused == Some(EditorField::Interval);
        let iv_display = if iv_focused {
            format!("{}| 分", ed.interval_buf)
        } else {
            format!("{} 分", ed.interval_buf)
        };
        self.draw_stepper(
            c,
            box_r.x + 184.0,
            row1_y,
            &iv_display,
            iv_focused,
            HitAction::EditorFocusField(EditorField::Interval),
            HitAction::EditorIntervalStep(-1),
            HitAction::EditorIntervalStep(1),
            p,
        );

        // Row: Duration stepper (seconds for Eye, minutes for Rest) + direct keyboard input
        let row2_y = box_r.y + 134.0;
        let dur_focused = ed.focused == Some(EditorField::Duration);
        let (dur_title, dur_unit, step) = if ed.kind == BreakKind::Eye {
            ("休息时长（秒）", "秒", 5)
        } else {
            ("休息时长（分钟）", "分", 1)
        };
        let dur_display = if dur_focused {
            format!("{}| {dur_unit}", ed.duration_buf)
        } else {
            format!("{} {dur_unit}", ed.duration_buf)
        };
        c.draw_text_left(
            dur_title,
            RectF::new(box_r.x + 18.0, row2_y, 140.0, 30.0),
            13.0,
            false,
            p.text_sec,
        );
        self.draw_stepper(
            c,
            box_r.x + 184.0,
            row2_y,
            &dur_display,
            dur_focused,
            HitAction::EditorFocusField(EditorField::Duration),
            HitAction::EditorDurationDelta(-step),
            HitAction::EditorDurationDelta(step),
            p,
        );

        // Footer hint + buttons: 取消 / 确定
        c.draw_text_left(
            "支持键盘直接输入",
            RectF::new(box_r.x + 18.0, box_r.y + 178.0, 146.0, 32.0),
            11.0,
            false,
            p.text_sec,
        );

        let cancel_r = RectF::new(box_r.x + 174.0, box_r.y + 178.0, 70.0, 32.0);
        let save_r = RectF::new(box_r.x + 252.0, box_r.y + 178.0, 70.0, 32.0);
        c.fill_round_rect(
            cancel_r,
            5.0,
            if self.is_hovered(cancel_r) { p.subtle_hover } else { p.subtle_bg },
        );
        c.draw_text_center("取消", cancel_r, 13.0, false, p.text);
        self.add_hit(cancel_r, HitAction::CloseEditor);

        c.fill_round_rect(save_r, 5.0, p.accent);
        c.draw_text_center("确定", save_r, 13.0, true, p.accent_text);
        self.add_hit(save_r, HitAction::EditorSave);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_stepper(
        &mut self,
        c: &Canvas<'_>,
        x: f32,
        y: f32,
        val_text: &str,
        focused: bool,
        focus_act: HitAction,
        dec: HitAction,
        inc: HitAction,
        p: &Palette,
    ) {
        let minus_r = RectF::new(x, y, 30.0, 30.0);
        let val_r = RectF::new(x + 34.0, y, 70.0, 30.0);
        let plus_r = RectF::new(x + 108.0, y, 30.0, 30.0);

        c.fill_round_rect(
            minus_r,
            5.0,
            if self.is_hovered(minus_r) { p.subtle_hover } else { p.subtle_bg },
        );
        c.draw_text_center("−", minus_r, 15.0, true, p.text);
        self.add_hit(minus_r, dec);

        c.fill_round_rect(
            val_r,
            5.0,
            if focused || self.is_hovered(val_r) { p.card_bg } else { p.subtle_bg },
        );
        c.stroke_round_rect(
            val_r,
            5.0,
            if focused { 1.5 } else { 1.0 },
            if focused { p.accent } else { p.card_border },
        );
        c.draw_text_center(val_text, val_r, 13.0, true, p.text);
        self.add_hit(val_r, focus_act);

        c.fill_round_rect(
            plus_r,
            5.0,
            if self.is_hovered(plus_r) { p.subtle_hover } else { p.subtle_bg },
        );
        c.draw_text_center("+", plus_r, 15.0, true, p.text);
        self.add_hit(plus_r, inc);
    }

    fn draw_settings(&mut self, c: &Canvas<'_>, cfg: &AppConfig, p: &Palette) {
        // Header: Back arrow + 设置
        let back_r = RectF::new(20.0, 10.0, 32.0, 30.0);
        if self.is_hovered(back_r) {
            c.fill_round_rect(back_r, 5.0, p.subtle_hover);
        }
        c.draw_text_center("‹", back_r, 20.0, false, p.text);
        self.add_hit(back_r, HitAction::BackHome);

        c.draw_text_left("设置", RectF::new(58.0, 10.0, 120.0, 30.0), 19.0, true, p.text);

        // Reminder modes card (Eye & Rest)
        self.draw_mode_card(c, RectF::new(22.0, 50.0, 516.0, 74.0), BreakKind::Eye, "护眼提醒方式", cfg.eye.mode, p);
        self.draw_mode_card(c, RectF::new(22.0, 132.0, 516.0, 74.0), BreakKind::Rest, "休息提醒方式", cfg.rest.mode, p);

        // Smart DND & System SettingsCard group (3 compact rows)
        c.draw_text_left("智能防打扰", RectF::new(24.0, 212.0, 120.0, 18.0), 12.0, true, p.text_sec);
        let dnd_card = RectF::new(22.0, 234.0, 516.0, 118.0);
        c.fill_round_rect(dnd_card, 8.0, p.card_bg);
        c.stroke_round_rect(dnd_card, 8.0, 1.0, p.card_border);

        // Row 1: Fullscreen pause
        c.draw_text_left("全屏时自动暂停", RectF::new(38.0, 241.0, 260.0, 24.0), 13.5, false, p.text);
        let fs_tog = RectF::new(482.0, 243.0, 40.0, 20.0);
        c.draw_win11_toggle(fs_tog, cfg.pause_on_fullscreen, p);
        self.add_hit(fs_tog, HitAction::ToggleFullscreenPause);

        c.draw_line(38.0, 273.0, 522.0, 273.0, 1.0, p.divider);

        // Row 2: Idle auto-reset + clickable minutes pill
        c.draw_text_left("离开电脑自动重置计时", RectF::new(38.0, 281.0, 240.0, 24.0), 13.5, false, p.text);
        let mins_r = RectF::new(400.0, 279.0, 70.0, 26.0);
        c.fill_round_rect(
            mins_r,
            5.0,
            if self.is_hovered(mins_r) { p.subtle_hover } else { p.subtle_bg },
        );
        c.stroke_round_rect(mins_r, 5.0, 1.0, p.card_border);
        c.draw_text_center(&format!("{} 分钟", cfg.idle_reset_minutes), mins_r, 12.0, false, p.text);
        self.add_hit(mins_r, HitAction::CycleIdleMinutes);

        let idle_tog = RectF::new(482.0, 282.0, 40.0, 20.0);
        c.draw_win11_toggle(idle_tog, cfg.idle_reset_enabled, p);
        self.add_hit(idle_tog, HitAction::ToggleIdleReset);

        c.draw_line(38.0, 312.0, 522.0, 312.0, 1.0, p.divider);

        // Row 3: Autostart
        c.draw_text_left("开机自动启动（静默驻留托盘）", RectF::new(38.0, 320.0, 280.0, 24.0), 13.5, false, p.text);
        let auto_tog = RectF::new(482.0, 322.0, 40.0, 20.0);
        c.draw_win11_toggle(auto_tog, cfg.autostart, p);
        self.add_hit(auto_tog, HitAction::ToggleAutostart);
    }

    fn draw_mode_card(
        &mut self,
        c: &Canvas<'_>,
        card: RectF,
        kind: BreakKind,
        title: &str,
        current: ReminderMode,
        p: &Palette,
    ) {
        c.fill_round_rect(card, 8.0, p.card_bg);
        c.stroke_round_rect(card, 8.0, 1.0, p.card_border);

        c.draw_text_left(title, RectF::new(card.x + 16.0, card.y + 8.0, 160.0, 24.0), 13.5, true, p.text);

        let preview_r = RectF::new(card.x + card.w - 86.0, card.y + 8.0, 70.0, 24.0);
        c.fill_round_rect(
            preview_r,
            4.0,
            if self.is_hovered(preview_r) { p.subtle_hover } else { p.subtle_bg },
        );
        c.stroke_round_rect(preview_r, 4.0, 1.0, p.card_border);
        c.draw_text_center("试看效果", preview_r, 11.5, false, p.text);
        self.add_hit(preview_r, HitAction::Preview(kind));

        let modes = [ReminderMode::Toast, ReminderMode::Modal, ReminderMode::Overlay];
        for (i, &mode) in modes.iter().enumerate() {
            let mr = RectF::new(card.x + 16.0 + (i as f32) * 164.0, card.y + 38.0, 154.0, 28.0);
            let selected = current == mode;
            if selected {
                c.fill_round_rect(mr, 5.0, p.subtle_hover);
                c.stroke_round_rect(mr, 5.0, 1.3, p.accent);
            } else if self.is_hovered(mr) {
                c.fill_round_rect(mr, 5.0, p.subtle_bg);
            }
            c.draw_win11_radio(mr.x + 16.0, mr.y + 14.0, selected, p);
            c.draw_text_left(
                mode.display_name(),
                RectF::new(mr.x + 32.0, mr.y, mr.w - 36.0, mr.h),
                13.0,
                selected,
                p.text,
            );
            self.add_hit(mr, HitAction::SetMode(kind, mode));
        }
    }
}
