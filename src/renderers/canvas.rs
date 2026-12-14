//! High-DPI anti-aliased 2D rendering canvas backed by `tiny-skia` + `ab_glyph` (zero tofu boxes).

use std::f32::consts::PI;
use std::fs;
use std::sync::OnceLock;

use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
use image::RgbImage;
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform,
};

#[derive(Debug, Clone, Copy)]
pub enum FontKind {
    Cn,
    Tech,
    Mono,
}

struct FontBank {
    cn: Option<FontVec>,
    tech: Option<FontVec>,
    mono: Option<FontVec>,
}

static FONTS: OnceLock<FontBank> = OnceLock::new();

fn load_first_font(candidates: &[&str]) -> Option<FontVec> {
    for p in candidates {
        if let Ok(bytes) = fs::read(p) {
            // Try TTC index 0 first (works for both TTF and TTC)
            if let Ok(f) = FontVec::try_from_vec_and_index(bytes, 0) {
                return Some(f);
            }
        }
    }
    None
}

fn font_bank() -> &'static FontBank {
    FONTS.get_or_init(|| FontBank {
        cn: load_first_font(&[
            r"C:\Windows\Fonts\msyhbd.ttc",
            r"C:\Windows\Fonts\msyh.ttc",
            r"C:\Windows\Fonts\simhei.ttf",
        ]),
        tech: load_first_font(&[
            r"C:\Windows\Fonts\bahnschrift.ttf",
            r"C:\Windows\Fonts\segoeuib.ttf",
            r"C:\Windows\Fonts\arialbd.ttf",
        ]),
        mono: load_first_font(&[
            r"C:\Windows\Fonts\consolab.ttf",
            r"C:\Windows\Fonts\consola.ttf",
            r"C:\Windows\Fonts\lucon.ttf",
        ]),
    })
}

fn pick_font(kind: FontKind) -> Option<&'static FontVec> {
    let bank = font_bank();
    match kind {
        FontKind::Cn => bank.cn.as_ref().or(bank.tech.as_ref()),
        FontKind::Tech => bank.tech.as_ref().or(bank.cn.as_ref()),
        FontKind::Mono => bank
            .mono
            .as_ref()
            .or(bank.tech.as_ref())
            .or(bank.cn.as_ref()),
    }
}

pub struct Canvas {
    pub pixmap: Pixmap,
    pub width: u32,
    pub height: u32,
}

impl Canvas {
    pub fn new(width: u32, height: u32, bg: [u8; 3]) -> Self {
        let mut pixmap = Pixmap::new(width, height).expect("valid canvas dimensions");
        pixmap.fill(Color::from_rgba8(bg[0], bg[1], bg[2], 255));
        Self {
            pixmap,
            width,
            height,
        }
    }

    pub fn from_rgb(img: &RgbImage) -> Self {
        let (w, h) = img.dimensions();
        let mut pixmap = Pixmap::new(w, h).expect("valid rgb dimensions");
        let dst = pixmap.data_mut();
        for (src, px) in img.as_raw().chunks_exact(3).zip(dst.chunks_exact_mut(4)) {
            px[0] = src[0];
            px[1] = src[1];
            px[2] = src[2];
            px[3] = 255;
        }
        Self {
            pixmap,
            width: w,
            height: h,
        }
    }

    pub fn to_rgb(&self) -> RgbImage {
        let src = self.pixmap.data();
        let mut raw = vec![0u8; (self.width as usize) * (self.height as usize) * 3];
        for (px, dst) in src.chunks_exact(4).zip(raw.chunks_exact_mut(3)) {
            dst[0] = px[0];
            dst[1] = px[1];
            dst[2] = px[2];
        }
        RgbImage::from_raw(self.width, self.height, raw).expect("rgb buffer match")
    }

    fn paint(rgba: [u8; 4]) -> Paint<'static> {
        let mut p = Paint::default();
        p.set_color(Color::from_rgba8(rgba[0], rgba[1], rgba[2], rgba[3]));
        p.anti_alias = true;
        p
    }

    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, rgba: [u8; 4]) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        if let Some(rect) = tiny_skia::Rect::from_xywh(x, y, w, h) {
            let paint = Self::paint(rgba);
            self.pixmap
                .fill_rect(rect, &paint, Transform::identity(), None);
        }
    }

    pub fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32, width: f32, rgba: [u8; 4]) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        if let Some(rect) = tiny_skia::Rect::from_xywh(x, y, w, h) {
            let mut pb = PathBuilder::new();
            pb.push_rect(rect);
            if let Some(path) = pb.finish() {
                let paint = Self::paint(rgba);
                let stroke = Stroke {
                    width,
                    ..Default::default()
                };
                self.pixmap
                    .stroke_path(&path, &paint, &stroke, Transform::identity(), None);
            }
        }
    }

    fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
        if w <= 0.0 || h <= 0.0 {
            return None;
        }
        let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
        let k = r * 0.55228475;
        let x2 = x + w;
        let y2 = y + h;
        let mut pb = PathBuilder::new();
        pb.move_to(x + r, y);
        pb.line_to(x2 - r, y);
        if r > 0.0 {
            pb.cubic_to(x2 - r + k, y, x2, y + r - k, x2, y + r);
        }
        pb.line_to(x2, y2 - r);
        if r > 0.0 {
            pb.cubic_to(x2, y2 - r + k, x2 - r + k, y2, x2 - r, y2);
        }
        pb.line_to(x + r, y2);
        if r > 0.0 {
            pb.cubic_to(x + r - k, y2, x, y2 - r + k, x, y2 - r);
        }
        pb.line_to(x, y + r);
        if r > 0.0 {
            pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
        }
        pb.close();
        pb.finish()
    }

    pub fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, rgba: [u8; 4]) {
        if let Some(path) = Self::rounded_rect_path(x, y, w, h, r) {
            let paint = Self::paint(rgba);
            self.pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }

    pub fn stroke_rounded_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        stroke_w: f32,
        rgba: [u8; 4],
    ) {
        if let Some(path) = Self::rounded_rect_path(x, y, w, h, r) {
            let paint = Self::paint(rgba);
            let stroke = Stroke {
                width: stroke_w,
                ..Default::default()
            };
            self.pixmap
                .stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, rgba: [u8; 4]) {
        if r <= 0.0 {
            return;
        }
        if let Some(path) = PathBuilder::from_circle(cx, cy, r) {
            let paint = Self::paint(rgba);
            self.pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }

    pub fn fill_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, rgba: [u8; 4]) {
        if rx <= 0.0 || ry <= 0.0 {
            return;
        }
        if let Some(rect) = tiny_skia::Rect::from_xywh(cx - rx, cy - ry, rx * 2.0, ry * 2.0) {
            let path = PathBuilder::from_oval(rect);
            if let Some(p) = path {
                let paint = Self::paint(rgba);
                self.pixmap
                    .fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
            }
        }
    }

    pub fn stroke_circle(&mut self, cx: f32, cy: f32, r: f32, width: f32, rgba: [u8; 4]) {
        if r <= 0.0 {
            return;
        }
        if let Some(path) = PathBuilder::from_circle(cx, cy, r) {
            let paint = Self::paint(rgba);
            let stroke = Stroke {
                width,
                ..Default::default()
            };
            self.pixmap
                .stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }

    pub fn stroke_arc(
        &mut self,
        cx: f32,
        cy: f32,
        r: f32,
        start_deg: f32,
        end_deg: f32,
        width: f32,
        rgba: [u8; 4],
    ) {
        let span = end_deg - start_deg;
        if span.abs() < 0.5 || r <= 0.0 {
            return;
        }
        let steps = ((span.abs() / 4.0).ceil() as usize).clamp(4, 180);
        let mut pb = PathBuilder::new();
        for i in 0..=steps {
            let deg = start_deg + span * (i as f32 / steps as f32);
            let rad = deg * PI / 180.0;
            let x = cx + r * rad.cos();
            let y = cy + r * rad.sin();
            if i == 0 {
                pb.move_to(x, y);
            } else {
                pb.line_to(x, y);
            }
        }
        if let Some(path) = pb.finish() {
            let paint = Self::paint(rgba);
            let stroke = Stroke {
                width,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Default::default()
            };
            self.pixmap
                .stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }

    pub fn stroke_line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, rgba: [u8; 4]) {
        let mut pb = PathBuilder::new();
        pb.move_to(x0, y0);
        pb.line_to(x1, y1);
        if let Some(path) = pb.finish() {
            let paint = Self::paint(rgba);
            let stroke = Stroke {
                width,
                line_cap: LineCap::Round,
                ..Default::default()
            };
            self.pixmap
                .stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }

    pub fn stroke_polyline(&mut self, pts: &[(f32, f32)], width: f32, rgba: [u8; 4]) {
        if pts.len() < 2 {
            return;
        }
        let mut pb = PathBuilder::new();
        pb.move_to(pts[0].0, pts[0].1);
        for &(x, y) in &pts[1..] {
            pb.line_to(x, y);
        }
        if let Some(path) = pb.finish() {
            let paint = Self::paint(rgba);
            let stroke = Stroke {
                width,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Default::default()
            };
            self.pixmap
                .stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }

    pub fn fill_polygon(&mut self, pts: &[(f32, f32)], rgba: [u8; 4]) {
        if pts.len() < 3 {
            return;
        }
        let mut pb = PathBuilder::new();
        pb.move_to(pts[0].0, pts[0].1);
        for &(x, y) in &pts[1..] {
            pb.line_to(x, y);
        }
        pb.close();
        if let Some(path) = pb.finish() {
            let paint = Self::paint(rgba);
            self.pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }

    /// Blit an `RgbImage` directly at `(ox, oy)`.
    pub fn blit_rgb(&mut self, img: &RgbImage, ox: i32, oy: i32) {
        let (sw, sh) = img.dimensions();
        let (dw, dh) = (self.width as i32, self.height as i32);
        let dst = self.pixmap.data_mut();
        let src = img.as_raw();
        for sy in 0..sh as i32 {
            let dy = oy + sy;
            if dy < 0 || dy >= dh {
                continue;
            }
            for sx in 0..sw as i32 {
                let dx = ox + sx;
                if dx < 0 || dx >= dw {
                    continue;
                }
                let si = ((sy as usize) * (sw as usize) + (sx as usize)) * 3;
                let di = ((dy as usize) * (self.width as usize) + (dx as usize)) * 4;
                dst[di] = src[si];
                dst[di + 1] = src[si + 1];
                dst[di + 2] = src[si + 2];
                dst[di + 3] = 255;
            }
        }
    }

    /// Blit a circularly masked, rotated square image centered at `(cx, cy)` with radius `r`.
    pub fn blit_circle_rotated(
        &mut self,
        img: &RgbImage,
        cx: i32,
        cy: i32,
        r: i32,
        angle_deg: f32,
    ) {
        let (sw, sh) = img.dimensions();
        if sw == 0 || sh == 0 || r <= 0 {
            return;
        }
        let rad = -angle_deg * PI / 180.0;
        let cos_a = rad.cos();
        let sin_a = rad.sin();
        let r2 = (r * r) as f32;
        let scx = sw as f32 * 0.5;
        let scy = sh as f32 * 0.5;
        let scale = (sw.min(sh) as f32 * 0.5) / r as f32;
        let (dw, dh) = (self.width as i32, self.height as i32);
        let dst = self.pixmap.data_mut();
        let src = img.as_raw();

        for dy_off in -r..=r {
            let dy = cy + dy_off;
            if dy < 0 || dy >= dh {
                continue;
            }
            for dx_off in -r..=r {
                let dist2 = (dx_off * dx_off + dy_off * dy_off) as f32;
                if dist2 > r2 {
                    continue;
                }
                let dx = cx + dx_off;
                if dx < 0 || dx >= dw {
                    continue;
                }
                let fx = dx_off as f32 * scale;
                let fy = dy_off as f32 * scale;
                let sx = (scx + fx * cos_a - fy * sin_a).round() as i32;
                let sy = (scy + fx * sin_a + fy * cos_a).round() as i32;
                if sx >= 0 && sx < sw as i32 && sy >= 0 && sy < sh as i32 {
                    let si = ((sy as usize) * (sw as usize) + (sx as usize)) * 3;
                    let di = ((dy as usize) * (self.width as usize) + (dx as usize)) * 4;
                    dst[di] = src[si];
                    dst[di + 1] = src[si + 1];
                    dst[di + 2] = src[si + 2];
                    dst[di + 3] = 255;
                }
            }
        }
    }

    pub fn measure_text(&self, text: &str, size: f32, kind: FontKind) -> (f32, f32) {
        let Some(font) = pick_font(kind) else {
            return (text.chars().count() as f32 * size * 0.55, size);
        };
        let scale = PxScale::from(size);
        let scaled = font.as_scaled(scale);
        let mut width = 0.0f32;
        let mut prev = None;
        for ch in text.chars() {
            let gid = font.glyph_id(ch);
            if let Some(p) = prev {
                width += scaled.kern(p, gid);
            }
            width += scaled.h_advance(gid);
            prev = Some(gid);
        }
        (width, scaled.ascent() - scaled.descent())
    }

    /// Draw anti-aliased text with top-left anchor `(x, y)` (matches Pillow's default anchor).
    pub fn draw_text(
        &mut self,
        x: f32,
        y: f32,
        text: &str,
        size: f32,
        kind: FontKind,
        rgba: [u8; 4],
    ) {
        let Some(primary) = pick_font(kind) else {
            return;
        };
        let fallback = font_bank().cn.as_ref();
        let scale = PxScale::from(size);
        let primary_scaled = primary.as_scaled(scale);
        let baseline_y = y + primary_scaled.ascent();

        let (dw, dh) = (self.width as i32, self.height as i32);
        let data = self.pixmap.data_mut();
        let (tr, tg, tb, ta) = (
            rgba[0] as f32,
            rgba[1] as f32,
            rgba[2] as f32,
            rgba[3] as f32 / 255.0,
        );

        let mut cursor_x = x;
        for ch in text.chars() {
            let (font, gid) = {
                let g = primary.glyph_id(ch);
                if g.0 != 0 {
                    (primary, g)
                } else if let Some(fb) = fallback {
                    (fb, fb.glyph_id(ch))
                } else {
                    (primary, g)
                }
            };
            let sf = font.as_scaled(scale);
            let glyph = gid.with_scale_and_position(scale, ab_glyph::point(cursor_x, baseline_y));
            if let Some(outlined) = font.outline_glyph(glyph) {
                let bounds = outlined.px_bounds();
                let bx = bounds.min.x as i32;
                let by = bounds.min.y as i32;
                outlined.draw(|gx, gy, cov| {
                    let a = (cov * ta).clamp(0.0, 1.0);
                    if a <= 0.004 {
                        return;
                    }
                    let px = bx + gx as i32;
                    let py = by + gy as i32;
                    if px >= 0 && px < dw && py >= 0 && py < dh {
                        let di = ((py as usize) * (self.width as usize) + (px as usize)) * 4;
                        let inv = 1.0 - a;
                        data[di] = (tr * a + data[di] as f32 * inv).min(255.0) as u8;
                        data[di + 1] = (tg * a + data[di + 1] as f32 * inv).min(255.0) as u8;
                        data[di + 2] = (tb * a + data[di + 2] as f32 * inv).min(255.0) as u8;
                        data[di + 3] = 255;
                    }
                });
            }
            cursor_x += sf.h_advance(gid);
        }
    }

    pub fn draw_text_centered(
        &mut self,
        cx: f32,
        cy: f32,
        text: &str,
        size: f32,
        kind: FontKind,
        rgba: [u8; 4],
    ) {
        let (tw, th) = self.measure_text(text, size, kind);
        self.draw_text(cx - tw * 0.5, cy - th * 0.5, text, size, kind, rgba);
    }

    // ── Pure Geometric Vector Icons (zero font/emoji dependency!) ────────

    pub fn icon_play_pause(&mut self, cx: f32, cy: f32, sz: f32, col: [u8; 3]) {
        let r = sz * 0.44;
        let c = [col[0], col[1], col[2], 255];
        self.fill_polygon(
            &[
                (cx - r, cy - r * 0.85),
                (cx - r, cy + r * 0.85),
                (cx + r * 0.12, cy),
            ],
            c,
        );
        let bw = (sz * 0.14).max(3.0);
        let bh = r * 1.6;
        self.fill_rounded_rect(cx + r * 0.30, cy - bh * 0.5, bw, bh, 1.5, c);
        self.fill_rounded_rect(cx + r * 0.30 + bw + 3.0, cy - bh * 0.5, bw, bh, 1.5, c);
    }

    pub fn icon_next(&mut self, cx: f32, cy: f32, sz: f32, col: [u8; 3]) {
        let r = sz * 0.42;
        let c = [col[0], col[1], col[2], 255];
        self.fill_polygon(
            &[
                (cx - r, cy - r * 0.85),
                (cx - r, cy + r * 0.85),
                (cx + r * 0.35, cy),
            ],
            c,
        );
        let bw = (sz * 0.15).max(3.0);
        self.fill_rounded_rect(cx + r * 0.45, cy - r * 0.82, bw, r * 1.64, 1.5, c);
    }

    pub fn icon_prev(&mut self, cx: f32, cy: f32, sz: f32, col: [u8; 3]) {
        let r = sz * 0.42;
        let c = [col[0], col[1], col[2], 255];
        let bw = (sz * 0.15).max(3.0);
        self.fill_rounded_rect(cx - r * 0.85, cy - r * 0.82, bw, r * 1.64, 1.5, c);
        self.fill_polygon(
            &[
                (cx + r, cy - r * 0.85),
                (cx + r, cy + r * 0.85),
                (cx - r * 0.35, cy),
            ],
            c,
        );
    }

    pub fn icon_mute(&mut self, cx: f32, cy: f32, sz: f32, col: [u8; 3]) {
        let r = sz * 0.42;
        let c = [col[0], col[1], col[2], 255];
        self.fill_polygon(
            &[
                (cx - r, cy - r * 0.38),
                (cx - r * 0.42, cy - r * 0.38),
                (cx + r * 0.08, cy - r * 0.85),
                (cx + r * 0.08, cy + r * 0.85),
                (cx - r * 0.42, cy + r * 0.38),
                (cx - r, cy + r * 0.38),
            ],
            c,
        );
        let xc = [255, 85, 115, 255];
        self.stroke_line(cx + r * 0.34, cy - r * 0.46, cx + r, cy + r * 0.46, 2.5, xc);
        self.stroke_line(cx + r, cy - r * 0.46, cx + r * 0.34, cy + r * 0.46, 2.5, xc);
    }

    pub fn icon_grid(&mut self, cx: f32, cy: f32, sz: f32, col: [u8; 3]) {
        let s = sz * 0.36;
        let g = sz * 0.10;
        let c = [col[0], col[1], col[2], 255];
        for dx in [-1.0f32, 1.0] {
            for dy in [-1.0f32, 1.0] {
                let x = cx + dx * (s * 0.5 + g) - s * 0.5;
                let y = cy + dy * (s * 0.5 + g) - s * 0.5;
                self.fill_rounded_rect(x, y, s, s, 2.0, c);
            }
        }
    }

    pub fn icon_music_note(&mut self, cx: f32, cy: f32, sz: f32, col: [u8; 3]) {
        let r = sz * 0.44;
        let c = [col[0], col[1], col[2], 255];
        self.fill_circle(cx - r * 0.45, cy + r * 0.48, r * 0.30, c);
        self.fill_circle(cx + r * 0.42, cy + r * 0.32, r * 0.30, c);
        self.stroke_line(
            cx - r * 0.20,
            cy + r * 0.42,
            cx - r * 0.20,
            cy - r * 0.72,
            3.0,
            c,
        );
        self.stroke_line(
            cx + r * 0.66,
            cy + r * 0.26,
            cx + r * 0.66,
            cy - r * 0.85,
            3.0,
            c,
        );
        self.stroke_line(
            cx - r * 0.20,
            cy - r * 0.72,
            cx + r * 0.66,
            cy - r * 0.85,
            4.0,
            c,
        );
    }

    pub fn icon_video(&mut self, cx: f32, cy: f32, sz: f32, col: [u8; 3]) {
        let r = sz * 0.46;
        let c = [col[0], col[1], col[2], 255];
        self.stroke_rounded_rect(cx - r, cy - r * 0.72, r * 2.0, r * 1.44, 4.0, 2.2, c);
        self.fill_polygon(
            &[
                (cx - r * 0.25, cy - r * 0.36),
                (cx - r * 0.25, cy + r * 0.36),
                (cx + r * 0.38, cy),
            ],
            c,
        );
    }

    pub fn icon_pet(&mut self, cx: f32, cy: f32, sz: f32, col: [u8; 3]) {
        let r = sz * 0.42;
        let c = [col[0], col[1], col[2], 255];
        self.fill_polygon(
            &[
                (cx - r * 0.8, cy - r * 0.2),
                (cx - r * 0.6, cy - r * 0.9),
                (cx - r * 0.15, cy - r * 0.45),
            ],
            c,
        );
        self.fill_polygon(
            &[
                (cx + r * 0.8, cy - r * 0.2),
                (cx + r * 0.6, cy - r * 0.9),
                (cx + r * 0.15, cy - r * 0.45),
            ],
            c,
        );
        self.fill_ellipse(cx, cy + r * 0.08, r * 0.78, r * 0.62, c);
        self.fill_circle(cx - r * 0.28, cy + r * 0.02, 2.4, [10, 14, 24, 255]);
        self.fill_circle(cx + r * 0.28, cy + r * 0.02, 2.4, [10, 14, 24, 255]);
    }

    pub fn icon_heart(&mut self, cx: f32, cy: f32, sz: f32, col: [u8; 3]) {
        let r = sz * 0.28;
        let c = [col[0], col[1], col[2], 255];
        self.fill_circle(cx - r * 0.85, cy - r * 0.35, r, c);
        self.fill_circle(cx + r * 0.85, cy - r * 0.35, r, c);
        self.fill_polygon(
            &[
                (cx - r * 1.75, cy - r * 0.10),
                (cx + r * 1.75, cy - r * 0.10),
                (cx, cy + r * 1.85),
            ],
            c,
        );
    }

    pub fn icon_arrow(&mut self, cx: f32, cy: f32, sz: f32, dir: &str, col: [u8; 3]) {
        let r = sz * 0.5;
        let c = [col[0], col[1], col[2], 255];
        let pts = match dir {
            "up" => [(cx, cy - r), (cx - r, cy + r * 0.7), (cx + r, cy + r * 0.7)],
            "down" => [(cx, cy + r), (cx - r, cy - r * 0.7), (cx + r, cy - r * 0.7)],
            "left" => [(cx - r, cy), (cx + r * 0.7, cy - r), (cx + r * 0.7, cy + r)],
            _ => [(cx + r, cy), (cx - r * 0.7, cy - r), (cx - r * 0.7, cy + r)],
        };
        self.fill_polygon(&pts, c);
    }
}
