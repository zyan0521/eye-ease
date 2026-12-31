#![cfg(target_os = "windows")]

use crate::config::{BreakKind, ReminderMode};
use crate::d2d::{rgba, Canvas, D2dFactories, Palette, RectF};
use crate::scheduler::ReminderEvent;

pub const TOAST_W: f32 = 332.0;
pub const TOAST_H: f32 = 148.0;
pub const MODAL_W: f32 = 390.0;
pub const MODAL_H: f32 = 232.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReminderHit {
    StartBreak,
    Skip,
}

pub struct ReminderUi {
    pub event: ReminderEvent,
    pub is_preview: bool,
    pub dark_theme: bool,
    pub resting: bool,
    pub remaining_seconds: u32,
    pub idle_seconds_open: u32,
    /// Animation phase in seconds (used for overlay fade-in/out & calm breathing ring)
    pub anim_time: f32,
    pub fading_out: bool,
    pub fade_out_elapsed: f32,
    pub hover_pos: Option<(f32, f32)>,
    pub start_btn: Option<RectF>,
    pub skip_btn: Option<RectF>,
}

impl ReminderUi {
    pub fn new(event: ReminderEvent, is_preview: bool, dark_theme: bool) -> Self {
        let auto_start = event.mode == ReminderMode::Overlay;
        Self {
            remaining_seconds: event.duration_seconds.max(5),
            event,
            is_preview,
            dark_theme,
            resting: auto_start,
            idle_seconds_open: 0,
            anim_time: 0.0,
            fading_out: false,
            fade_out_elapsed: 0.0,
            hover_pos: None,
            start_btn: None,
            skip_btn: None,
        }
    }

    pub fn hit_test(&self, x: f32, y: f32) -> Option<ReminderHit> {
        if let Some(r) = self.start_btn {
            if !self.resting && r.contains(x, y) {
                return Some(ReminderHit::StartBreak);
            }
        }
        if let Some(r) = self.skip_btn {
            if r.contains(x, y) {
                return Some(ReminderHit::Skip);
            }
        }
        None
    }

    /// Returns true if the window should close now.
    pub fn tick_1s(&mut self) -> bool {
        if self.fading_out {
            return false;
        }
        if self.resting {
            if self.remaining_seconds <= 1 {
                self.remaining_seconds = 0;
                return true;
            }
            self.remaining_seconds -= 1;
        } else if self.event.mode == ReminderMode::Toast && !self.is_preview {
            // Auto-dismiss ignored corner toast after 15 seconds so timers never stall
            self.idle_seconds_open += 1;
            if self.idle_seconds_open >= 15 {
                return true;
            }
        }
        false
    }

    /// Advances 30fps overlay animation. Returns true when fade-out finishes.
    pub fn tick_anim(&mut self, dt: f32) -> bool {
        self.anim_time += dt;
        if self.fading_out {
            self.fade_out_elapsed += dt;
            if self.fade_out_elapsed >= 0.22 {
                return true;
            }
        }
        false
    }

    pub fn render(
        &mut self,
        surface: &crate::d2d::WindowSurface,
        factories: &D2dFactories,
        width: f32,
        height: f32,
        accent_rgb: (f32, f32, f32),
    ) -> windows::core::Result<()> {
        self.start_btn = None;
        self.skip_btn = None;
        let p = Palette::for_theme(self.dark_theme, accent_rgb);
        let c = Canvas::new(surface, factories);

        let is_eye = self.event.kind == BreakKind::Eye;
        let dur_short = if self.event.duration_seconds >= 60 && self.event.duration_seconds % 60 == 0
        {
            format!("{}m", self.event.duration_seconds / 60)
        } else {
            format!("{}s", self.event.duration_seconds)
        };
        let title = if is_eye { "该护眼了" } else { "该休息一下了" };
        let desc = if is_eye {
            format!("抬头看看远处，让眼睛放松 {dur_short}。")
        } else {
            format!("起身活动一下或喝口水，放松 {dur_short}。")
        };
        let display_time = if self.resting {
            if self.remaining_seconds >= 60 {
                format!("{:02}:{:02}", self.remaining_seconds / 60, self.remaining_seconds % 60)
            } else {
                format!("{}s", self.remaining_seconds)
            }
        } else {
            dur_short
        };

        unsafe {
            surface.rt.BeginDraw();
            c.set_identity_transform();
            surface.rt.Clear(Some(&rgba(0.0, 0.0, 0.0, 0.0)));
        }

        match self.event.mode {
            ReminderMode::Toast => self.draw_toast(&c, width, height, title, &desc, &display_time, &p),
            ReminderMode::Modal => self.draw_modal(&c, width, height, title, &desc, &display_time, &p),
            ReminderMode::Overlay => {
                self.draw_overlay(&c, width, height, title, &desc, &display_time, &p)
            }
        }

        unsafe { surface.rt.EndDraw(None, None) }
    }

    fn is_hovered(&self, r: RectF) -> bool {
        self.hover_pos.is_some_and(|(x, y)| r.contains(x, y))
    }

    fn draw_toast(
        &mut self,
        c: &Canvas<'_>,
        w: f32,
        h: f32,
        title: &str,
        desc: &str,
        time_str: &str,
        p: &Palette,
    ) {
        let card = RectF::new(1.0, 1.0, w - 2.0, h - 2.0);
        c.fill_round_rect(card, 8.0, p.popup_bg);
        c.stroke_round_rect(card, 8.0, 1.0, p.strong_border);

        c.draw_text_left(title, RectF::new(18.0, 16.0, 180.0, 24.0), 15.0, true, p.text);
        c.draw_text_right(time_str, RectF::new(200.0, 16.0, w - 218.0, 24.0), 13.0, true, p.accent);
        c.draw_text_left(desc, RectF::new(18.0, 46.0, w - 36.0, 38.0), 13.0, false, p.text_sec);

        let btn_w = (w - 44.0) * 0.5;
        let start_r = RectF::new(18.0, h - 50.0, btn_w, 34.0);
        let skip_r = RectF::new(26.0 + btn_w, h - 50.0, btn_w, 34.0);

        c.fill_round_rect(start_r, 5.0, p.accent);
        let start_lbl = if self.resting {
            format!("休息中 {time_str}")
        } else {
            "开始休息".to_string()
        };
        c.draw_text_center(&start_lbl, start_r, 13.0, true, p.accent_text);

        c.fill_round_rect(
            skip_r,
            5.0,
            if self.is_hovered(skip_r) { p.subtle_hover } else { p.subtle_bg },
        );
        c.stroke_round_rect(skip_r, 5.0, 1.0, p.card_border);
        c.draw_text_center("跳过", skip_r, 13.0, false, p.text);

        self.start_btn = Some(start_r);
        self.skip_btn = Some(skip_r);
    }

    fn draw_modal(
        &mut self,
        c: &Canvas<'_>,
        w: f32,
        h: f32,
        title: &str,
        desc: &str,
        time_str: &str,
        p: &Palette,
    ) {
        let card = RectF::new(1.0, 1.0, w - 2.0, h - 2.0);
        c.fill_round_rect(card, 8.0, p.popup_bg);
        c.stroke_round_rect(card, 8.0, 1.0, p.strong_border);

        c.draw_text_left(title, RectF::new(24.0, 22.0, w - 48.0, 28.0), 18.0, true, p.text);
        c.draw_text_left(desc, RectF::new(24.0, 56.0, w - 48.0, 32.0), 14.0, false, p.text_sec);
        c.draw_text_left(time_str, RectF::new(24.0, 98.0, w - 48.0, 50.0), 40.0, true, p.accent);

        c.draw_line(1.0, h - 68.0, w - 1.0, h - 68.0, 1.0, p.divider);

        let btn_w = (w - 58.0) * 0.5;
        let start_r = RectF::new(24.0, h - 50.0, btn_w, 34.0);
        let skip_r = RectF::new(34.0 + btn_w, h - 50.0, btn_w, 34.0);

        c.fill_round_rect(start_r, 5.0, p.accent);
        let start_lbl = if self.resting { "休息中..." } else { "开始休息" };
        c.draw_text_center(start_lbl, start_r, 13.0, true, p.accent_text);

        c.fill_round_rect(
            skip_r,
            5.0,
            if self.is_hovered(skip_r) { p.subtle_hover } else { p.subtle_bg },
        );
        c.stroke_round_rect(skip_r, 5.0, 1.0, p.card_border);
        c.draw_text_center("跳过", skip_r, 13.0, false, p.text);

        self.start_btn = Some(start_r);
        self.skip_btn = Some(skip_r);
    }

    fn draw_overlay(
        &mut self,
        c: &Canvas<'_>,
        w: f32,
        h: f32,
        title: &str,
        desc: &str,
        time_str: &str,
        p: &Palette,
    ) {
        let alpha = if self.fading_out {
            (1.0 - self.fade_out_elapsed / 0.22).clamp(0.0, 1.0)
        } else {
            (self.anim_time / 0.35).clamp(0.0, 1.0)
        };

        c.fill_radial_frosted(w, h, self.dark_theme, alpha);

        let cx = w * 0.5;
        let cy = h * 0.5 - 36.0;

        let breathe = (self.anim_time * std::f32::consts::TAU / 4.4).sin() * 0.5 + 0.5;
        let radius = 54.0 + breathe * 5.0;

        let track_color = rgba(p.text.r, p.text.g, p.text.b, 0.20 * alpha);
        let ring_color = rgba(p.accent.r, p.accent.g, p.accent.b, 0.92 * alpha);
        let text_col = rgba(p.text.r, p.text.g, p.text.b, alpha);
        let sec_col = rgba(p.text_sec.r, p.text_sec.g, p.text_sec.b, alpha);

        let total = self.event.duration_seconds.max(5) as f32;
        let frac = (self.remaining_seconds as f32 / total).clamp(0.0, 1.0);

        c.stroke_circle(cx, cy, radius, 3.5, track_color);
        c.stroke_progress_arc(cx, cy, radius, frac, 4.0, ring_color);
        c.draw_text_center(
            time_str,
            RectF::new(cx - 60.0, cy - 22.0, 120.0, 44.0),
            28.0,
            true,
            text_col,
        );

        c.draw_text_center(title, RectF::new(cx - 220.0, cy + 78.0, 440.0, 32.0), 22.0, true, text_col);
        c.draw_text_center(desc, RectF::new(cx - 260.0, cy + 114.0, 520.0, 26.0), 14.0, false, sec_col);

        let skip_r = RectF::new(cx - 64.0, cy + 158.0, 128.0, 36.0);
        let btn_bg = rgba(
            p.card_bg.r,
            p.card_bg.g,
            p.card_bg.b,
            (if self.is_hovered(skip_r) { 0.95 } else { 0.82 }) * alpha,
        );
        let btn_border = rgba(p.strong_border.r, p.strong_border.g, p.strong_border.b, alpha);
        c.fill_round_rect(skip_r, 6.0, btn_bg);
        c.stroke_round_rect(skip_r, 6.0, 1.0, btn_border);
        c.draw_text_center("跳过 (Esc)", skip_r, 13.0, false, text_col);

        self.skip_btn = Some(skip_r);
    }
}
