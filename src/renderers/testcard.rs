//! Orientation, color bar, and live animation calibration test cards for VK03 & B360.

use std::f32::consts::PI;

use chrono::Local;
use image::RgbImage;

use super::canvas::{Canvas, FontKind};

pub fn render_vk03_testcard(t: f32, fps: f32, sn: &str) -> RgbImage {
    let (w, h) = (960u32, 360u32);
    let mut c = Canvas::new(w, h, [8, 12, 20]);

    for gx in (0..w).step_by(40) {
        c.stroke_line(gx as f32, 0.0, gx as f32, h as f32, 1.0, [15, 24, 38, 255]);
    }
    for gy in (0..h).step_by(40) {
        c.stroke_line(0.0, gy as f32, w as f32, gy as f32, 1.0, [15, 24, 38, 255]);
    }

    c.stroke_rect(2.0, 2.0, 956.0, 356.0, 3.0, [0, 220, 255, 255]);
    let sweep_x = (t * 320.0) % 960.0;
    c.stroke_line(
        sweep_x,
        2.5,
        (sweep_x + 120.0).min(957.0),
        2.5,
        4.0,
        [255, 60, 180, 255],
    );
    c.stroke_line(
        960.0 - sweep_x,
        357.5,
        (960.0 - sweep_x - 120.0).max(3.0),
        357.5,
        4.0,
        [56, 239, 125, 255],
    );

    // Orientation arrows
    c.icon_arrow(432.0, 17.0, 10.0, "up", [255, 90, 90]);
    c.draw_text(444.0, 8.0, "上 TOP", 15.0, FontKind::Cn, [255, 90, 90, 255]);
    c.icon_arrow(508.0, 17.0, 10.0, "up", [255, 90, 90]);
    c.icon_arrow(420.0, 342.0, 10.0, "down", [80, 255, 130]);
    c.draw_text(
        434.0,
        333.0,
        "下 BOTTOM",
        15.0,
        FontKind::Cn,
        [80, 255, 130, 255],
    );
    c.icon_arrow(528.0, 342.0, 10.0, "down", [80, 255, 130]);
    c.icon_arrow(16.0, 180.0, 10.0, "left", [80, 180, 255]);
    c.draw_text(26.0, 170.0, "左", 15.0, FontKind::Cn, [80, 180, 255, 255]);
    c.draw_text(914.0, 170.0, "右", 15.0, FontKind::Cn, [255, 190, 60, 255]);
    c.icon_arrow(942.0, 180.0, 10.0, "right", [255, 190, 60]);

    c.draw_text(
        64.0,
        36.0,
        "VALKYRIE DUAL STUDIO · RUST",
        32.0,
        FontKind::Tech,
        [248, 250, 252, 255],
    );
    c.draw_text(
        64.0,
        78.0,
        "VK03 机箱触控屏 · 960×360 @ VIC 160 · 原生引擎点亮测试",
        19.0,
        FontKind::Cn,
        [0, 230, 255, 255],
    );

    let now_str = Local::now().format("%H:%M:%S").to_string();
    c.fill_rounded_rect(660.0, 36.0, 245.0, 78.0, 10.0, [14, 24, 42, 255]);
    c.stroke_rounded_rect(660.0, 36.0, 245.0, 78.0, 10.0, 2.0, [0, 200, 255, 255]);
    c.draw_text(
        682.0,
        44.0,
        &now_str,
        40.0,
        FontKind::Tech,
        [255, 255, 255, 255],
    );
    let fps_txt = if fps > 0.0 {
        format!("LIVE {fps:.1} FPS")
    } else {
        "USB BULK ACTIVE".into()
    };
    c.draw_text(
        684.0,
        90.0,
        &fps_txt,
        15.0,
        FontKind::Tech,
        [56, 239, 125, 255],
    );

    // Animated sine waves
    c.fill_rounded_rect(64.0, 126.0, 496.0, 188.0, 12.0, [11, 18, 30, 255]);
    c.stroke_rounded_rect(64.0, 126.0, 496.0, 188.0, 12.0, 2.0, [35, 55, 85, 255]);
    let mut pts1 = Vec::new();
    let mut pts2 = Vec::new();
    for x in (80..544).step_by(6) {
        let nx = (x - 80) as f32 / 464.0;
        let env = (nx * PI).sin();
        pts1.push((x as f32, 220.0 + (nx * 10.0 + t * 5.0).sin() * 48.0 * env));
        pts2.push((x as f32, 220.0 + (nx * 14.0 - t * 6.5).cos() * 34.0 * env));
    }
    c.stroke_polyline(&pts1, 4.0, [0, 230, 255, 255]);
    c.stroke_polyline(&pts2, 3.0, [255, 70, 175, 255]);
    c.draw_text(
        82.0,
        138.0,
        "双屏同步引擎 · 实时波形渲染",
        17.0,
        FontKind::Cn,
        [160, 205, 230, 255],
    );

    // Color bars + hardware SN
    c.fill_rounded_rect(580.0, 126.0, 325.0, 188.0, 12.0, [11, 18, 30, 255]);
    c.stroke_rounded_rect(580.0, 126.0, 325.0, 188.0, 12.0, 2.0, [35, 55, 85, 255]);
    c.draw_text(
        598.0,
        138.0,
        "色彩校准 & 硬件信息",
        17.0,
        FontKind::Cn,
        [160, 205, 230, 255],
    );
    let bars = [
        [240, 55, 55, 255],
        [50, 220, 90, 255],
        [55, 130, 255, 255],
        [0, 235, 240, 255],
        [235, 65, 210, 255],
        [250, 220, 45, 255],
        [250, 250, 250, 255],
    ];
    for (i, col) in bars.iter().enumerate() {
        c.fill_rect(598.0 + i as f32 * 42.0, 172.0, 40.0, 63.0, *col);
    }
    let sn_show = if sn.is_empty() { "MS9132 VK03" } else { sn };
    let sn_short: String = sn_show.chars().take(22).collect();
    c.draw_text(
        598.0,
        250.0,
        &format!("SN: {sn_short}"),
        15.0,
        FontKind::Mono,
        [180, 195, 215, 255],
    );
    c.draw_text(
        598.0,
        276.0,
        "TOUCH: VID_374A:PID_A401",
        15.0,
        FontKind::Mono,
        [56, 239, 125, 255],
    );

    c.to_rgb()
}

pub fn render_b360_testcard(t: f32, fps: f32) -> RgbImage {
    let mut c = Canvas::new(320, 240, [9, 12, 22]);
    c.stroke_rect(2.0, 2.0, 316.0, 236.0, 3.0, [255, 70, 175, 255]);

    let (cx, cy, r) = (160.0f32, 124.0f32, 66.0f32);
    c.stroke_circle(cx, cy, r, 2.0, [30, 50, 80, 255]);
    let ang = (t * 140.0) % 360.0;
    c.stroke_arc(cx, cy, r, ang, ang + 110.0, 6.0, [0, 235, 255, 255]);
    c.stroke_arc(
        cx,
        cy,
        r - 10.0,
        -ang * 1.3,
        -ang * 1.3 + 90.0,
        4.0,
        [255, 70, 175, 255],
    );

    c.draw_text(
        12.0,
        8.0,
        "B360 · 320×240",
        18.0,
        FontKind::Tech,
        [0, 235, 255, 255],
    );
    c.icon_arrow(254.0, 17.0, 10.0, "up", [255, 95, 95]);
    c.draw_text(266.0, 9.0, "TOP", 16.0, FontKind::Tech, [255, 95, 95, 255]);

    let dt = Local::now();
    c.draw_text_centered(
        cx,
        cy - 10.0,
        &dt.format("%H:%M").to_string(),
        34.0,
        FontKind::Tech,
        [255, 255, 255, 255],
    );
    c.draw_text_centered(
        cx,
        cy + 24.0,
        &dt.format(":%S").to_string(),
        22.0,
        FontKind::Tech,
        [56, 239, 125, 255],
    );

    let bars = [
        [240, 55, 55, 255],
        [50, 220, 90, 255],
        [55, 130, 255, 255],
        [0, 235, 240, 255],
        [250, 220, 45, 255],
    ];
    for (i, col) in bars.iter().enumerate() {
        c.fill_rect(14.0 + i as f32 * 22.0, 208.0, 18.0, 18.0, *col);
    }

    let fps_txt = if fps > 0.0 {
        format!("{fps:.1} FPS")
    } else {
        "VIC 148 OK".into()
    };
    c.draw_text(
        152.0,
        206.0,
        &fps_txt,
        18.0,
        FontKind::Tech,
        [220, 235, 250, 255],
    );
    c.to_rgb()
}
