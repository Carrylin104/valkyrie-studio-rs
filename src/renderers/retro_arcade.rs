//! Retro Arcade & Geek FX: Matrix Digital Rain + Playable VK03 Touch Cyber Dino Runner.

use std::sync::Mutex;

use chrono::Local;
use image::RgbImage;
use rand::Rng;

use super::canvas::{Canvas, FontKind};
use crate::sources::telemetry::TelemetrySnapshot;

const MATRIX_CHARS: &[u8] = b"0123456789ABCDEFVALKYRIEVK03B360<>/\\*#@";

struct MatrixState {
    drops_vk: Vec<f32>,
    speeds_vk: Vec<f32>,
    drops_b: Vec<f32>,
    speeds_b: Vec<f32>,
    last_t: f32,
}

pub struct MatrixRainRenderer {
    st: Mutex<MatrixState>,
}

impl MatrixRainRenderer {
    pub fn new() -> Self {
        let mut rng = rand::thread_rng();
        Self {
            st: Mutex::new(MatrixState {
                drops_vk: (0..48).map(|_| rng.gen_range(-20.0..20.0)).collect(),
                speeds_vk: (0..48).map(|_| rng.gen_range(7.0..18.0)).collect(),
                drops_b: (0..20).map(|_| rng.gen_range(-14.0..14.0)).collect(),
                speeds_b: (0..20).map(|_| rng.gen_range(5.0..14.0)).collect(),
                last_t: 0.0,
            }),
        }
    }

    fn step(s: &mut MatrixState, now: f32) {
        let dt = if s.last_t > 0.0 {
            (now - s.last_t).clamp(0.0, 0.15)
        } else {
            0.04
        };
        s.last_t = now;
        let mut rng = rand::thread_rng();
        for i in 0..s.drops_vk.len() {
            s.drops_vk[i] += s.speeds_vk[i] * dt;
            if s.drops_vk[i] > 28.0 {
                s.drops_vk[i] = rng.gen_range(-10.0..-1.0);
            }
        }
        for i in 0..s.drops_b.len() {
            s.drops_b[i] += s.speeds_b[i] * dt;
            if s.drops_b[i] > 20.0 {
                s.drops_b[i] = rng.gen_range(-8.0..-1.0);
            }
        }
    }

    pub fn render_vk03(&self, tel: &TelemetrySnapshot, now: f32) -> RgbImage {
        let mut s = self.st.lock().unwrap();
        Self::step(&mut s, now);
        let mut c = Canvas::new(960, 360, [3, 10, 6]);
        let tick = (now * 6.0) as usize;
        let mut ch_buf = [0u8; 1];

        for i in 0..s.drops_vk.len() {
            let x = (i * 20 + 2) as f32;
            let head = s.drops_vk[i] as i32;
            for k in 0..11 {
                let row = head - k;
                if (0..20).contains(&row) {
                    ch_buf[0] =
                        MATRIX_CHARS[(i * 13 + row as usize * 7 + tick) % MATRIX_CHARS.len()];
                    let ch = std::str::from_utf8(&ch_buf).unwrap_or("0");
                    let col = if k == 0 {
                        [210, 255, 225, 255]
                    } else {
                        let g = (235 - k * 21).max(25) as u8;
                        [0, g, (g as f32 * 0.45) as u8, 255]
                    };
                    c.draw_text(x, (row * 18) as f32, ch, 17.0, FontKind::Mono, col);
                }
            }
        }

        let now_str = Local::now().format("%H:%M:%S").to_string();
        c.fill_rounded_rect(310.0, 112.0, 340.0, 136.0, 14.0, [4, 18, 12, 235]);
        c.stroke_rounded_rect(310.0, 112.0, 340.0, 136.0, 14.0, 2.0, [0, 255, 130, 255]);
        c.draw_text_centered(
            480.0,
            158.0,
            &now_str,
            62.0,
            FontKind::Tech,
            [195, 255, 215, 255],
        );
        c.draw_text_centered(
            480.0,
            216.0,
            &format!(
                "CPU {:.0}%   GPU {}   RAM {:.0}%",
                tel.cpu_pct,
                tel.temperature(),
                tel.ram_pct
            ),
            16.0,
            FontKind::Mono,
            [0, 235, 125, 255],
        );
        c.to_rgb()
    }

    pub fn render_b360(&self, tel: &TelemetrySnapshot, now: f32) -> RgbImage {
        let s = self.st.lock().unwrap();
        let mut c = Canvas::new(320, 240, [3, 10, 6]);
        let tick = (now * 6.0) as usize;
        let mut ch_buf = [0u8; 1];

        for i in 0..s.drops_b.len() {
            let x = (i * 16 + 2) as f32;
            let head = s.drops_b[i] as i32;
            for k in 0..9 {
                let row = head - k;
                if (0..15).contains(&row) {
                    ch_buf[0] =
                        MATRIX_CHARS[(i * 11 + row as usize * 5 + tick) % MATRIX_CHARS.len()];
                    let ch = std::str::from_utf8(&ch_buf).unwrap_or("0");
                    let col = if k == 0 {
                        [210, 255, 225, 255]
                    } else {
                        [0, (220 - k * 24).max(30) as u8, 45, 255]
                    };
                    c.draw_text(x, (row * 16) as f32, ch, 16.0, FontKind::Mono, col);
                }
            }
        }

        c.fill_rounded_rect(56.0, 72.0, 208.0, 96.0, 12.0, [4, 18, 12, 235]);
        c.stroke_rounded_rect(56.0, 72.0, 208.0, 96.0, 12.0, 2.0, [0, 255, 130, 255]);
        c.draw_text_centered(
            160.0,
            108.0,
            &format!("{}", tel.temperature()),
            46.0,
            FontKind::Tech,
            [195, 255, 215, 255],
        );
        c.draw_text_centered(
            160.0,
            148.0,
            &format!("SYS LOAD {:.0}%", tel.cpu_pct),
            16.0,
            FontKind::Mono,
            [0, 235, 125, 255],
        );
        c.to_rgb()
    }
}

struct DinoState {
    ground_y: f32,
    dino_x: f32,
    dino_y: f32,
    dino_vy: f32,
    obstacles: Vec<(f32, f32, f32)>, // (x, w, h)
    score: f32,
    high_score: u32,
    speed: f32,
    game_over: bool,
    last_t: f32,
    spawn_cd: f32,
}

pub struct CyberDinoGameRenderer {
    st: Mutex<DinoState>,
}

impl CyberDinoGameRenderer {
    pub fn new() -> Self {
        Self {
            st: Mutex::new(DinoState {
                ground_y: 290.0,
                dino_x: 140.0,
                dino_y: 290.0,
                dino_vy: 0.0,
                obstacles: Vec::new(),
                score: 0.0,
                high_score: 0,
                speed: 360.0,
                game_over: false,
                last_t: 0.0,
                spawn_cd: 1.1,
            }),
        }
    }

    pub fn high_score(&self) -> u32 {
        self.st.lock().unwrap().high_score
    }

    pub fn on_touch_vk03(&self) -> String {
        let mut s = self.st.lock().unwrap();
        if s.game_over {
            s.dino_y = s.ground_y;
            s.dino_vy = 0.0;
            s.obstacles.clear();
            s.score = 0.0;
            s.speed = 360.0;
            s.game_over = false;
            s.spawn_cd = 0.9;
            return "game:restart".into();
        }
        if s.dino_y >= s.ground_y - 2.0 {
            s.dino_vy = -640.0;
            return "game:jump".into();
        }
        "game:air".into()
    }

    fn step(s: &mut DinoState, now: f32) {
        let dt = if s.last_t > 0.0 {
            (now - s.last_t).clamp(0.0, 0.08)
        } else {
            0.03
        };
        s.last_t = now;
        if s.game_over {
            return;
        }
        s.speed = (360.0 + s.score * 0.35).min(680.0);
        s.score += dt * 18.0;
        s.high_score = s.high_score.max(s.score as u32);

        s.dino_y += s.dino_vy * dt;
        s.dino_vy += 1780.0 * dt;
        if s.dino_y >= s.ground_y {
            s.dino_y = s.ground_y;
            s.dino_vy = 0.0;
        }

        s.spawn_cd -= dt;
        if s.spawn_cd <= 0.0 {
            let mut rng = rand::thread_rng();
            let oh = [42.0f32, 56.0, 68.0][rng.gen_range(0..3)];
            let ow = [24.0f32, 34.0][rng.gen_range(0..2)];
            s.obstacles.push((980.0, ow, oh));
            s.spawn_cd = rng.gen_range(1.05..1.85) * (380.0 / s.speed);
        }

        for ob in &mut s.obstacles {
            ob.0 -= s.speed * dt;
        }
        s.obstacles.retain(|ob| ob.0 + ob.1 > -20.0);

        let (dx1, dx2, dy2) = (s.dino_x - 20.0, s.dino_x + 22.0, s.dino_y - 4.0);
        for &(ox, ow, oh) in &s.obstacles {
            if dx2 > ox + 4.0 && dx1 < ox + ow - 4.0 && dy2 > s.ground_y - oh + 4.0 {
                s.game_over = true;
                break;
            }
        }
    }

    pub fn render_vk03(&self, now: f32) -> RgbImage {
        let mut s = self.st.lock().unwrap();
        Self::step(&mut s, now);

        let mut c = Canvas::new(960, 360, [9, 11, 24]);
        let border = if s.game_over {
            [255, 70, 175, 255]
        } else {
            [0, 230, 255, 255]
        };
        c.stroke_rect(2.0, 2.0, 956.0, 356.0, 2.0, border);

        c.stroke_line(0.0, s.ground_y, 960.0, s.ground_y, 3.0, [255, 70, 175, 255]);
        let scroll = (now * s.speed * 0.4) % 60.0;
        let mut gx = -scroll;
        while gx < 1020.0 {
            c.stroke_line(gx, s.ground_y, gx - 50.0, 360.0, 2.0, [48, 22, 68, 255]);
            gx += 60.0;
        }

        // Cyber Dino
        let (dx, dy) = (s.dino_x, s.dino_y);
        let dino_col = if s.game_over {
            [255, 80, 100, 255]
        } else {
            [0, 240, 255, 255]
        };
        c.fill_rounded_rect(dx - 20.0, dy - 42.0, 38.0, 32.0, 6.0, dino_col);
        c.fill_rounded_rect(dx - 4.0, dy - 64.0, 32.0, 26.0, 6.0, dino_col);
        c.fill_rect(dx + 14.0, dy - 58.0, 8.0, 8.0, [10, 12, 24, 255]);
        let leg_shift = if !s.game_over && dy >= s.ground_y - 2.0 {
            (now * 24.0).sin() * 6.0
        } else {
            0.0
        };
        c.fill_rect(
            dx - 14.0,
            dy - 10.0,
            10.0,
            10.0 + leg_shift.max(0.0),
            dino_col,
        );
        c.fill_rect(
            dx + 4.0,
            dy - 10.0,
            10.0,
            10.0 + (-leg_shift).max(0.0),
            dino_col,
        );

        for &(ox, ow, oh) in &s.obstacles {
            c.fill_rounded_rect(ox, s.ground_y - oh, ow, oh, 4.0, [255, 65, 140, 255]);
            c.stroke_rounded_rect(ox, s.ground_y - oh, ow, oh, 4.0, 2.0, [255, 200, 230, 255]);
        }

        c.draw_text(
            24.0,
            18.0,
            "CYBER DINO RUNNER · 轻触 VK03 屏幕跳跃！",
            20.0,
            FontKind::Cn,
            [165, 225, 255, 255],
        );
        c.draw_text(
            660.0,
            18.0,
            &format!("SCORE {:05}   HI {:05}", s.score as u32, s.high_score),
            22.0,
            FontKind::Tech,
            [255, 230, 80, 255],
        );

        if s.game_over {
            c.fill_rounded_rect(300.0, 110.0, 360.0, 126.0, 14.0, [24, 10, 28, 240]);
            c.stroke_rounded_rect(300.0, 110.0, 360.0, 126.0, 14.0, 3.0, [255, 70, 120, 255]);
            c.draw_text_centered(
                480.0,
                148.0,
                "GAME OVER",
                42.0,
                FontKind::Tech,
                [255, 85, 125, 255],
            );
            c.draw_text_centered(
                480.0,
                198.0,
                "轻触屏幕或点网页重开一局",
                20.0,
                FontKind::Cn,
                [235, 245, 255, 255],
            );
        }

        c.to_rgb()
    }

    pub fn render_b360(&self) -> RgbImage {
        let s = self.st.lock().unwrap();
        let mut c = Canvas::new(320, 240, [10, 10, 24]);
        let border = if s.game_over {
            [255, 65, 110, 255]
        } else {
            [255, 215, 60, 255]
        };
        c.stroke_rect(2.0, 2.0, 316.0, 236.0, 3.0, border);
        c.draw_text_centered(
            160.0,
            28.0,
            "ARCADE SCORE",
            24.0,
            FontKind::Tech,
            [0, 235, 255, 255],
        );
        c.draw_text_centered(
            160.0,
            96.0,
            &format!("{:05}", s.score as u32),
            66.0,
            FontKind::Tech,
            [255, 230, 75, 255],
        );
        c.draw_text_centered(
            160.0,
            158.0,
            &format!("HIGH SCORE: {:05}", s.high_score),
            20.0,
            FontKind::Tech,
            [255, 110, 195, 255],
        );
        let st_txt = if s.game_over {
            "TAP TO RETRY!".to_string()
        } else {
            format!("SPEED {} PX/S", s.speed as u32)
        };
        c.fill_rounded_rect(28.0, 190.0, 264.0, 34.0, 8.0, [22, 28, 48, 255]);
        c.stroke_rounded_rect(28.0, 190.0, 264.0, 34.0, 8.0, 1.5, border);
        c.draw_text_centered(
            160.0,
            207.0,
            &st_txt,
            18.0,
            FontKind::Tech,
            [245, 250, 255, 255],
        );
        c.to_rgb()
    }
}
