//! The editor and both physical displays share this pixel-space compositor.
use super::canvas::{Canvas, FontKind};
use super::wallpaper::LiveWallpaperRenderer;
use crate::sources::{
    audio::AudioSnapshot, media_player::resize_cover, telemetry::TelemetrySnapshot,
};
use chrono::{Datelike, Local};
use image::RgbImage;
use serde::{Deserialize, Serialize};

pub const KINDS: &[&str] = &[
    "time",
    "seconds",
    "date",
    "calendar",
    "focus_timer",
    "focus_status",
    "net_graph",
    "uptime",
    "disk_free",
    "text",
    "cpu",
    "ram",
    "gpu",
    "temp",
    "cpu_temp",
    "power",
    "vram",
    "upload",
    "download",
    "track",
    "artist",
    "lyrics",
    "cover",
    "bars",
    "cpu_graph",
    "gpu_graph",
    "button",
    "image",
    "box",
    "ring",
    "cpu_ring",
    "line",
];
const ACTIONS: &[&str] = &[
    "media:play_pause",
    "media:next",
    "media:prev",
    "media:mute",
    "media:vol_up",
    "media:vol_down",
    "dim:toggle",
    "mode:next",
    "pomodoro:toggle",
    "pomodoro:reset",
    "scene:next",
    "scene:prev",
];

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(default)]
pub struct Element {
    pub kind: String,
    pub text: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub color: String,
    pub bg: String,
    pub alpha: u8,
    pub opacity: u8,
    pub size: i32,
    pub radius: i32,
    pub font: String,
    pub align: String,
    pub fit: String,
    pub action: String,
    pub image: String,
    pub locked: bool,
    pub hidden: bool,
}
impl Default for Element {
    fn default() -> Self {
        Self {
            kind: "time".into(),
            text: String::new(),
            x: 16,
            y: 16,
            w: 180,
            h: 60,
            color: "#ffffff".into(),
            bg: "#071221".into(),
            alpha: 0,
            opacity: 100,
            size: 44,
            radius: 10,
            font: "tech".into(),
            align: "center".into(),
            fit: "contain".into(),
            action: "media:play_pause".into(),
            image: "aurora_camp".into(),
            locked: false,
            hidden: false,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(default)]
pub struct Layout {
    pub background: String,
    pub wallpaper: String,
    pub color: String,
    pub shade: u8,
    pub elements: Vec<Element>,
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            background: "wallpaper".into(),
            wallpaper: "aurora_camp".into(),
            color: "#081524".into(),
            shade: 24,
            elements: vec![],
        }
    }
}

pub fn dimensions(role: &str) -> (u32, u32) {
    if role == "vk03" {
        (960, 360)
    } else {
        (320, 240)
    }
}
pub fn hex(s: &str) -> Option<[u8; 3]> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}
fn rgba(s: &str, opacity: u8) -> [u8; 4] {
    let [r, g, b] = hex(s).unwrap_or([255, 255, 255]);
    [r, g, b, (opacity.min(100) as u16 * 255 / 100) as u8]
}

impl Layout {
    pub fn initial(role: &str) -> Self {
        let mut out = Self::default();
        let mut add = |kind: &str, x, y, w, h, size, color: &str, align: &str, alpha| {
            out.elements.push(Element {
                kind: kind.into(),
                x,
                y,
                w,
                h,
                size,
                color: color.into(),
                align: align.into(),
                alpha,
                ..Default::default()
            });
        };
        if role == "vk03" {
            add("time", 37, 42, 375, 134, 149, "#ffffff", "left", 0);
            add("date", 48, 177, 280, 42, 30, "#a9ffec", "left", 0);
            add("cpu", 48, 265, 164, 58, 28, "#a9ffec", "center", 72);
            add("ram", 224, 265, 170, 58, 28, "#ffffff", "center", 72);
            add("download", 406, 265, 204, 58, 27, "#ffffff", "center", 72);
            add("bars", 665, 243, 245, 84, 20, "#a9ffec", "center", 0);
        } else {
            add("ring", 61, 8, 198, 198, 43, "#a9ffec", "center", 57);
            add("time", 85, 192, 150, 42, 32, "#ffffff", "center", 0);
        }
        out
    }
    pub fn normalize(mut self, role: &str) -> Self {
        let (w, h) = dimensions(role);
        if !matches!(
            self.background.as_str(),
            "wallpaper" | "solid" | "ambient" | "ocean" | "orbit"
        ) {
            self.background = "solid".into();
        }
        if hex(&self.color).is_none() {
            self.color = "#081524".into();
        }
        self.wallpaper = self.wallpaper.chars().take(175).collect();
        self.shade = self.shade.min(100);
        self.elements.retain(|e| KINDS.contains(&e.kind.as_str()));
        self.elements.truncate(32);
        for e in &mut self.elements {
            e.w = e.w.clamp(12, w as i32);
            e.h = e.h.clamp(6, h as i32);
            e.x = e.x.clamp(0, w as i32 - e.w);
            e.y = e.y.clamp(0, h as i32 - e.h);
            e.radius = e.radius.clamp(0, 180);
            e.size = e.size.clamp(8, 320);
            e.alpha = e.alpha.min(100);
            e.opacity = e.opacity.min(100);
            if hex(&e.color).is_none() {
                e.color = "#ffffff".into();
            }
            if hex(&e.bg).is_none() {
                e.bg = "#071221".into();
            }
            e.text = e
                .text
                .chars()
                .filter(|x| !x.is_control())
                .take(100)
                .collect();
            e.image = e.image.chars().take(175).collect();
            if !matches!(e.fit.as_str(), "stretch" | "contain" | "cover") {
                e.fit = "contain".into();
            }
            if !matches!(e.align.as_str(), "left" | "center" | "right") {
                e.align = "center".into();
            }
            if !matches!(e.font.as_str(), "cn" | "mono" | "tech") {
                e.font = "tech".into();
            }
            if !ACTIONS.contains(&e.action.as_str()) {
                e.action = String::new();
            }
            if e.kind == "button" && role != "vk03" {
                e.kind = "text".into();
            }
        }
        self
    }
    pub fn audio_demand(&self) -> Option<bool> {
        if self.elements.iter().any(|e| !e.hidden && e.kind == "bars") {
            return Some(true);
        }
        if self.elements.iter().any(|e| {
            !e.hidden && matches!(e.kind.as_str(), "cover" | "artist" | "track" | "lyrics")
        }) {
            return Some(false);
        }
        None
    }
    pub fn dynamic(&self, wp: &LiveWallpaperRenderer) -> bool {
        matches!(self.background.as_str(), "ambient" | "orbit" | "ocean")
            || self.elements.iter().any(|e| {
                !e.hidden && (e.kind == "bars" || e.kind == "image" && wp.animated(&e.image))
            })
    }
    pub fn hit(&self, nx: f32, ny: f32) -> Option<String> {
        let (x, y) = ((nx * 960.) as i32, (ny * 360.) as i32);
        self.elements
            .iter()
            .rev()
            .find(|e| {
                !e.hidden
                    && e.opacity > 0
                    && e.kind == "button"
                    && x >= e.x
                    && x < e.x + e.w
                    && y >= e.y
                    && y < e.y + e.h
                    && ACTIONS.contains(&e.action.as_str())
            })
            .map(|e| e.action.clone())
    }
    pub fn render(
        &self,
        role: &str,
        wp: &LiveWallpaperRenderer,
        t: &TelemetrySnapshot,
        a: &AudioSnapshot,
        timer: &super::flip_clock::PomodoroStatus,
        time: f32,
    ) -> RgbImage {
        let (w, h) = dimensions(role);
        let mut c = match self.background.as_str() {
            "solid" => Canvas::new(w, h, hex(&self.color).unwrap_or([8, 21, 36])),
            "ocean" | "orbit" => super::panorama::render_canvas(role, &self.background, time),
            _ => Canvas::from_rgb(&wp.render(
                role,
                &self.wallpaper,
                if self.background == "ambient" {
                    "ambient"
                } else {
                    "static"
                },
                false,
                None,
                None,
                time,
            )),
        };
        if self.shade > 0 {
            c.fill_rect(0., 0., w as f32, h as f32, rgba("#030813", self.shade));
        }
        let now = Local::now();
        for e in self.elements.iter().filter(|e| !e.hidden && e.opacity > 0) {
            let (x, y, w, h) = (e.x as f32, e.y as f32, e.w as f32, e.h as f32);
            let mut fg = rgba(&e.color, e.opacity);
            if e.alpha > 0 {
                c.fill_rounded_rect(
                    x,
                    y,
                    w,
                    h,
                    (e.radius as f32).min(w.min(h) * 0.5),
                    rgba(&e.bg, e.alpha),
                );
            }
            let kind = e.kind.as_str();
            let label = match kind {
                "calendar" => {
                    draw_month(&mut c, e, now.date_naive(), fg);
                    continue;
                }
                "focus_timer" => format!(
                    "{:02}:{:02}",
                    timer.remaining_sec / 60,
                    timer.remaining_sec % 60
                ),
                "focus_status" => {
                    if timer.finished {
                        "已完成 · 休息一下".into()
                    } else if timer.running {
                        format!("专注中 · {} 分钟", timer.work_minutes)
                    } else if timer.remaining_sec < timer.work_minutes * 60 {
                        "已暂停".into()
                    } else {
                        format!("专注计时 · {} 分钟", timer.work_minutes)
                    }
                }
                "disk_free" => t
                    .system_free_gib
                    .map(|g| format!("系统盘可用  {g:.1} GiB"))
                    .unwrap_or_else(|| "系统盘可用  —".into()),
                "uptime" => format!(
                    "已运行  {}时 {:02}分",
                    t.uptime_seconds / 3600,
                    t.uptime_seconds / 60 % 60
                ),
                "time" => now.format("%H:%M").to_string(),
                "seconds" => now.format("%H:%M:%S").to_string(),
                "date" => format!(
                    "{}   周{}",
                    now.format("%m 月 %d 日"),
                    ["一", "二", "三", "四", "五", "六", "日"]
                        [now.weekday().num_days_from_monday() as usize]
                ),
                "button" if e.action == "pomodoro:toggle" && e.text.is_empty() => {
                    if timer.running {
                        "暂停".into()
                    } else if timer.finished {
                        "再来一次".into()
                    } else if timer.remaining_sec < timer.work_minutes * 60 {
                        "继续".into()
                    } else {
                        "开始".into()
                    }
                }
                "text" | "button" => e.text.clone(),
                "cpu" => format!("CPU  {:.0}%", t.cpu_pct),
                "ram" => format!("RAM  {:.0}%", t.ram_pct),
                "gpu" => {
                    if t.gpu_available {
                        format!("GPU  {}%", t.gpu_util)
                    } else {
                        "GPU  —".into()
                    }
                }
                "temp" => {
                    if t.gpu_temp > 0 {
                        format!("GPU  {}°C", t.gpu_temp)
                    } else {
                        "GPU  —".into()
                    }
                }
                "cpu_temp" => t
                    .cpu_temp
                    .map(|v| format!("CPU  {v:.0}°C"))
                    .unwrap_or_else(|| "CPU  —".into()),
                "power" => {
                    if t.gpu_power > 0. {
                        format!("GPU  {:.0} W", t.gpu_power)
                    } else {
                        "GPU  — W".into()
                    }
                }
                "vram" => {
                    if t.gpu_mem_total > 0 {
                        format!("显存  {:.1} GB", t.gpu_mem_used as f32 / 1024.)
                    } else {
                        "显存  —".into()
                    }
                }
                "upload" => format!("↑  {}", speed(t.net_up_kbps)),
                "download" => format!("↓  {}", speed(t.net_down_kbps)),
                "track" => {
                    if a.public.title.is_empty() {
                        "未在播放".into()
                    } else {
                        a.public.title.chars().take(64).collect()
                    }
                }
                "lyrics" => {
                    if !a.public.has_lyrics {
                        "等待同步歌词".into()
                    } else {
                        a.public.lyrics[0].clone()
                    }
                }
                "artist" => {
                    if a.public.artist.is_empty() {
                        "—".into()
                    } else {
                        a.public.artist.chars().take(48).collect()
                    }
                }
                "box" | "line" => {
                    c.fill_rounded_rect(x, y, w, h, (e.radius as f32).min(h.min(w) * 0.5), fg);
                    continue;
                }
                "image" | "cover" => {
                    if kind == "image" {
                        if let Some(art) = wp.art(&e.image) {
                            art.draw(&mut c, e, time);
                        }
                        continue;
                    }
                    let img = a.thumbnail.clone();
                    if let Some(img) = img {
                        let pic = resize_cover(&img, e.w as u32, e.h as u32);
                        let k = fg[3] as u32;
                        let stride = c.width as usize;
                        let buf = c.pixmap.data_mut();
                        for (px, py, p) in pic.enumerate_pixels() {
                            let i = 4
                                * ((e.y as usize + py as usize) * stride
                                    + e.x as usize
                                    + px as usize);
                            for ch in 0..3 {
                                buf[i + ch] = ((buf[i + ch] as u32 * (255 - k) + p[ch] as u32 * k)
                                    / 255) as u8;
                            }
                        }
                    } else {
                        c.icon_music_note(
                            x + w * 0.5,
                            y + h * 0.5,
                            h.min(w) * 0.48,
                            [fg[0], fg[1], fg[2]],
                        );
                    }
                    continue;
                }
                "cpu_graph" | "gpu_graph" | "net_graph" => {
                    let data = match kind {
                        "cpu_graph" => &t.cpu_history,
                        "net_graph" => &t.net_history,
                        _ => &t.gpu_history,
                    };
                    let scale = if kind == "net_graph" {
                        data.iter().copied().fold(16.0_f32, f32::max)
                    } else {
                        100.
                    };
                    let pts: Vec<_> = data
                        .iter()
                        .enumerate()
                        .map(|(i, v)| {
                            (
                                x + 2.
                                    + (w - 4.) * i as f32
                                        / (data.len().saturating_sub(1).max(1) as f32),
                                y + 2. + (h - 4.) * (1. - v.clamp(0., scale) / scale),
                            )
                        })
                        .collect();
                    c.stroke_polyline(&pts, 2.5, fg);
                    continue;
                }
                "bars" => {
                    let n = a.public.bands.len().min((w / 4.) as usize);
                    for i in 0..n {
                        let step = w / n as f32;
                        let bh = (a.public.bands[i].clamp(0., 1.) * h).max(2.);
                        c.fill_rounded_rect(x + step * i as f32, y + h - bh, step - 2., bh, 1., fg);
                    }
                    continue;
                }
                "ring" | "cpu_ring" => {
                    let cpu = kind == "cpu_ring";
                    let v = if cpu { t.cpu_pct } else { t.gpu_temp as f32 };
                    let r = w.min(h) * 0.435;
                    let (cx, cy) = (x + w * 0.5, y + h * 0.5);
                    let thick = (r * 0.105).max(1.);
                    if !cpu && t.gpu_temp >= t.warn_temp {
                        fg = rgba("#ff8064", e.opacity);
                    }
                    c.stroke_arc(cx, cy, r, 135., 405., thick, [255, 255, 255, fg[3] / 5]);
                    if v > 0. {
                        c.stroke_arc(cx, cy, r, 135., 135. + 270. * (v / 100.).min(1.), thick, fg);
                    }
                    let value = if cpu {
                        format!("{v:.0}%")
                    } else if t.gpu_temp > 0 {
                        format!("{v:.0}°C")
                    } else {
                        "—".into()
                    };
                    c.draw_text_centered(
                        cx,
                        cy - r * 0.12,
                        &value,
                        (e.size as f32).min(r * 0.56),
                        FontKind::Tech,
                        fg,
                    );
                    c.draw_text_centered(
                        cx,
                        cy + r * 0.34,
                        if cpu { "CPU" } else { "GPU" },
                        r * 0.25,
                        FontKind::Tech,
                        [255, 255, 255, fg[3]],
                    );
                    continue;
                }
                _ => continue,
            };
            if label.is_empty() {
                continue;
            }
            let font = if !label.is_ascii() && label.chars().any(|v| v as u32 >= 0x3000) {
                FontKind::Cn
            } else {
                match e.font.as_str() {
                    "cn" => FontKind::Cn,
                    "mono" => FontKind::Mono,
                    _ => FontKind::Tech,
                }
            };
            let pad = if e.alpha > 0 { (w * 0.06).min(10.) } else { 1. };
            let max_w = (w - 2. * pad).max(1.);
            let (est, _) = c.measure_text(&label, 100., font);
            let size = (e.size as f32).min(h * 0.97).min(max_w * 98. / est.max(1.));
            let (tw, th) = c.measure_text(&label, size, font);
            let left = match e.align.as_str() {
                "left" => x + pad,
                "right" => x + w - tw - pad,
                _ => x + (w - tw) * 0.5,
            };
            let top = y + (h - th) * 0.5;
            c.draw_text(
                left + 1.,
                top + 1.,
                &label,
                size,
                font,
                [0, 0, 0, fg[3] / 2],
            );
            c.draw_text(left, top, &label, size, font, fg);
        }
        c.to_rgb()
    }
}

fn speed(k: f32) -> String {
    if k > 1024. {
        format!("{:.1} MB/s", k / 1024.)
    } else {
        format!("{k:.0} KB/s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounds_and_hit_order() {
        let mut base = Layout::initial("vk03");
        let mut button = Element {
            kind: "button".into(),
            x: 999,
            y: -30,
            w: 2048,
            h: 80,
            action: "media:next".into(),
            ..Default::default()
        };
        base.elements.push(button.clone());
        button.action = "media:prev".into();
        base.elements.push(button);
        let valid = base.normalize("vk03");
        assert_eq!(valid.hit(0.8, 0.1).as_deref(), Some("media:prev"));
        assert!(valid.hit(0.3, 0.8).is_none());
        assert!(valid.normalize("b360").hit(0.1, 0.1).is_none());
    }
    #[test]
    fn invalid_color_is_ignored() {
        assert!(hex("#你我").is_none());
        assert_eq!(hex("#ff8000"), Some([255, 128, 0]));
    }
}

// Monday-first calendar, using local dates just like the clock and date layers.
fn month_grid(date: chrono::NaiveDate) -> (u32, u32) {
    let first = date.with_day(1).unwrap();
    let days = (28..=31)
        .rev()
        .find(|&day| first.with_day(day).is_some())
        .unwrap();
    (first.weekday().num_days_from_monday(), days)
}
fn draw_month(c: &mut Canvas, e: &Element, date: chrono::NaiveDate, fg: [u8; 4]) {
    let (offset, days) = month_grid(date);
    let (x, y, w, h) = (e.x as f32, e.y as f32, e.w as f32, e.h as f32);
    let col = w / 7.4;
    let row = h / ((offset + days).div_ceil(7) as f32 + 2.7);
    let size = (e.size as f32).min(col * 0.78).min(row * 0.88);
    if size < 4. {
        return;
    }
    let cx = |i: u32| x + col * (i as f32 + 0.7);
    let mut muted = fg;
    muted[3] = (fg[3] as f32 * 0.67) as u8;
    c.draw_text_centered(
        x + w * 0.5,
        y + row * 0.84,
        &format!("{} 年  {} 月", date.year(), date.month()),
        size * 1.06,
        FontKind::Cn,
        fg,
    );
    for (i, day) in ["一", "二", "三", "四", "五", "六", "日"]
        .iter()
        .enumerate()
    {
        c.draw_text_centered(
            cx(i as u32),
            y + row * 2.05,
            day,
            size * 0.78,
            FontKind::Cn,
            muted,
        );
    }
    let ink = if fg[0] as u32 * 3 + fg[1] as u32 * 6 + (fg[2] as u32) > 1400 {
        [13, 26, 41, fg[3]]
    } else {
        [255, 255, 255, fg[3]]
    };
    for day in 1..=days {
        let n = offset + day - 1;
        let px = cx(n % 7);
        let py = y + row * (3.0 + (n / 7) as f32);
        let color = if day == date.day() {
            c.fill_circle(px, py, col.min(row) * 0.5, fg);
            ink
        } else {
            fg
        };
        c.draw_text_centered(px, py, &day.to_string(), size * 0.91, FontKind::Mono, color);
    }
}
#[test]
fn month_boundaries() {
    use chrono::NaiveDate as Date;
    assert_eq!(
        month_grid(Date::from_ymd_opt(2024, 2, 29).unwrap()),
        (3, 29)
    );
    assert_eq!(month_grid(Date::from_ymd_opt(2026, 3, 1).unwrap()), (6, 31));
    assert_eq!(month_grid(Date::from_ymd_opt(2027, 2, 1).unwrap()), (0, 28));
}
