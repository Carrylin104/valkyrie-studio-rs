//! Translucent glass cyber HUD overlays drawn over Wallpaper, Video, or Mirror frames.

use chrono::Local;
use image::RgbImage;

use super::canvas::{Canvas, FontKind};
use crate::sources::telemetry::TelemetrySnapshot;

pub fn apply_hud_overlay(img: &RgbImage, role: &str, tel: &TelemetrySnapshot) -> RgbImage {
    let mut c = Canvas::from_rgb(img);
    draw_hud_on_canvas(&mut c, role, tel);
    c.to_rgb()
}

pub fn draw_hud_on_canvas(c: &mut Canvas, role: &str, tel: &TelemetrySnapshot) {
    let now_str = Local::now().format("%H:%M").to_string();
    let cpu = tel.cpu_pct.round() as i32;
    let gpu_t = tel.gpu_temp;
    let temperature = if gpu_t > 0 {
        format!("{gpu_t}°C")
    } else {
        "—".into()
    };

    if role == "vk03" {
        c.fill_rounded_rect(666.0, 12.0, 282.0, 40.0, 10.0, [8, 13, 24, 182]);
        c.stroke_rounded_rect(666.0, 12.0, 282.0, 40.0, 10.0, 1.8, [56, 189, 248, 175]);
        c.draw_text(
            682.0,
            19.0,
            &now_str,
            24.0,
            FontKind::Tech,
            [255, 255, 255, 248],
        );
        c.draw_text(
            754.0,
            22.0,
            &format!("CPU {cpu}%"),
            18.0,
            FontKind::Tech,
            [56, 189, 248, 248],
        );
        let temp_col = if gpu_t < tel.warn_temp - 12 {
            [56, 239, 125, 248]
        } else if gpu_t < tel.warn_temp {
            [255, 195, 50, 248]
        } else {
            [255, 75, 95, 248]
        };
        c.draw_text(
            848.0,
            22.0,
            &format!("GPU {temperature}"),
            18.0,
            FontKind::Tech,
            temp_col,
        );
    } else {
        c.fill_rounded_rect(176.0, 202.0, 136.0, 30.0, 8.0, [8, 13, 24, 186]);
        c.stroke_rounded_rect(176.0, 202.0, 136.0, 30.0, 8.0, 1.2, [56, 189, 248, 160]);
        c.draw_text(
            188.0,
            208.0,
            &format!("{now_str}  {temperature}"),
            18.0,
            FontKind::Tech,
            [240, 248, 255, 248],
        );
    }
}
