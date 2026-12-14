//! Two locally stored interactive wallpapers. No polling or background task is
//! needed for timekeeping. A running timer persists its absolute finish time.
use super::canvas::Canvas;
use super::desk::{txt, Ink, NAVY, WHITE};
use crate::paths::{app_paths, save_json};
use chrono::Local;
use image::RgbImage;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Mutex;

pub fn owns(id: &str) -> bool {
    matches!(id, "paper_water" | "paper_timer")
}
fn path() -> std::path::PathBuf {
    app_paths().config_path.with_file_name("paper_tools.json")
}
fn today() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}
fn millis() -> i64 {
    Local::now().timestamp_millis()
}
#[derive(Serialize, Deserialize, Clone)]
struct State {
    day: String,
    cups: Vec<u32>,
    goal: u32,
    ml: u32,
    minutes: u32,
    finish_ms: Option<i64>,
    paused_ms: Option<i64>,
    revision: u64,
}
impl Default for State {
    fn default() -> Self {
        Self {
            day: today(),
            cups: vec![],
            goal: 8,
            ml: 250,
            minutes: 5,
            finish_ms: None,
            paused_ms: None,
            revision: 0,
        }
    }
}
impl State {
    fn valid(&self) -> bool {
        (1..=30).contains(&self.goal)
            && (10..=2000).contains(&self.ml)
            && (1..=99).contains(&self.minutes)
            && self.cups.len() <= 100
            && self.cups.iter().all(|n| (10..=2000).contains(n))
    }
    fn rollover(&mut self, date: String) {
        if self.day != date {
            self.day = date;
            self.cups.clear();
        }
    }
    fn total(&self) -> u32 {
        self.cups.iter().sum()
    }
    fn duration(&self) -> i64 {
        i64::from(self.minutes) * 60000
    }
    fn remaining(&self, now: i64) -> i64 {
        self.finish_ms
            .map(|v| v.saturating_sub(now))
            .or(self.paused_ms)
            .unwrap_or(self.duration())
            .clamp(0, self.duration())
    }
    fn state(&self, now: i64) -> &'static str {
        if self.remaining(now) == 0 {
            "已到时"
        } else if self.finish_ms.is_some() {
            "计时中"
        } else if self.paused_ms.is_some() {
            "已暂停"
        } else {
            "准备开始"
        }
    }
    fn toggle_text(&self, now: i64) -> &'static str {
        match self.state(now) {
            "已到时" => "再来一次",
            "计时中" => "暂停",
            "已暂停" => "继续",
            _ => "开始",
        }
    }
    fn change(&mut self, op: &str, arg: &Value, now: i64) -> Result<(), String> {
        let number = |name: &str| {
            arg[name]
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .unwrap_or(0)
        };
        match op {
            "add" => {
                if self.cups.len() >= 100 {
                    return Err("当日记录已满".into());
                }
                self.cups.push(self.ml);
            }
            "undo" => {
                self.cups.pop().ok_or("今天还没有记录")?;
            }
            "settings" => {
                self.goal = number("goal");
                self.ml = number("ml");
            }
            "start" => {
                self.minutes = number("minutes");
                self.finish_ms = Some(now + self.duration());
                self.paused_ms = None;
            }
            "toggle" => {
                let left = self.remaining(now);
                if self.finish_ms.is_some() && left > 0 {
                    self.paused_ms = Some(left);
                    self.finish_ms = None
                } else {
                    self.finish_ms = Some(now + if left > 0 { left } else { self.duration() });
                    self.paused_ms = None;
                }
            }
            "reset" => {
                self.finish_ms = None;
                self.paused_ms = None;
            }
            _ => return Err("操作不可用".into()),
        }
        if !self.valid() {
            return Err("目标为 1 至 30 杯，每杯 10 至 2000 毫升，计时为 1 至 99 分钟".into());
        }
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }
    fn report(&self, now: i64) -> Value {
        json!({"count":self.cups.len(),"ml":self.ml,"total":self.total(),"goal":self.goal,
      "minutes":self.minutes,"left":(self.remaining(now)+999)/1000,"state":self.state(now),
      "toggle":self.toggle_text(now),"revision":self.revision})
    }
}
pub struct Tools(Mutex<State>);
impl Default for Tools {
    fn default() -> Self {
        let state = std::fs::read(path())
            .ok()
            .and_then(|raw| serde_json::from_slice::<State>(&raw).ok())
            .filter(State::valid)
            .unwrap_or_default();
        Self(Mutex::new(state))
    }
}
impl Tools {
    fn snapshot(&self) -> State {
        let mut s = self.0.lock().unwrap().clone();
        s.rollover(today());
        s
    }
    pub fn revision(&self) -> u64 {
        self.0.lock().unwrap().revision
    }
    pub fn action(&self, arg: &Value) -> Result<Value, String> {
        let op = arg["op"].as_str().unwrap_or("read");
        if op == "read" {
            return Ok(self.snapshot().report(millis()));
        }
        let mut guard = self.0.lock().unwrap();
        let mut next = guard.clone();
        next.rollover(today());
        next.change(op, arg, millis())?;
        save_json(&path(), &next)?;
        *guard = next;
        Ok(guard.report(millis()))
    }
    pub fn tap(&self, id: &str, nx: f32, ny: f32) -> Option<String> {
        let (x, y) = (nx * 960., ny * 360.);
        let arg = hit(id, x, y)?;
        Some(match self.action(&arg) {
            Ok(v) if id == "paper_water" => format!("今日已记录 {} 杯", v["count"]),
            Ok(v) => v["state"].as_str().unwrap_or("").to_string(),
            Err(msg) => msg,
        })
    }
    pub fn render(&self, id: &str, role: &str) -> RgbImage {
        let small = role == "b360";
        let (w, h) = if small { (320, 240) } else { (960, 360) };
        let mut c = Canvas::new(w, h, [230, 248, 255]);
        let s = self.snapshot();
        if id == "paper_water" {
            water(&mut c, &s, small)
        } else {
            timer(&mut c, &s, small, millis())
        }
        c.to_rgb()
    }
}
const PRESETS: [u32; 4] = [3, 5, 10, 15];
fn hit(id: &str, x: f32, y: f32) -> Option<Value> {
    let within = |a: f32, b: f32, w: f32, h: f32| x >= a && x < a + w && y >= b && y < b + h;
    if id == "paper_water" {
        if within(396., 220., 307., 88.) {
            return Some(json!({"op":"add"}));
        }
        if within(721., 220., 193., 88.) {
            return Some(json!({"op":"undo"}));
        }
    } else if id == "paper_timer" {
        for (i, n) in PRESETS.iter().enumerate() {
            if within(422. + i as f32 * 127., 71., 112., 87.) {
                return Some(json!({"op":"start","minutes":n}));
            }
        }
        if within(422., 194., 286., 99.) {
            return Some(json!({"op":"toggle"}));
        }
        if within(725., 194., 190., 99.) {
            return Some(json!({"op":"reset"}));
        }
    }
    None
}
fn button(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    bg: Ink,
    fg: Ink,
    label: &str,
    size: f32,
) {
    c.fill_rounded_rect(x, y, w, h, 19., bg);
    txt(c, x + 8., y, w - 16., h, label, size, fg, true);
}
fn water(c: &mut Canvas, s: &State, small: bool) {
    let count = s.cups.len();
    let ratio = (count as f32 / s.goal as f32).min(1.);
    let deep = [8, 52, 90, 255];
    let blue = [9, 102, 181, 255];
    let w = if small { 320. } else { 354. };
    let h = if small { 240. } else { 360. };
    c.fill_rect(0., 0., w, h, [196, 234, 253, 255]);
    for (i, col) in [
        [94, 195, 235, 255],
        [29, 148, 217, 255],
        [12, 108, 188, 255],
    ]
    .iter()
    .enumerate()
    {
        let mut pts = vec![(0., h)];
        for n in 0..=70 {
            let v = n as f32 / 70.;
            let y =
                (0.78 - ratio * 0.7) * h + i as f32 * 15. + (v * 7. + i as f32 * 1.3).sin() * 11.;
            pts.push((v * w, y))
        }
        pts.push((w, h));
        c.fill_polygon(&pts, *col);
    }
    for i in 0..7 {
        c.stroke_circle(
            18. + ((i * 87 + 30) % 286) as f32,
            h - 13. - (i * 47 % 115) as f32,
            3. + (i % 4) as f32 * 2.,
            1.4,
            [255, 255, 255, 140],
        )
    }
    let center = if small { 106. } else { 153. };
    let r = if small { 85. } else { 115. };
    c.fill_circle(w / 2., center, r, [246, 253, 255, 239]);
    c.stroke_circle(w / 2., center, r - 8., 6., [203, 231, 245, 255]);
    c.stroke_arc(w / 2., center, r - 8., -90., -90. + 360. * ratio, 6., blue);
    txt(
        c,
        0.,
        center - r * 0.63,
        w,
        r * 0.41,
        if ratio >= 1. {
            "今日达标"
        } else {
            "今日饮水"
        },
        if small { 22. } else { 27. },
        deep,
        true,
    );
    txt(
        c,
        w * 0.18,
        center - r * 0.20,
        w * 0.64,
        r * 0.59,
        &format!("{} / {}", count, s.goal),
        if small { 47. } else { 64. },
        blue,
        true,
    );
    txt(c, 0., center + r * 0.37, w, r * 0.27, "杯", 21., deep, true);
    if small {
        txt(
            c,
            4.,
            194.,
            312.,
            40.,
            &format!("{} mL", s.total()),
            34.,
            WHITE,
            true,
        );
        return;
    }
    txt(
        c,
        18.,
        284.,
        321.,
        53.,
        &Local::now().format("%H:%M").to_string(),
        44.,
        WHITE,
        true,
    );
    txt(c, 398., 33., 510., 45., "今天已记录", 30., deep, false);
    txt(
        c,
        390.,
        76.,
        500.,
        95.,
        &format!("{} mL", s.total()),
        96.,
        deep,
        false,
    );
    txt(
        c,
        398.,
        167.,
        515.,
        38.,
        &format!("每杯 {} mL     ·     每日目标 {} 杯", s.ml, s.goal),
        25.,
        blue,
        false,
    );
    button(c, 396., 220., 307., 88., blue, WHITE, "+  记一杯", 39.);
    button(
        c,
        721.,
        220.,
        193.,
        88.,
        [202, 231, 250, 255],
        if count == 0 {
            [89, 126, 159, 255]
        } else {
            deep
        },
        "撤销",
        34.,
    );
}

fn timer(c: &mut Canvas, s: &State, small: bool, now: i64) {
    let left = s.remaining(now);
    let sec = (left + 999) / 1000;
    let time = format!("{:02}:{:02}", sec / 60, sec % 60);
    let done = left == 0;
    let bg = if done {
        [108, 48, 60, 255]
    } else {
        [44, 35, 78, 255]
    };
    let accent = if done {
        [255, 227, 146, 255]
    } else {
        [255, 174, 105, 255]
    };
    let pale = [219, 210, 255, 255];
    let progress = left as f32 / s.duration() as f32;
    c.fill_rect(0., 0., 960., 360., bg);
    let cx = if small { 160. } else { 194. };
    let cy = if small { 120. } else { 180. };
    let r = if small { 103. } else { 150. };
    for i in 0..60 {
        let angle = (i as f32 * 6. - 90.).to_radians();
        let (sy, sx) = angle.sin_cos();
        let len = if i % 5 == 0 { 13. } else { 6. };
        c.stroke_line(
            cx + sx * (r - len),
            cy + sy * (r - len),
            cx + sx * r,
            cy + sy * r,
            if i % 5 == 0 { 3. } else { 2. },
            if (i as f32) < 60. * progress || done {
                accent
            } else {
                [108, 94, 152, 255]
            },
        );
    }
    let inner = r - 21.;
    c.stroke_arc(cx, cy, inner, -90., -90. + 360. * progress, 4., accent);
    txt(
        c,
        cx - r,
        cy - r * 0.51,
        2. * r,
        35.,
        s.state(now),
        if small { 21. } else { 28. },
        accent,
        true,
    );
    txt(
        c,
        cx - r * 0.76,
        cy - r * 0.23,
        1.52 * r,
        r * 0.49,
        &time,
        if small { 55. } else { 81. },
        WHITE,
        true,
    );
    txt(
        c,
        cx - r,
        cy + r * 0.25,
        2. * r,
        r * 0.26,
        &format!("{} 分钟", s.minutes),
        if small { 19. } else { 23. },
        pale,
        true,
    );
    if small {
        return;
    }
    txt(c, 424., 16., 385., 43., "快捷计时", 31., WHITE, false);
    txt(
        c,
        735.,
        16.,
        181.,
        43.,
        &Local::now().format("%H:%M").to_string(),
        32.,
        pale,
        true,
    );
    for (i, n) in PRESETS.iter().enumerate() {
        let x = 422. + i as f32 * 127.;
        let chosen = *n == s.minutes;
        c.fill_rounded_rect(
            x,
            71.,
            112.,
            87.,
            18.,
            if chosen {
                [97, 77, 148, 255]
            } else {
                [66, 54, 106, 255]
            },
        );
        if chosen {
            c.stroke_rounded_rect(x + 1., 72., 110., 85., 18., 2., accent);
        }
        txt(c, x, 78., 112., 45., &n.to_string(), 45., WHITE, true);
        txt(c, x, 124., 112., 25., "分钟", 19., pale, true);
    }
    button(
        c,
        422.,
        194.,
        286.,
        99.,
        accent,
        NAVY,
        s.toggle_text(now),
        40.,
    );
    button(
        c,
        725.,
        194.,
        190.,
        99.,
        [77, 62, 116, 255],
        WHITE,
        "重置",
        35.,
    );
    txt(
        c,
        425.,
        308.,
        490.,
        35.,
        if done {
            "时间到，轻触可再来一次"
        } else {
            "选择时长后立即重新计时"
        },
        22.,
        pale,
        false,
    );
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pause_resume_and_expiry() {
        let mut s = State::default();
        s.change("start", &json!({"minutes":3}), 0).unwrap();
        s.change("toggle", &Value::Null, 1234).unwrap();
        assert_eq!(s.remaining(20000), 178766);
        s.change("toggle", &Value::Null, 20000).unwrap();
        assert_eq!(s.state(198766), "已到时");
        s.change("toggle", &Value::Null, 202000).unwrap();
        assert_eq!(s.remaining(202000), 180000);
        s.change("reset", &Value::Null, 202100).unwrap();
        assert_eq!(s.state(203000), "准备开始");
    }
    #[test]
    fn midnight_keeps_settings() {
        let mut s = State::default();
        s.change("add", &Value::Null, 0).unwrap();
        s.change("settings", &json!({"ml":300,"goal":6}), 0)
            .unwrap();
        s.change("add", &Value::Null, 0).unwrap();
        assert_eq!(s.total(), 550);
        s.change("undo", &Value::Null, 0).unwrap();
        assert_eq!(s.total(), 250);
        s.rollover("next".into());
        assert_eq!((s.ml, s.goal, s.total()), (300, 6, 0));
        assert!(s.change("undo", &Value::Null, 0).is_err());
    }
}
