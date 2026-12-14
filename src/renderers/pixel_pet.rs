//! Hardware-temperature-linked Pixel Cyber Cat Pet (`VK-喵`) across VK03 & B360.

use std::sync::Mutex;

use chrono::Local;
use image::RgbImage;
use rand::Rng;

use super::canvas::{Canvas, FontKind};
use crate::sources::telemetry::TelemetrySnapshot;

struct PetState {
    pet_x: f32,
    target_x: f32,
    facing: f32,
    jump_v: f32,
    pet_y_off: f32,
    last_t: f32,
    merit_count: u32,
    hearts: Vec<(f32, f32, f32)>, // (x, y, born_t)
    laser: Option<(f32, f32, f32)>,
    mood: &'static str,
}

pub struct PixelPetRenderer {
    st: Mutex<PetState>,
}

impl PixelPetRenderer {
    pub fn new() -> Self {
        Self {
            st: Mutex::new(PetState {
                pet_x: 420.0,
                target_x: 640.0,
                facing: 1.0,
                jump_v: 0.0,
                pet_y_off: 0.0,
                last_t: 0.0,
                merit_count: 0,
                hearts: Vec::new(),
                laser: None,
                mood: "happy",
            }),
        }
    }

    pub fn merit_count(&self) -> u32 {
        self.st.lock().unwrap().merit_count
    }

    pub fn on_touch_vk03(&self, nx: f32, ny: f32, now: f32) -> String {
        let px = nx * 960.0;
        let py = ny * 360.0;
        let mut s = self.st.lock().unwrap();
        let mut rng = rand::thread_rng();
        if (px - s.pet_x).abs() < 95.0 && (140.0..=330.0).contains(&py) {
            s.jump_v = -290.0;
            s.merit_count += 1;
            let cx = s.pet_x;
            for _ in 0..4 {
                s.hearts.push((
                    cx + rng.gen_range(-45.0..45.0),
                    155.0 + rng.gen_range(-18.0..12.0),
                    now,
                ));
            }
            "pet:pat".into()
        } else {
            s.target_x = px.clamp(90.0, 870.0);
            s.laser = Some((px, py.clamp(160.0, 305.0), now + 2.5));
            "pet:laser".into()
        }
    }

    fn update(s: &mut PetState, tel: &TelemetrySnapshot, now: f32) {
        let dt = if s.last_t > 0.0 {
            (now - s.last_t).clamp(0.0, 0.1)
        } else {
            0.04
        };
        s.last_t = now;

        let laser_active = s.laser.map(|l| now < l.2).unwrap_or(false);
        s.mood = if tel.gpu_temp >= tel.warn_temp || tel.cpu_pct >= 82.0 {
            "hot"
        } else if tel.cpu_pct >= 42.0 || tel.gpu_temp >= tel.warn_temp - 14 {
            "gaming"
        } else if tel.cpu_pct < 12.0 && (now % 24.0) > 15.0 && !laser_active {
            "sleepy"
        } else {
            "happy"
        };

        let speed = if s.mood == "sleepy" {
            0.0
        } else if laser_active {
            190.0
        } else if s.mood == "hot" {
            130.0
        } else {
            72.0
        };

        let dx = s.target_x - s.pet_x;
        if dx.abs() > 10.0 {
            s.facing = if dx > 0.0 { 1.0 } else { -1.0 };
            s.pet_x += s.facing * dx.abs().min(speed * dt);
        } else if rand::thread_rng().gen_range(0.0..1.0) < 0.015 {
            s.target_x = rand::thread_rng().gen_range(110.0..850.0);
        }

        if s.pet_y_off < 0.0 || s.jump_v < 0.0 {
            s.pet_y_off += s.jump_v * dt;
            s.jump_v += 920.0 * dt;
            if s.pet_y_off >= 0.0 {
                s.pet_y_off = 0.0;
                s.jump_v = 0.0;
            }
        }

        s.hearts.retain(|h| now - h.2 < 1.3);
        for h in &mut s.hearts {
            h.1 -= 52.0 * dt;
        }
    }

    fn draw_pixel_cat(
        c: &mut Canvas,
        s: &PetState,
        cx: f32,
        ground_y: f32,
        scale: f32,
        now: f32,
        close_up: bool,
    ) {
        let bob = if s.mood != "sleepy" {
            ((now * if s.mood == "hot" { 9.0 } else { 5.0 }).sin().abs() * scale).floor()
        } else {
            0.0
        };
        let y0 = ground_y - 10.0 * scale - bob + if close_up { 0.0 } else { s.pet_y_off };
        let body = [242, 246, 255, 255];
        let shade = [190, 210, 235, 255];
        let ear_in = [255, 115, 180, 255];
        let collar = if s.mood != "hot" {
            [0, 225, 255, 255]
        } else {
            [255, 70, 90, 255]
        };

        let mut px = |gx: f32, gy: f32, gw: f32, gh: f32, col: [u8; 4]| {
            let rx = cx
                + if s.facing >= 0.0 {
                    gx * scale
                } else {
                    -(gx + gw) * scale
                };
            c.fill_rect(rx, y0 + gy * scale, gw * scale, gh * scale, col);
        };

        if !close_up {
            let wag = ((now * 6.5).sin() * 1.5).round();
            px(-7.0, 3.0 + wag, 2.0, 1.0, shade);
            px(-6.0, 4.0 + wag, 2.0, 2.0, body);
            px(-4.0, 4.0, 8.0, 5.0, body);
            px(-4.0, 8.0, 8.0, 1.0, shade);
            let step = if s.mood != "sleepy" {
                ((now * 10.0).sin() * 1.2).round()
            } else {
                0.0
            };
            px(-3.0, 9.0, 2.0, 1.0 + step.max(0.0), body);
            px(1.0, 9.0, 2.0, 1.0 + (-step).max(0.0), body);
            px(-3.0, 4.0, 6.0, 1.0, collar);
        }

        let hy = -2.0;
        px(-4.0, hy, 8.0, 6.0, body);
        px(-4.0, hy - 2.0, 2.0, 2.0, body);
        px(2.0, hy - 2.0, 2.0, 2.0, body);
        px(-3.0, hy - 1.0, 1.0, 1.0, ear_in);
        px(2.0, hy - 1.0, 1.0, 1.0, ear_in);

        let blink = (now % 4.2) < 0.14;
        if s.mood == "sleepy" || blink {
            px(-3.0, hy + 2.0, 2.0, 1.0, [30, 40, 65, 255]);
            px(1.0, hy + 2.0, 2.0, 1.0, [30, 40, 65, 255]);
        } else if s.mood == "hot" {
            px(-3.0, hy + 1.0, 2.0, 2.0, [255, 65, 90, 255]);
            px(1.0, hy + 1.0, 2.0, 2.0, [255, 65, 90, 255]);
            px(4.0, hy, 1.0, 2.0, [0, 220, 255, 255]);
        } else {
            px(-2.0, hy + 1.0, 1.0, 2.0, [16, 24, 45, 255]);
            px(2.0, hy + 1.0, 1.0, 2.0, [16, 24, 45, 255]);
            px(-3.0, hy + 3.0, 1.0, 1.0, [255, 130, 185, 255]);
            px(3.0, hy + 3.0, 1.0, 1.0, [255, 130, 185, 255]);
        }
        px(0.0, hy + 3.0, 1.0, 1.0, [255, 100, 165, 255]);
    }

    pub fn render_vk03(&self, tel: &TelemetrySnapshot, now: f32) -> RgbImage {
        let mut s = self.st.lock().unwrap();
        Self::update(&mut s, tel, now);

        let mut c = Canvas::new(960, 360, [10, 14, 28]);
        c.fill_rect(0.0, 290.0, 960.0, 70.0, [18, 25, 44, 255]);
        c.stroke_line(0.0, 290.0, 960.0, 290.0, 3.0, [0, 220, 255, 255]);
        for gx in (0..960).step_by(64) {
            c.stroke_line(
                gx as f32,
                290.0,
                gx as f32 - 40.0,
                360.0,
                2.0,
                [28, 42, 72, 255],
            );
        }

        // Window + stars + crescent moon
        c.fill_rounded_rect(62.0, 42.0, 278.0, 168.0, 10.0, [7, 10, 22, 255]);
        c.stroke_rounded_rect(62.0, 42.0, 278.0, 168.0, 10.0, 3.0, [45, 72, 118, 255]);
        for i in 0..14 {
            let sx = 78.0 + ((i * 47) % 245) as f32;
            let sy = 58.0 + ((i * 31) % 132) as f32;
            let tw = (140.0 + 115.0 * (now * 3.0 + i as f32 * 1.7).sin()) as u8;
            c.fill_rect(sx, sy, 3.0, 3.0, [tw, tw, 255, 255]);
        }
        c.fill_circle(289.0, 81.0, 19.0, [255, 230, 130, 255]);
        c.fill_circle(299.0, 76.0, 17.0, [7, 10, 22, 255]);

        // Clock card
        let now_str = Local::now().format("%H:%M:%S").to_string();
        c.fill_rounded_rect(670.0, 42.0, 250.0, 110.0, 12.0, [14, 22, 40, 255]);
        c.stroke_rounded_rect(670.0, 42.0, 250.0, 110.0, 12.0, 2.0, [255, 75, 175, 255]);
        c.draw_text(
            692.0,
            52.0,
            &now_str,
            38.0,
            FontKind::Tech,
            [255, 255, 255, 255],
        );
        c.draw_text(
            692.0,
            108.0,
            &format!("摸头功德 +{}  |  CPU {:.0}%", s.merit_count, tel.cpu_pct),
            16.0,
            FontKind::Cn,
            [0, 230, 255, 255],
        );

        let mood_msg = match s.mood {
            "sleepy" => "VK-喵: 负载好低，打个盹 Zzz...",
            "gaming" => "VK-喵: 全力输出中！键盘冒火星啦！",
            "hot" => "VK-喵: 哇好烫！水冷快给我吹吹风！",
            _ => "VK-喵: 心情超好~ 点我摸头或逗猫！",
        };
        let mood_c = if s.mood == "hot" {
            [255, 70, 95, 255]
        } else {
            [56, 239, 125, 255]
        };
        c.fill_rounded_rect(368.0, 42.0, 282.0, 54.0, 10.0, [16, 26, 46, 255]);
        c.stroke_rounded_rect(368.0, 42.0, 282.0, 54.0, 10.0, 2.0, mood_c);
        c.draw_text(
            382.0,
            59.0,
            mood_msg,
            15.5,
            FontKind::Cn,
            [235, 248, 255, 255],
        );

        if let Some((lx, ly, until)) = s.laser {
            if now < until {
                c.fill_circle(lx, ly, 10.0, [255, 45, 95, 255]);
                c.stroke_circle(lx, ly, 10.0, 2.0, [255, 200, 210, 255]);
            }
        }

        Self::draw_pixel_cat(&mut c, &s, s.pet_x, 308.0, 11.0, now, false);

        for &(hx, hy, _) in &s.hearts {
            c.icon_heart(hx, hy, 18.0, [255, 95, 175]);
        }

        c.draw_text(
            20.0,
            326.0,
            "像素桌宠 · 温度实时联动 · 点击屏幕任意位置互动",
            16.0,
            FontKind::Cn,
            [130, 160, 200, 255],
        );
        c.to_rgb()
    }

    pub fn render_b360(&self, tel: &TelemetrySnapshot, now: f32) -> RgbImage {
        let s = self.st.lock().unwrap();
        let mut c = Canvas::new(320, 240, [10, 13, 24]);
        let accent = match s.mood {
            "hot" => [255, 70, 95, 255],
            "happy" => [56, 239, 125, 255],
            _ => [0, 220, 255, 255],
        };
        c.stroke_rect(2.0, 2.0, 316.0, 236.0, 3.0, accent);

        Self::draw_pixel_cat(&mut c, &s, 160.0, 228.0, 13.0, now, true);

        let bpm = (72.0 + tel.cpu_pct * 0.9) as i32;
        let mut pts = Vec::new();
        for x in (14..306).step_by(4) {
            let phase = (x as f32 * 0.055 - now * (2.5 + tel.cpu_pct * 0.04)).rem_euclid(1.0);
            let y_off = if phase > 0.42 && phase < 0.48 {
                -20.0
            } else if (0.48..0.53).contains(&phase) {
                12.0
            } else {
                0.0
            };
            pts.push((x as f32, 206.0 + y_off));
        }
        c.stroke_polyline(&pts, 2.2, accent);

        c.icon_heart(22.0, 20.0, 14.0, [255, 95, 175]);
        c.draw_text(
            34.0,
            10.0,
            &format!("{bpm} BPM"),
            18.0,
            FontKind::Tech,
            [255, 105, 175, 255],
        );
        c.draw_text(
            210.0,
            10.0,
            &format!("GPU {}", tel.temperature()),
            18.0,
            FontKind::Tech,
            accent,
        );
        c.to_rgb()
    }
}
