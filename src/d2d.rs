#![cfg(target_os = "windows")]

use crate::win_api::{get_window_dpi, to_wide};
use std::cell::RefCell;
use std::collections::HashMap;
use windows::core::PCWSTR;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP,
    D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1SolidColorBrush,
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE,
    D2D1_ARC_SIZE_SMALL, D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_PRESENT_OPTIONS_NONE,
    D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_ROUNDED_RECT, D2D1_SWEEP_DIRECTION_CLOCKWISE,
    D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

#[derive(Debug, Clone, Copy)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }

    pub fn to_d2d(self) -> D2D_RECT_F {
        D2D_RECT_F {
            left: self.x,
            top: self.y,
            right: self.x + self.w,
            bottom: self.y + self.h,
        }
    }
}

pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub card_bg: D2D1_COLOR_F,
    pub card_border: D2D1_COLOR_F,
    pub subtle_bg: D2D1_COLOR_F,
    pub subtle_hover: D2D1_COLOR_F,
    pub divider: D2D1_COLOR_F,
    pub text: D2D1_COLOR_F,
    pub text_sec: D2D1_COLOR_F,
    pub accent: D2D1_COLOR_F,
    pub accent_text: D2D1_COLOR_F,
    pub toggle_off_border: D2D1_COLOR_F,
    pub toggle_off_knob: D2D1_COLOR_F,
    pub popup_bg: D2D1_COLOR_F,
    pub strong_border: D2D1_COLOR_F,
}

impl Palette {
    pub fn for_theme(dark: bool, accent_rgb: (f32, f32, f32)) -> Self {
        let (ar, ag, ab) = accent_rgb;
        let lum = 0.2126 * ar + 0.7152 * ag + 0.0722 * ab;
        let accent_text = if lum > 0.52 {
            rgba(0.05, 0.05, 0.05, 1.0)
        } else {
            rgba(1.0, 1.0, 1.0, 1.0)
        };

        if dark {
            Self {
                card_bg: rgba(0.18, 0.18, 0.19, 0.84),
                card_border: rgba(1.0, 1.0, 1.0, 0.09),
                subtle_bg: rgba(1.0, 1.0, 1.0, 0.065),
                subtle_hover: rgba(1.0, 1.0, 1.0, 0.12),
                divider: rgba(1.0, 1.0, 1.0, 0.08),
                text: rgba(0.96, 0.96, 0.96, 1.0),
                text_sec: rgba(0.74, 0.74, 0.76, 1.0),
                accent: rgba(ar, ag, ab, 1.0),
                accent_text,
                toggle_off_border: rgba(0.62, 0.62, 0.64, 1.0),
                toggle_off_knob: rgba(0.80, 0.80, 0.82, 1.0),
                popup_bg: rgba(0.19, 0.19, 0.20, 0.98),
                strong_border: rgba(1.0, 1.0, 1.0, 0.18),
            }
        } else {
            Self {
                card_bg: rgba(1.0, 1.0, 1.0, 0.78),
                card_border: rgba(0.0, 0.0, 0.0, 0.075),
                subtle_bg: rgba(0.0, 0.0, 0.0, 0.042),
                subtle_hover: rgba(0.0, 0.0, 0.0, 0.08),
                divider: rgba(0.0, 0.0, 0.0, 0.075),
                text: rgba(0.10, 0.10, 0.11, 1.0),
                text_sec: rgba(0.38, 0.38, 0.40, 1.0),
                accent: rgba(ar, ag, ab, 1.0),
                accent_text,
                toggle_off_border: rgba(0.52, 0.52, 0.54, 1.0),
                toggle_off_knob: rgba(0.36, 0.36, 0.38, 1.0),
                popup_bg: rgba(0.99, 0.99, 0.99, 0.98),
                strong_border: rgba(0.0, 0.0, 0.0, 0.16),
            }
        }
    }
}

pub struct WindowSurface {
    pub rt: ID2D1HwndRenderTarget,
    pub brush: ID2D1SolidColorBrush,
}

pub struct D2dFactories {
    pub d2d: ID2D1Factory,
    pub dwrite: IDWriteFactory,
    text_cache: RefCell<HashMap<(u32, i32, i32), IDWriteTextFormat>>,
}

impl D2dFactories {
    pub fn new() -> windows::core::Result<Self> {
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            Ok(Self {
                d2d,
                dwrite,
                text_cache: RefCell::new(HashMap::new()),
            })
        }
    }

    pub fn create_surface(&self, hwnd: HWND) -> windows::core::Result<WindowSurface> {
        unsafe {
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let w = (rc.right - rc.left).max(1) as u32;
            let h = (rc.bottom - rc.top).max(1) as u32;
            let dpi = get_window_dpi(hwnd);

            let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: dpi,
                dpiY: dpi,
                ..Default::default()
            };
            let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd,
                pixelSize: D2D_SIZE_U { width: w, height: h },
                presentOptions: D2D1_PRESENT_OPTIONS_NONE,
            };
            let rt = self.d2d.CreateHwndRenderTarget(&rt_props, &hwnd_props)?;
            rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            // Grayscale AA avoids ClearType subpixel color fringing on transparent Mica/Acrylic surfaces
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let brush = rt.CreateSolidColorBrush(&rgba(0.0, 0.0, 0.0, 1.0), None)?;
            Ok(WindowSurface { rt, brush })
        }
    }

    pub fn text_format(
        &self,
        size: f32,
        weight: DWRITE_FONT_WEIGHT,
        align: DWRITE_TEXT_ALIGNMENT,
    ) -> windows::core::Result<IDWriteTextFormat> {
        let key = ((size * 10.0).round() as u32, weight.0, align.0);
        if let Some(cached) = self.text_cache.borrow().get(&key) {
            return Ok(cached.clone());
        }
        unsafe {
            let family = to_wide("Segoe UI Variable");
            let locale = to_wide("zh-CN");
            let fmt = self.dwrite.CreateTextFormat(
                PCWSTR(family.as_ptr()),
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                PCWSTR(locale.as_ptr()),
            )?;
            fmt.SetTextAlignment(align)?;
            fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            self.text_cache.borrow_mut().insert(key, fmt.clone());
            Ok(fmt)
        }
    }
}

pub struct Canvas<'a> {
    pub rt: &'a ID2D1HwndRenderTarget,
    pub factories: &'a D2dFactories,
    brush: &'a ID2D1SolidColorBrush,
}

impl<'a> Canvas<'a> {
    pub fn new(surface: &'a WindowSurface, factories: &'a D2dFactories) -> Self {
        Self {
            rt: &surface.rt,
            factories,
            brush: &surface.brush,
        }
    }

    fn set_color(&self, c: D2D1_COLOR_F) {
        unsafe {
            self.brush.SetColor(&c);
        }
    }

    pub fn fill_round_rect(&self, r: RectF, radius: f32, color: D2D1_COLOR_F) {
        self.set_color(color);
        let rr = D2D1_ROUNDED_RECT {
            rect: r.to_d2d(),
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            self.rt.FillRoundedRectangle(&rr, self.brush);
        }
    }

    pub fn stroke_round_rect(&self, r: RectF, radius: f32, width: f32, color: D2D1_COLOR_F) {
        self.set_color(color);
        let rr = D2D1_ROUNDED_RECT {
            rect: r.to_d2d(),
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            self.rt.DrawRoundedRectangle(&rr, self.brush, width, None);
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, radius: f32, color: D2D1_COLOR_F) {
        self.set_color(color);
        let el = D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            self.rt.FillEllipse(&el, self.brush);
        }
    }

    pub fn stroke_circle(&self, cx: f32, cy: f32, radius: f32, width: f32, color: D2D1_COLOR_F) {
        self.set_color(color);
        let el = D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            self.rt.DrawEllipse(&el, self.brush, width, None);
        }
    }

    /// Draws a circular countdown progress arc starting from 12 o'clock clockwise.
    #[allow(dead_code)]
    pub fn stroke_progress_arc(
        &self,
        cx: f32,
        cy: f32,
        radius: f32,
        fraction: f32,
        width: f32,
        color: D2D1_COLOR_F,
    ) {
        let frac = fraction.clamp(0.0, 1.0);
        if frac <= 0.005 {
            return;
        }
        if frac >= 0.995 {
            self.stroke_circle(cx, cy, radius, width, color);
            return;
        }
        let angle = frac * std::f32::consts::TAU;
        let start = D2D_POINT_2F { x: cx, y: cy - radius };
        let end = D2D_POINT_2F {
            x: cx + radius * angle.sin(),
            y: cy - radius * angle.cos(),
        };
        unsafe {
            let Ok(geom) = self.factories.d2d.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = geom.Open() else {
                return;
            };
            sink.BeginFigure(start, D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: end,
                size: D2D_SIZE_F {
                    width: radius,
                    height: radius,
                },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if frac > 0.5 {
                    D2D1_ARC_SIZE_LARGE
                } else {
                    D2D1_ARC_SIZE_SMALL
                },
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            if sink.Close().is_ok() {
                self.set_color(color);
                self.rt.DrawGeometry(&geom, self.brush, width, None);
            }
        }
    }

    pub fn draw_line(&self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, color: D2D1_COLOR_F) {
        self.set_color(color);
        unsafe {
            self.rt.DrawLine(
                D2D_POINT_2F { x: x1, y: y1 },
                D2D_POINT_2F { x: x2, y: y2 },
                self.brush,
                width,
                None,
            );
        }
    }

    pub fn draw_text_left(
        &self,
        text: &str,
        r: RectF,
        size: f32,
        semibold: bool,
        color: D2D1_COLOR_F,
    ) {
        self.draw_text(
            text,
            r,
            size,
            if semibold {
                DWRITE_FONT_WEIGHT_SEMI_BOLD
            } else {
                DWRITE_FONT_WEIGHT_NORMAL
            },
            DWRITE_TEXT_ALIGNMENT_LEADING,
            color,
        );
    }

    pub fn draw_text_center(
        &self,
        text: &str,
        r: RectF,
        size: f32,
        semibold: bool,
        color: D2D1_COLOR_F,
    ) {
        self.draw_text(
            text,
            r,
            size,
            if semibold {
                DWRITE_FONT_WEIGHT_SEMI_BOLD
            } else {
                DWRITE_FONT_WEIGHT_MEDIUM
            },
            DWRITE_TEXT_ALIGNMENT_CENTER,
            color,
        );
    }

    pub fn draw_text_right(
        &self,
        text: &str,
        r: RectF,
        size: f32,
        semibold: bool,
        color: D2D1_COLOR_F,
    ) {
        self.draw_text(
            text,
            r,
            size,
            if semibold {
                DWRITE_FONT_WEIGHT_SEMI_BOLD
            } else {
                DWRITE_FONT_WEIGHT_NORMAL
            },
            DWRITE_TEXT_ALIGNMENT_TRAILING,
            color,
        );
    }

    fn draw_text(
        &self,
        text: &str,
        r: RectF,
        size: f32,
        weight: DWRITE_FONT_WEIGHT,
        align: DWRITE_TEXT_ALIGNMENT,
        color: D2D1_COLOR_F,
    ) {
        let Ok(fmt) = self.factories.text_format(size, weight, align) else {
            return;
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        self.set_color(color);
        unsafe {
            self.rt.DrawText(
                &wide,
                &fmt,
                &r.to_d2d(),
                self.brush,
                windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_NONE,
                windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    /// Authentic Win11 ToggleSwitch (40x20px pill, hollow bordered OFF track, accent ON fill)
    pub fn draw_win11_toggle(&self, r: RectF, on: bool, p: &Palette) {
        if on {
            self.fill_round_rect(r, r.h * 0.5, p.accent);
            self.fill_circle(r.x + r.w - 10.0, r.y + r.h * 0.5, 6.0, p.accent_text);
        } else {
            self.stroke_round_rect(
                RectF::new(r.x + 0.75, r.y + 0.75, r.w - 1.5, r.h - 1.5),
                (r.h - 1.5) * 0.5,
                1.3,
                p.toggle_off_border,
            );
            self.fill_circle(r.x + 10.0, r.y + r.h * 0.5, 6.0, p.toggle_off_knob);
        }
    }

    /// Authentic Win11 concentric radio button dot
    pub fn draw_win11_radio(&self, cx: f32, cy: f32, selected: bool, p: &Palette) {
        if selected {
            self.fill_circle(cx, cy, 8.0, p.accent);
            self.fill_circle(cx, cy, 3.6, p.accent_text);
        } else {
            self.stroke_circle(cx, cy, 7.5, 1.4, p.toggle_off_border);
        }
    }

    /// Crisp vector Sun (in dark mode) or true geometric Crescent Moon (in light mode)
    pub fn draw_theme_icon(&self, cx: f32, cy: f32, is_dark: bool, color: D2D1_COLOR_F) {
        if is_dark {
            self.stroke_circle(cx, cy, 3.6, 1.4, color);
            for i in 0..8 {
                let ang = (i as f32) * std::f32::consts::FRAC_PI_4;
                let (s, c) = ang.sin_cos();
                self.draw_line(
                    cx + c * 5.8,
                    cy + s * 5.8,
                    cx + c * 7.6,
                    cy + s * 7.6,
                    1.3,
                    color,
                );
            }
        } else {
            // True crescent moon via ID2D1PathGeometry (outer large arc + inner cutout arc)
            unsafe {
                let Ok(geom) = self.factories.d2d.CreatePathGeometry() else {
                    return;
                };
                let Ok(sink) = geom.Open() else {
                    return;
                };
                let p_top = D2D_POINT_2F {
                    x: cx + 1.0,
                    y: cy - 6.2,
                };
                let p_right = D2D_POINT_2F {
                    x: cx + 6.2,
                    y: cy + 1.0,
                };
                sink.BeginFigure(p_top, D2D1_FIGURE_BEGIN_FILLED);
                sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: p_right,
                    size: D2D_SIZE_F {
                        width: 6.4,
                        height: 6.4,
                    },
                    rotationAngle: 0.0,
                    sweepDirection: D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
                    arcSize: D2D1_ARC_SIZE_LARGE,
                });
                sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: p_top,
                    size: D2D_SIZE_F {
                        width: 5.2,
                        height: 5.2,
                    },
                    rotationAngle: 0.0,
                    sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                    arcSize: D2D1_ARC_SIZE_SMALL,
                });
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                if sink.Close().is_ok() {
                    self.set_color(color);
                    self.rt.DrawGeometry(&geom, self.brush, 1.4, None);
                }
            }
        }
    }

    /// Crisp vector Sliders icon centered at (cx, cy)
    pub fn draw_sliders_icon(&self, cx: f32, cy: f32, color: D2D1_COLOR_F) {
        self.draw_line(cx - 6.0, cy - 4.0, cx + 6.0, cy - 4.0, 1.3, color);
        self.fill_circle(cx + 2.0, cy - 4.0, 2.0, color);
        self.draw_line(cx - 6.0, cy, cx + 6.0, cy, 1.3, color);
        self.fill_circle(cx - 2.5, cy, 2.0, color);
        self.draw_line(cx - 6.0, cy + 4.0, cx + 6.0, cy + 4.0, 1.3, color);
        self.fill_circle(cx + 1.5, cy + 4.0, 2.0, color);
    }

    /// Crisp vector Gear icon centered at (cx, cy)
    pub fn draw_gear_icon(&self, cx: f32, cy: f32, color: D2D1_COLOR_F) {
        self.stroke_circle(cx, cy, 2.6, 1.4, color);
        self.stroke_circle(cx, cy, 5.4, 1.4, color);
        for i in 0..6 {
            let ang = (i as f32) * (std::f32::consts::PI / 3.0);
            let (s, c) = ang.sin_cos();
            self.draw_line(
                cx + c * 5.6,
                cy + s * 5.6,
                cx + c * 7.4,
                cy + s * 7.4,
                1.7,
                color,
            );
        }
    }

    /// Radial frosted vignette gradient for the fullscreen blur overlay
    pub fn fill_radial_frosted(&self, w: f32, h: f32, dark: bool, alpha_scale: f32) {
        let (r, g, b) = if dark {
            (0.08, 0.09, 0.11)
        } else {
            (0.96, 0.95, 0.93)
        };
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: rgba(r, g, b, 0.54 * alpha_scale),
            },
            D2D1_GRADIENT_STOP {
                position: 0.55,
                color: rgba(r, g, b, 0.34 * alpha_scale),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: rgba(r, g, b, 0.14 * alpha_scale),
            },
        ];
        unsafe {
            let Ok(stop_col) = self.rt.CreateGradientStopCollection(
                &stops,
                windows::Win32::Graphics::Direct2D::D2D1_GAMMA_2_2,
                windows::Win32::Graphics::Direct2D::D2D1_EXTEND_MODE_CLAMP,
            ) else {
                return;
            };
            let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center: D2D_POINT_2F {
                    x: w * 0.5,
                    y: h * 0.5,
                },
                gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
                radiusX: w * 0.55,
                radiusY: h * 0.55,
            };
            if let Ok(brush) = self.rt.CreateRadialGradientBrush(&props, None, &stop_col) {
                self.rt
                    .FillRectangle(&RectF::new(0.0, 0.0, w, h).to_d2d(), &brush);
            }
        }
    }

    pub fn set_identity_transform(&self) {
        let identity = Matrix3x2 {
            M11: 1.0,
            M12: 0.0,
            M21: 0.0,
            M22: 1.0,
            M31: 0.0,
            M32: 0.0,
        };
        unsafe {
            self.rt.SetTransform(&identity);
        }
    }
}
