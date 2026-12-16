//! Dedicated 320x240 cold-plate display. All readings come from the existing sampler.
use super::canvas::{
    Canvas,
    FontKind::{Cn, Tech},
};
use crate::sources::telemetry::TelemetrySnapshot as Data;
use chrono::Local;
use image::{imageops, RgbImage};
use std::sync::OnceLock;

#[path = "b360_art.rs"]
mod prints;
pub const PRINTS: &[(&str, &str, &str)] = &[
    ("b360_print_cape", "白塔岬", "none"),
    ("b360_print_snow", "雪夜归灯", "none"),
    ("b360_print_train", "过江末班车", "none"),
    ("b360_print_sail", "风过群岛", "none"),
];
pub const ART: &[(&str, &str, &str)] = &[
    ("b360_neon", "夜行霓虹", "drizzle"),
    ("b360_cat", "窗边小憩", "drizzle"),
    ("b360_polar", "极光木屋", "snow"),
    ("b360_moon", "环星旅人", "stars"),
    ("b360_gate", "青岚瀑布", "mist"),
    ("b360_train", "落日列车", "mist"),
    ("b360_jelly", "蓝海微光", "stars"),
    ("b360_peak", "春樱雪峰", "snow"),
    ("b360_mech", "琥珀机甲", "mist"),
];
pub const METERS: &[(&str, &str, &str)] = &[
    ("b360_m_overview", "双环总览", "CPU · 内存 · 核显温度"),
    ("b360_m_thermal", "冰蓝温控", "核显温度 · 负载 · 显存"),
    ("b360_m_cpu", "琥珀脉冲", "CPU 占用 · 趋势 · 频率"),
    ("b360_m_net", "流量波形", "实时上下行 · 下载趋势"),
    ("b360_m_memory", "薄荷存储", "内存 · 系统盘剩余空间"),
    ("b360_m_flight", "黑匣子", "处理器 · 显卡 · 水泵 · 风扇"),
    ("b360_m_polar", "极光时刻", "时间 · CPU · 内存"),
    ("b360_m_drive", "夜驰仪表", "时钟 · CPU · 核显温度"),
];
pub fn meter(id: &str) -> bool {
    METERS.iter().any(|x| x.0 == id)
}
pub fn owns(id: &str) -> bool {
    meter(id) || ART.iter().chain(PRINTS).any(|x| x.0 == id)
}

// Resolve the atlas once. The larger tiles also serve the wallpaper motion renderer.
pub fn tile(id: &str) -> Option<&'static RgbImage> {
    if let Some(index) = PRINTS.iter().position(|x| x.0 == id) {
        static GALLERY: OnceLock<Vec<RgbImage>> = OnceLock::new();
        return GALLERY
            .get_or_init(|| PRINTS.iter().map(|entry| prints::paint(entry.0)).collect())
            .get(index);
    }
    let index = ART.iter().position(|x| x.0 == id)?;
    static ATLAS: OnceLock<Vec<RgbImage>> = OnceLock::new();
    ATLAS
        .get_or_init(|| {
            let src = image::load_from_memory(include_bytes!("../../wallpapers/b360-atlas.png"))
                .expect("bundled B360 texture")
                .to_rgb8();
            let (w, h) = src.dimensions();
            let xs = [0, w / 3, w * 2 / 3, w];
            let ys = [0, h / 3, h * 2 / 3, h];
            (0..9)
                .map(|i| {
                    let (x, y) = (i % 3, i / 3);
                    let cut = imageops::crop_imm(
                        &src,
                        xs[x] + 6,
                        ys[y] + 6,
                        xs[x + 1] - xs[x] - 12,
                        ys[y + 1] - ys[y] - 12,
                    );
                    crate::sources::media_player::resize_cover(&cut.to_image(), 360, 270)
                })
                .collect()
        })
        .get(index)
}

type Ink = [u8; 4];
const PAPER: Ink = [244, 242, 231, 255];
const LOW: Ink = [177, 196, 211, 255];
const RULE: Ink = [76, 97, 118, 255];
const BLUE: Ink = [143, 203, 235, 255];
const AMBER: Ink = [255, 174, 90, 255];
const HOT: Ink = [255, 120, 92, 255];
const INK: Ink = [24, 43, 59, 255];

fn label(c: &mut Canvas, x: f32, y: f32, s: &str, size: f32, color: Ink) {
    c.draw_text(x, y, s, size, Cn, color);
}

fn right(c: &mut Canvas, x: f32, y: f32, s: &str, size: f32, color: Ink) {
    let font = if s.chars().any(|ch| ch as u32 > 1000) {
        Cn
    } else {
        Tech
    };
    let w = c.measure_text(s, size, font).0;
    c.draw_text(x - w, y, s, size, font, color);
}

fn header(c: &mut Canvas, title: &str, time: &str) {
    label(c, 16., 8., title, 22., PAPER);
    right(c, 304., 7., time, 25., LOW);
    c.fill_rect(16., 39., 288., 1., RULE);
}

fn tick(
    c: &mut Canvas,
    origin: (f32, f32),
    degrees: f32,
    radii: (f32, f32),
    width: f32,
    color: Ink,
) {
    let (dy, dx) = degrees.to_radians().sin_cos();
    let (x, y) = origin;
    c.stroke_line(
        x + dx * radii.0,
        y + dy * radii.0,
        x + dx * radii.1,
        y + dy * radii.1,
        width,
        color,
    );
}

fn gauge(c: &mut Canvas, x: f32, title: &str, pct: Option<f32>) {
    let y = 116.;
    let end = pct.map(|v| 135. + 2.7 * v.clamp(0., 100.));
    c.stroke_arc(x, y, 54., 135., 405., 5., RULE);
    if let Some(angle) = end {
        c.stroke_arc(x, y, 54., 135., angle, 5., PAPER);
        tick(c, (x, y), angle, (48., 69.), 3.5, AMBER);
    }
    for i in 0..=40 {
        let a = 135. + i as f32 * 6.75;
        let major = i % 4 == 0;
        let color = if end.is_some_and(|v| (v - a).abs() < 3.) {
            AMBER
        } else if major {
            PAPER
        } else {
            LOW
        };
        tick(
            c,
            (x, y),
            a,
            (60., if major { 67. } else { 63. }),
            if major { 2. } else { 1. },
            color,
        );
    }
    let value = pct
        .map(|v| format!("{v:.0}"))
        .unwrap_or_else(|| "--".into());
    let size = if value.len() == 3 { 43. } else { 60. };
    let unit = if pct.is_some() { "%" } else { "" };
    let width = c.measure_text(&value, size, Tech).0;
    let left = x - (width + c.measure_text(unit, 25., Tech).0 + 2.) / 2.;
    c.draw_text(left, y + 18. - size * 0.8, &value, size, Tech, PAPER);
    c.draw_text(left + width + 2., y - 2., unit, 25., Tech, LOW);
    c.draw_text_centered(x, 160., title, 22., Cn, PAPER);
}

fn chart(c: &mut Canvas, samples: &[f32], max: f32, color: Ink) {
    let top = 123.;
    let h = 60.;
    for i in 0..=2 {
        c.fill_rect(16., top + h * i as f32 / 2., 288., 1., RULE);
    }
    let mut path = Vec::with_capacity(samples.len());
    for (i, v) in samples.iter().enumerate() {
        let x = 303. - (samples.len() - 1 - i) as f32 * 287. / 59.;
        path.push((x, top + h * (1. - (v / max.max(1.)).clamp(0., 1.))));
    }
    if path.len() > 1 {
        c.stroke_polyline(&path, 2.5, color);
    }
    if let Some(&(x, y)) = path.last() {
        c.fill_circle(x, y, 3.5, color);
    }
}

fn recent(history: &[f32], count: usize) -> &[f32] {
    &history[history.len().saturating_sub(count.min(60))..]
}

fn speed(v: f32) -> (String, &'static str) {
    // Promote before rounding would display 1024.0 MiB/s or 1024 KiB/s.
    if v >= 1024. * (1024. - 0.05) {
        (format!("{:.2}", v / 1048576.), "GiB/s")
    } else if v >= 1023.5 {
        (format!("{:.1}", v / 1024.), "MiB/s")
    } else {
        (format!("{v:.0}"), "KiB/s")
    }
}
fn cpu_temp(t: &Data) -> String {
    t.cpu_temp
        .filter(|x| x.is_finite() && *x > 0.)
        .map(|x| format!("{x:.0}°C"))
        .unwrap_or_else(|| "--".into())
}
fn gpu_temp(t: &Data) -> String {
    if t.gpu_available && t.gpu_temp > 0 {
        format!("{}°C", t.gpu_temp)
    } else {
        "--".into()
    }
}
fn gpu_use(t: &Data) -> String {
    if t.gpu_available {
        format!("{}%", t.gpu_util)
    } else {
        "--".into()
    }
}
fn rpm(v: Option<f32>) -> String {
    v.filter(|x| x.is_finite() && *x >= 0.)
        .map(|x| format!("{x:.0}"))
        .unwrap_or_else(|| "--".into())
}
fn ghz(t: &Data) -> String {
    if t.cpu_freq_ghz > 0. {
        format!("{:.2} GHz", t.cpu_freq_ghz)
    } else {
        "--".into()
    }
}

pub fn render(id: &str, t: &Data) -> RgbImage {
    let now = Local::now();
    let time = now.format("%H:%M:%S").to_string();
    let mut c = Canvas::new(320, 240, [26, 44, 63]);
    let cpu = (t.samples > 0).then_some(t.cpu_pct);
    let ram = (t.ram_total_gb > 0.).then_some(t.ram_pct);
    let percent = |v: Option<f32>| v.map(|n| format!("{n:.0}%")).unwrap_or_else(|| "--".into());
    let temp = gpu_temp(t);
    let heat = if t.gpu_available && t.gpu_temp >= t.warn_temp {
        HOT
    } else {
        PAPER
    };
    match id {
        "b360_m_overview" => {
            header(&mut c, "运行概况", &time);
            gauge(&mut c, 84., "CPU", cpu);
            gauge(&mut c, 236., "内存", ram);
            c.fill_rect(16., 184., 288., 1., RULE);
            label(&mut c, 16., 199., "核显温度", 18., LOW);
            right(&mut c, 148., 195., &temp, 27., heat);
            c.fill_rect(159., 197., 1., 26., RULE);
            label(&mut c, 169., 198., "CPU", 18., LOW);
            right(&mut c, 304., 195., &ghz(t), 24., PAPER);
        }
        "b360_m_thermal" => {
            header(&mut c, "核显温度", &time);
            for i in 0..=60 {
                let a = 162. + 3.6 * i as f32;
                let active = temp != "--" && i * 2 <= t.gpu_temp;
                let col = if !active {
                    RULE
                } else if i * 2 >= t.warn_temp {
                    HOT
                } else {
                    BLUE
                };
                tick(
                    &mut c,
                    (160., 149.),
                    a,
                    (if i % 5 == 0 { 84. } else { 91. }, 100.),
                    3.,
                    col,
                );
            }
            tick(
                &mut c,
                (160., 149.),
                162. + 1.8 * t.warn_temp as f32,
                (80., 104.),
                2.5,
                AMBER,
            );
            let size = if temp.len() > "99°C".len() { 54. } else { 65. };
            c.draw_text_centered(160., 118., &temp, size, Tech, heat);
            c.draw_text_centered(
                160.,
                162.,
                &format!("预警  {}°C", t.warn_temp),
                19.,
                Cn,
                AMBER,
            );
            c.fill_rect(16., 188., 288., 1., RULE);
            label(&mut c, 16., 201., "负载", 18., LOW);
            right(&mut c, 103., 197., &gpu_use(t), 26., PAPER);
            let mem = if t.gpu_available && t.gpu_mem_total > 0 {
                format!("{}/{} MiB", t.gpu_mem_used, t.gpu_mem_total)
            } else {
                "--".into()
            };
            label(&mut c, 122., 201., "显存", 18., LOW);
            let size = if c.measure_text(&mem, 21., Tech).0 > 144. {
                17.
            } else {
                21.
            };
            right(&mut c, 304., 210. - size / 2., &mem, size, PAPER);
        }
        "b360_m_cpu" => {
            header(&mut c, "CPU 占用", &time);
            c.draw_text(13., 39., &percent(cpu), 76., Tech, AMBER);
            right(&mut c, 304., 51., &ghz(t), 28., PAPER);
            right(
                &mut c,
                304.,
                84.,
                &format!("{} 个逻辑处理器", t.cpu_cores),
                18.,
                LOW,
            );
            chart(&mut c, recent(&t.cpu_history, t.samples), 100., AMBER);
            label(&mut c, 16., 200., "CPU 温度", 20., LOW);
            right(&mut c, 304., 194., &cpu_temp(t), 31., PAPER);
        }
        "b360_m_net" => {
            header(&mut c, "网络速率", &time);
            for (x, v, tag, col) in [
                (16., t.net_down_kbps, "下载", BLUE),
                (171., t.net_up_kbps, "上传", PAPER),
            ] {
                let (num, unit) = speed(v);
                label(&mut c, x, 47., tag, 20., col);
                right(&mut c, x + 129., 49., unit, 19., LOW);
                c.draw_text(
                    x - 1.,
                    66.,
                    if t.samples > 0 { &num } else { "--" },
                    46.,
                    Tech,
                    col,
                );
            }
            let data = recent(&t.net_history, t.samples);
            let peak = data.iter().copied().fold(0., f32::max);
            chart(&mut c, data, peak, BLUE);
            let (p, u) = speed(peak);
            let value = if data.is_empty() {
                "--".into()
            } else {
                format!("{p} {u}")
            };
            label(&mut c, 16., 199., "下载峰值", 20., LOW);
            right(&mut c, 304., 195., &value, 29., BLUE);
        }
        "b360_m_memory" => {
            let sage = [224, 235, 221, 255];
            let pine = [37, 96, 84, 255];
            c.fill_rect(0., 0., 320., 240., sage);
            label(&mut c, 16., 8., "内存占用", 22., INK);
            right(&mut c, 304., 7., &time, 25., INK);
            c.fill_rect(16., 39., 288., 1., pine);
            c.draw_text(12., 43., &percent(ram), 77., Tech, INK);
            if ram.is_some() {
                right(
                    &mut c,
                    304.,
                    53.,
                    &format!("{:.1} GiB", t.ram_used_gb),
                    28.,
                    INK,
                );
                right(
                    &mut c,
                    304.,
                    85.,
                    &format!("共 {:.1} GiB", t.ram_total_gb),
                    19.,
                    pine,
                );
            }
            c.fill_rect(16., 126., 288., 26., [186, 205, 190, 255]);
            c.fill_rect(
                16.,
                126.,
                2.88 * ram.unwrap_or_default().clamp(0., 100.),
                26.,
                pine,
            );
            for i in 1..40 {
                c.fill_rect(16. + 7.2 * i as f32, 126., 1., 26., sage);
            }
            for i in 0..=4 {
                let x = 16. + 72. * i as f32;
                c.fill_rect(x, 155., 1., 5., pine);
                c.draw_text_centered(x, 171., &(i * 25).to_string(), 16., Tech, pine);
            }
            c.fill_rect(0., 189., 320., 51., INK);
            label(&mut c, 16., 202., "系统盘可用", 20., sage);
            let space = t
                .system_free_gib
                .map(|n| format!("{n:.1} GiB"))
                .unwrap_or_else(|| "--".into());
            right(&mut c, 304., 197., &space, 29., PAPER);
        }
        "b360_m_flight" => {
            header(&mut c, "传感器", &time);
            for (i, (name, value, color)) in [
                ("CPU 占用", percent(cpu), PAPER),
                ("内存占用", percent(ram), PAPER),
                (
                    "CPU 温度",
                    cpu_temp(t),
                    if t.cpu_temp.is_some_and(|v| v >= t.warn_temp as f32) {
                        HOT
                    } else {
                        PAPER
                    },
                ),
                ("核显温度", temp, heat),
                ("水泵转速  RPM", rpm(t.extra.pump_rpm), PAPER),
                ("风扇转速  RPM", rpm(t.extra.cpu_fan), PAPER),
            ]
            .into_iter()
            .enumerate()
            {
                let y = 45. + 31. * i as f32;
                label(&mut c, 16., y, name, 20., LOW);
                right(
                    &mut c,
                    304.,
                    y - 3.,
                    &value,
                    26.,
                    if value == "--" { LOW } else { color },
                );
                if i == 1 || i == 3 {
                    c.fill_rect(16., y + 25., 288., 1., RULE);
                }
            }
        }
        "b360_m_polar" | "b360_m_drive" => {
            let night = id == "b360_m_drive";
            let pic = tile(if night {
                "b360_print_train"
            } else {
                "b360_print_snow"
            })
            .unwrap();
            c.blit_rgb(pic, -20, if night { -15 } else { 0 });
            if night {
                c.fill_rect(0., 0., 320., 60., [13, 30, 45, 195]);
            }
            c.draw_text(13., 0., &now.format("%H:%M").to_string(), 60., Tech, PAPER);
            right(
                &mut c,
                304.,
                13.,
                &now.format("%m / %d").to_string(),
                26.,
                PAPER,
            );
            c.fill_rect(0., 188., 320., 52., INK);
            label(&mut c, 16., 203., "CPU", 20., LOW);
            right(&mut c, 140., 196., &percent(cpu), 32., PAPER);
            c.fill_rect(159., 201., 1., 26., RULE);
            label(
                &mut c,
                178.,
                203.,
                if night { "核显" } else { "内存" },
                20.,
                LOW,
            );
            let value = if night { temp } else { percent(ram) };
            right(
                &mut c,
                304.,
                196.,
                &value,
                32.,
                if night { heat } else { PAPER },
            );
        }
        _ => {}
    }
    c.to_rgb()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::telemetry::TelemetryProvider;

    #[test]
    fn gauge_range_and_history_warmup() {
        let mut t = TelemetryProvider::new(60).snapshot();
        assert!(recent(&t.net_history, 0).is_empty());
        assert_eq!(recent(&[0., 0., 8., 10.], 2), &[8., 10.]);
        assert_eq!(recent(&[1.; 80], 80).len(), 60);
        t.gpu_available = false;
        t.gpu_temp = 50;
        assert_eq!(gpu_temp(&t), "--");
        t.samples = 1;
        t.ram_total_gb = 32.;
        t.cpu_pct = 0.;
        t.ram_pct = 100.;
        let frame = render("b360_m_overview", &t);
        for (x, y) in [(41, 159), (279, 159)] {
            assert_eq!(frame.get_pixel(x, y).0, AMBER[..3]);
        }
        t.gpu_available = true;
        t.gpu_temp = 105;
        t.gpu_mem_used = 15321;
        t.gpu_mem_total = 16384;
        t.cpu_pct = 100.;
        t.cpu_freq_ghz = 5.32;
        t.net_down_kbps = 1048575.;
        assert_eq!(speed(t.net_down_kbps), ("1.00".into(), "GiB/s"));
        *t.net_history.last_mut().unwrap() = t.net_down_kbps;
        *t.cpu_history.last_mut().unwrap() = t.cpu_pct;
        t.ram_used_gb = t.ram_total_gb;
        if let Some(dir) = std::env::var_os("B360_PREVIEW_DIR") {
            for &(id, _, _) in METERS {
                render(id, &t)
                    .save(std::path::Path::new(&dir).join(format!("{id}.png")))
                    .unwrap();
            }
        }
    }
}
