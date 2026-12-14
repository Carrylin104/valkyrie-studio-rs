//! Cyber Split-Flap Flip Clock + Interactive Touch Pomodoro Timer for VK03 & B360.

use std::sync::Mutex;

use chrono::{Datelike, Local};
use image::RgbImage;
use serde::Serialize;

use super::canvas::{Canvas, FontKind};
use crate::sources::telemetry::TelemetrySnapshot;

const WEEKDAYS_CN: [&str; 7] = [
    "星期一",
    "星期二",
    "星期三",
    "星期四",
    "星期五",
    "星期六",
    "星期日",
];

const BTN_TOGGLE: (f32, f32, f32, f32) = (646.0, 224.0, 782.0, 278.0);
const BTN_RESET: (f32, f32, f32, f32) = (794.0, 224.0, 922.0, 278.0);
const BTN_DUR: (f32, f32, f32, f32) = (646.0, 288.0, 922.0, 326.0);

#[derive(Debug, Clone, Serialize)]
pub struct PomodoroStatus {
    pub running: bool,
    pub finished: bool,
    pub work_minutes: u32,
    pub remaining_sec: u32,
    pub sessions_done: u32,
}

struct ClockState {
    work_minutes: u32,
    remaining_sec: f32,
    running: bool,
    finished: bool,
    sessions_done: u32,
    last_t: f32,
    flash_btn: String,
    flash_until: f32,
}

pub struct FlipClockPomodoroRenderer {
    st: Mutex<ClockState>,
}

fn in_box(px: f32, py: f32, b: (f32, f32, f32, f32)) -> bool {
    px >= b.0 && px <= b.2 && py >= b.1 && py <= b.3
}

impl FlipClockPomodoroRenderer {
    pub fn new() -> Self {
        Self {
            st: Mutex::new(ClockState {
                work_minutes: 25,
                remaining_sec: 25.0 * 60.0,
                running: false,
                finished: false,
                sessions_done: 0,
                last_t: 0.0,
                flash_btn: String::new(),
                flash_until: 0.0,
            }),
        }
    }

    pub fn advance(&self, now: f32) {
        Self::tick(&mut self.st.lock().unwrap(), now);
    }

    pub fn status(&self) -> PomodoroStatus {
        let s = self.st.lock().unwrap();
        PomodoroStatus {
            running: s.running,
            finished: s.finished,
            work_minutes: s.work_minutes,
            remaining_sec: s.remaining_sec.max(0.0).ceil() as u32,
            sessions_done: s.sessions_done,
        }
    }

    pub fn toggle(&self, now: f32) -> String {
        let mut s = self.st.lock().unwrap();
        if s.finished {
            s.finished = false;
            s.remaining_sec = (s.work_minutes * 60) as f32;
            s.running = true;
            s.last_t = now;
            return "pomodoro:restarted".into();
        }
        s.running = !s.running;
        s.last_t = now;
        if s.running {
            "pomodoro:started".into()
        } else {
            "pomodoro:paused".into()
        }
    }

    pub fn reset(&self) -> String {
        let mut s = self.st.lock().unwrap();
        s.running = false;
        s.finished = false;
        s.remaining_sec = (s.work_minutes * 60) as f32;
        "pomodoro:reset".into()
    }

    pub fn cycle_duration(&self) -> String {
        let mut s = self.st.lock().unwrap();
        let choices = [15u32, 25, 45, 60];
        let idx = choices
            .iter()
            .position(|&x| x == s.work_minutes)
            .map(|i| (i + 1) % choices.len())
            .unwrap_or(1);
        s.work_minutes = choices[idx];
        s.running = false;
        s.finished = false;
        s.remaining_sec = (s.work_minutes * 60) as f32;
        format!("pomodoro:{}m", s.work_minutes)
    }

    pub fn hit_test_vk03(&self, nx: f32, ny: f32, now: f32) -> Option<String> {
        let px = nx * 960.0;
        let py = ny * 360.0;
        if in_box(px, py, BTN_TOGGLE) {
            {
                let mut s = self.st.lock().unwrap();
                s.flash_btn = "toggle".into();
                s.flash_until = now + 0.3;
            }
            return Some(self.toggle(now));
        }
        if in_box(px, py, BTN_RESET) {
            {
                let mut s = self.st.lock().unwrap();
                s.flash_btn = "reset".into();
                s.flash_until = now + 0.3;
            }
            return Some(self.reset());
        }
        if in_box(px, py, BTN_DUR) {
            {
                let mut s = self.st.lock().unwrap();
                s.flash_btn = "dur".into();
                s.flash_until = now + 0.3;
            }
            return Some(self.cycle_duration());
        }
        None
    }

    fn tick(s: &mut ClockState, now: f32) {
        let dt = if s.last_t > 0.0 {
            (now - s.last_t).max(0.0)
        } else {
            0.0
        };
        s.last_t = s.last_t.max(now);
        if s.running && !s.finished {
            s.remaining_sec -= dt;
            if s.remaining_sec <= 0.0 {
                s.remaining_sec = 0.0;
                s.running = false;
                s.finished = true;
                s.sessions_done += 1;
            }
        }
    }

    fn draw_flip_card(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, text: &str, col: [u8; 4]) {
        c.fill_rounded_rect(x, y, w, h, 16.0, [17, 24, 40, 255]);
        c.stroke_rounded_rect(x, y, w, h, 16.0, 2.0, [42, 62, 98, 255]);
        c.draw_text_centered(
            x + w * 0.5,
            y + h * 0.5 + 3.0,
            text,
            118.0,
            FontKind::Tech,
            col,
        );
        let mid = y + h * 0.5;
        c.stroke_line(x + 4.0, mid, x + w - 4.0, mid, 4.0, [7, 11, 20, 255]);
        c.fill_rect(x + 6.0, mid - 8.0, 6.0, 16.0, [52, 74, 112, 255]);
        c.fill_rect(x + w - 12.0, mid - 8.0, 6.0, 16.0, [52, 74, 112, 255]);
    }

    pub fn render_vk03(&self, tel: &TelemetrySnapshot, now: f32) -> RgbImage {
        let mut s = self.st.lock().unwrap();
        Self::tick(&mut s, now);

        let mut c = Canvas::new(960, 360, [7, 10, 18]);
        let accent = if s.finished {
            [255, 95, 130, 255]
        } else if s.running {
            [56, 239, 125, 255]
        } else {
            [0, 220, 255, 255]
        };
        c.stroke_rect(2.0, 2.0, 956.0, 356.0, 2.0, accent);

        let dt_now = Local::now();
        let wd = WEEKDAYS_CN[dt_now.weekday().num_days_from_monday() as usize];
        let date_str = format!("{}  {wd}", dt_now.format("%Y年%m月%d日"));
        c.draw_text(
            28.0,
            22.0,
            &date_str,
            22.0,
            FontKind::Cn,
            [140, 200, 245, 255],
        );
        c.draw_text(
            320.0,
            24.0,
            &format!(
                "CPU {:.0}%   GPU {}   RAM {:.0}%",
                tel.cpu_pct,
                tel.temperature(),
                tel.ram_pct
            ),
            18.0,
            FontKind::Tech,
            [115, 155, 195, 255],
        );

        let hh = dt_now.format("%H").to_string();
        let mm = dt_now.format("%M").to_string();
        let ss = dt_now.format("%S").to_string();
        Self::draw_flip_card(&mut c, 28.0, 76.0, 174.0, 196.0, &hh, [245, 250, 255, 255]);
        Self::draw_flip_card(&mut c, 226.0, 76.0, 174.0, 196.0, &mm, [245, 250, 255, 255]);
        Self::draw_flip_card(&mut c, 424.0, 76.0, 174.0, 196.0, &ss, [0, 230, 255, 255]);

        let blink = ((now * 2.0) as u32) % 2 == 0;
        let dot_col = if blink {
            [0, 225, 255, 255]
        } else {
            [40, 62, 95, 255]
        };
        for cx in [214.0f32, 412.0] {
            c.fill_circle(cx, 151.0, 5.0, dot_col);
            c.fill_circle(cx, 197.0, 5.0, dot_col);
        }

        c.draw_text(
            28.0,
            298.0,
            &format!(
                "今日已完成专注番茄: {} 个  ·  右侧卡片可直接触控启停",
                s.sessions_done
            ),
            17.0,
            FontKind::Cn,
            [125, 158, 195, 255],
        );

        // Right Pomodoro Card
        c.fill_rounded_rect(626.0, 22.0, 314.0, 316.0, 16.0, [13, 20, 35, 255]);
        c.stroke_rounded_rect(626.0, 22.0, 314.0, 316.0, 16.0, 2.0, accent);
        c.draw_text(
            646.0,
            36.0,
            "番茄专注钟 POMODORO",
            18.0,
            FontKind::Cn,
            accent,
        );
        let state_lbl = if s.running {
            "专注中..."
        } else if s.finished {
            "时间到！休息一下"
        } else {
            "待开始"
        };
        c.draw_text(
            646.0,
            66.0,
            state_lbl,
            16.0,
            FontKind::Cn,
            [180, 205, 235, 255],
        );

        let rem = s.remaining_sec.max(0.0).ceil() as u32;
        c.draw_text(
            664.0,
            98.0,
            &format!("{:02}:{:02}", rem / 60, rem % 60),
            74.0,
            FontKind::Tech,
            [255, 255, 255, 255],
        );

        let total = (s.work_minutes * 60).max(1) as f32;
        let ratio = (1.0 - s.remaining_sec / total).clamp(0.0, 1.0);
        c.fill_rounded_rect(646.0, 194.0, 276.0, 14.0, 6.0, [24, 36, 58, 255]);
        if ratio > 0.01 {
            c.fill_rounded_rect(646.0, 194.0, 276.0 * ratio, 14.0, 6.0, accent);
        }

        // Buttons
        let fl_t = s.flash_btn == "toggle" && now < s.flash_until;
        c.fill_rounded_rect(
            BTN_TOGGLE.0,
            BTN_TOGGLE.1,
            BTN_TOGGLE.2 - BTN_TOGGLE.0,
            BTN_TOGGLE.3 - BTN_TOGGLE.1,
            10.0,
            if fl_t {
                [0, 150, 200, 255]
            } else {
                [20, 34, 56, 255]
            },
        );
        c.stroke_rounded_rect(
            BTN_TOGGLE.0,
            BTN_TOGGLE.1,
            BTN_TOGGLE.2 - BTN_TOGGLE.0,
            BTN_TOGGLE.3 - BTN_TOGGLE.1,
            10.0,
            2.0,
            accent,
        );
        c.icon_play_pause(672.0, 251.0, 20.0, [255, 255, 255]);
        c.draw_text(
            696.0,
            240.0,
            if s.running { "暂停" } else { "开始" },
            20.0,
            FontKind::Cn,
            [255, 255, 255, 255],
        );

        let fl_r = s.flash_btn == "reset" && now < s.flash_until;
        c.fill_rounded_rect(
            BTN_RESET.0,
            BTN_RESET.1,
            BTN_RESET.2 - BTN_RESET.0,
            BTN_RESET.3 - BTN_RESET.1,
            10.0,
            if fl_r {
                [255, 95, 130, 255]
            } else {
                [20, 34, 56, 255]
            },
        );
        c.stroke_rounded_rect(
            BTN_RESET.0,
            BTN_RESET.1,
            BTN_RESET.2 - BTN_RESET.0,
            BTN_RESET.3 - BTN_RESET.1,
            10.0,
            2.0,
            [80, 110, 155, 255],
        );
        c.draw_text_centered(
            (BTN_RESET.0 + BTN_RESET.2) * 0.5,
            251.0,
            "重置",
            20.0,
            FontKind::Cn,
            [230, 240, 255, 255],
        );

        let fl_d = s.flash_btn == "dur" && now < s.flash_until;
        c.fill_rounded_rect(
            BTN_DUR.0,
            BTN_DUR.1,
            BTN_DUR.2 - BTN_DUR.0,
            BTN_DUR.3 - BTN_DUR.1,
            10.0,
            if fl_d {
                [56, 239, 125, 255]
            } else {
                [18, 28, 48, 255]
            },
        );
        c.stroke_rounded_rect(
            BTN_DUR.0,
            BTN_DUR.1,
            BTN_DUR.2 - BTN_DUR.0,
            BTN_DUR.3 - BTN_DUR.1,
            10.0,
            1.2,
            [56, 82, 120, 255],
        );
        c.draw_text_centered(
            (BTN_DUR.0 + BTN_DUR.2) * 0.5,
            307.0,
            &format!("切换时长：当前 {} 分钟", s.work_minutes),
            16.0,
            FontKind::Cn,
            if fl_d {
                [10, 14, 24, 255]
            } else {
                [175, 210, 245, 255]
            },
        );

        c.to_rgb()
    }

    pub fn render_b360(&self, tel: &TelemetrySnapshot, now: f32) -> RgbImage {
        let mut s = self.st.lock().unwrap();
        Self::tick(&mut s, now);

        let mut c = Canvas::new(320, 240, [7, 10, 18]);
        let accent = if s.finished {
            [255, 95, 130, 255]
        } else if s.running {
            [56, 239, 125, 255]
        } else {
            [0, 220, 255, 255]
        };
        c.stroke_rect(2.0, 2.0, 316.0, 236.0, 2.0, accent);

        let dt_now = Local::now();
        if s.running || s.finished || s.remaining_sec < (s.work_minutes * 60) as f32 {
            let (cx, cy, r) = (160.0f32, 118.0f32, 82.0f32);
            let total = (s.work_minutes * 60).max(1) as f32;
            let ratio = (1.0 - s.remaining_sec / total).clamp(0.02, 1.0);
            c.stroke_circle(cx, cy, r, 11.0, [24, 36, 58, 255]);
            c.stroke_arc(cx, cy, r, -90.0, -90.0 + 360.0 * ratio, 11.0, accent);
            let rem = s.remaining_sec.max(0.0).ceil() as u32;
            c.draw_text_centered(
                cx,
                cy - 8.0,
                &format!("{:02}:{:02}", rem / 60, rem % 60),
                44.0,
                FontKind::Tech,
                [255, 255, 255, 255],
            );
            c.draw_text_centered(
                cx,
                cy + 34.0,
                if s.running {
                    "FOCUS"
                } else if s.finished {
                    "DONE!"
                } else {
                    "PAUSED"
                },
                18.0,
                FontKind::Tech,
                accent,
            );
            c.draw_text(
                14.0,
                10.0,
                &format!("POMO #{}", s.sessions_done + 1),
                16.0,
                FontKind::Tech,
                [165, 200, 235, 255],
            );
            c.draw_text(
                250.0,
                10.0,
                &dt_now.format("%H:%M").to_string(),
                16.0,
                FontKind::Tech,
                [165, 200, 235, 255],
            );
        } else {
            let wd = WEEKDAYS_CN[dt_now.weekday().num_days_from_monday() as usize];
            c.draw_text(
                22.0,
                16.0,
                &format!("{}  {wd}", dt_now.format("%Y-%m-%d")),
                18.0,
                FontKind::Cn,
                [130, 190, 240, 255],
            );
            c.fill_rounded_rect(18.0, 56.0, 134.0, 130.0, 14.0, [16, 24, 40, 255]);
            c.stroke_rounded_rect(18.0, 56.0, 134.0, 130.0, 14.0, 2.0, [42, 64, 102, 255]);
            c.fill_rounded_rect(168.0, 56.0, 134.0, 130.0, 14.0, [16, 24, 40, 255]);
            c.stroke_rounded_rect(168.0, 56.0, 134.0, 130.0, 14.0, 2.0, [42, 64, 102, 255]);
            c.draw_text_centered(
                85.0,
                123.0,
                &dt_now.format("%H").to_string(),
                84.0,
                FontKind::Tech,
                [255, 255, 255, 255],
            );
            c.draw_text_centered(
                235.0,
                123.0,
                &dt_now.format("%M").to_string(),
                84.0,
                FontKind::Tech,
                [0, 230, 255, 255],
            );
            c.stroke_line(20.0, 121.0, 150.0, 121.0, 3.0, [7, 10, 18, 255]);
            c.stroke_line(170.0, 121.0, 300.0, 121.0, 3.0, [7, 10, 18, 255]);
            c.draw_text(
                22.0,
                204.0,
                &format!("GPU {}  |  CPU {:.0}%", tel.temperature(), tel.cpu_pct),
                17.0,
                FontKind::Tech,
                [150, 185, 220, 255],
            );
        }

        c.to_rgb()
    }
}
