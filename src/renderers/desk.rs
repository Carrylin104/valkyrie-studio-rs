//! Locally painted utility wallpapers. Only their IDs go into a layout or shared file.
use super::canvas::{Canvas, FontKind};
use crate::paths::{app_paths, save_json};
use chrono::{Datelike, Local, NaiveDate, NaiveTime, Timelike};
use image::RgbImage;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

pub fn owns(id: &str) -> bool {
    matches!(
        id,
        "paper_tasks" | "paper_days" | "paper_shift" | "paper_year" | "paper_water" | "paper_timer"
    )
}
fn file() -> PathBuf {
    app_paths().config_path.with_file_name("desk.json")
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Desk {
    pub tasks: [String; 3],
    pub done: [bool; 3],
    pub title: String,
    pub date: String,
    pub start: String,
    pub end: String,
    pub revision: u64,
}
impl Default for Desk {
    fn default() -> Self {
        Self {
            tasks: [
                "整理今天的计划".into(),
                "起身活动五分钟".into(),
                "备份重要文件".into(),
            ],
            done: [false; 3],
            title: "元旦".into(),
            date: String::new(),
            start: "09:00".into(),
            end: "18:00".into(),
            revision: 0,
        }
    }
}
pub struct Papers(Mutex<Desk>, super::desk_tools::Tools);
impl Default for Papers {
    fn default() -> Self {
        let value = std::fs::read(file())
            .ok()
            .and_then(|data| serde_json::from_slice::<Desk>(&data).ok())
            .and_then(|mut d| d.validate().ok().map(|_| d))
            .unwrap_or_default();
        Self(Mutex::new(value), Default::default())
    }
}
fn minutes(t: &str) -> Option<i32> {
    let tm = NaiveTime::parse_from_str(t, "%H:%M").ok()?;
    Some((tm.hour() * 60 + tm.minute()) as i32)
}
fn clean(s: &mut String, limit: usize) -> Result<(), String> {
    *s = s.trim().to_owned();
    if s.chars().count() > limit || s.chars().any(|c| c.is_control()) {
        return Err("文字过长或含有换行，请精简后重试".into());
    }
    Ok(())
}
impl Desk {
    fn validate(&mut self) -> Result<(), String> {
        for (i, s) in self.tasks.iter_mut().enumerate() {
            clean(s, 20)?;
            if s.is_empty() {
                self.done[i] = false
            }
        }
        clean(&mut self.title, 16)?;
        if self.title.is_empty() {
            return Err("请填写重要日名称".into());
        }
        if !self.date.is_empty()
            && (self.date.len() != 10
                || !NaiveDate::parse_from_str(&self.date, "%Y-%m-%d").is_ok_and(|d| d.year() > 0))
        {
            return Err("请选择有效日期".into());
        }
        if self.start.len() != 5
            || self.end.len() != 5
            || minutes(&self.start).is_none()
            || minutes(&self.end).is_none()
            || minutes(&self.start) == minutes(&self.end)
        {
            return Err("请设置两个不同的起止时间".into());
        }
        Ok(())
    }
    fn target(&self, today: NaiveDate) -> NaiveDate {
        NaiveDate::parse_from_str(&self.date, "%Y-%m-%d").unwrap_or_else(|_| {
            NaiveDate::from_ymd_opt(today.year() + i32::from(today.ordinal() != 1), 1, 1).unwrap()
        })
    }
}
impl Papers {
    pub fn revision(&self) -> u64 {
        self.0
            .lock()
            .unwrap()
            .revision
            .wrapping_add(self.1.revision())
    }
    pub fn get(&self) -> Desk {
        self.0.lock().unwrap().clone()
    }
    pub fn update(&self, mut next: Desk) -> Result<Desk, String> {
        next.validate()?;
        let mut current = self.0.lock().unwrap();
        if current.revision != next.revision {
            return Err("清单已在其他地方更新，请重新打开编辑窗口".into());
        }
        next.revision = next.revision.saturating_add(1);
        save_json(&file(), &next)?;
        *current = next.clone();
        Ok(next)
    }
    pub fn tap(&self, id: &str, nx: f32, ny: f32) -> Option<String> {
        if super::desk_tools::owns(id) {
            return self.1.tap(id, nx, ny);
        }
        let x = nx * 960.;
        let y = ny * 360.;
        if !(341.0..933.).contains(&x) || !(68.0..335.).contains(&y) {
            return None;
        }
        let i = ((y - 68.) / 89.) as usize;
        let mut d = self.get();
        if d.tasks[i].is_empty() {
            return None;
        }
        d.done[i] = !d.done[i];
        let msg = if d.done[i] {
            "已完成"
        } else {
            "已取消勾选"
        };
        Some(
            self.update(d)
                .map(|_| format!("第 {} 项{msg}", i + 1))
                .unwrap_or_else(|e| e),
        )
    }
    pub fn tools(&self) -> &super::desk_tools::Tools {
        &self.1
    }
    pub fn paint(&self, id: &str, role: &str) -> RgbImage {
        if super::desk_tools::owns(id) {
            self.1.render(id, role)
        } else {
            render(id, role, &self.get())
        }
    }
    pub fn jpeg(&self, id: &str) -> Option<Vec<u8>> {
        let img = self.paint(id, "vk03");
        let mut buf = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 90)
            .encode_image(&img)
            .ok()?;
        Some(buf)
    }
}

pub(super) type Ink = [u8; 4];
pub(super) const WHITE: Ink = [255, 255, 255, 255];
pub(super) const NAVY: Ink = [20, 38, 70, 255];
const MUTE: Ink = [83, 102, 129, 255];
const GREEN: Ink = [8, 119, 102, 255];
const MINT: Ink = [174, 250, 217, 255];
const BLUE: Ink = [56, 92, 211, 255];
const GOLD: Ink = [255, 193, 108, 255];
pub(super) fn txt(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    s: &str,
    sz: f32,
    ink: Ink,
    center: bool,
) {
    let font = if s.is_ascii() {
        FontKind::Tech
    } else {
        FontKind::Cn
    };
    let (est, _) = c.measure_text(s, 100., font);
    let size = sz.min(w * 98. / est.max(1.)).min(h);
    let (tw, th) = c.measure_text(s, size, font);
    c.draw_text(
        x + if center { (w - tw) / 2. } else { 0. },
        y + (h - th) / 2.,
        s,
        size,
        font,
        ink,
    )
}
fn line(c: &mut Canvas, x: f32, y: f32, w: f32, ink: Ink) {
    c.fill_rect(x, y, w, 1.5, ink)
}
fn bar(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, v: f32, ink: Ink, base: Ink) {
    c.fill_rounded_rect(x, y, w, h, h * 0.48, base);
    let n = w * v.clamp(0., 1.);
    if n >= 1. {
        c.fill_rounded_rect(x, y, n, h, (h * 0.48).min(n / 2.), ink)
    }
}
fn date_text(today: NaiveDate) -> String {
    format!(
        "{}月{}日   周{}",
        today.month(),
        today.day(),
        ["一", "二", "三", "四", "五", "六", "日"][today.weekday().num_days_from_monday() as usize]
    )
}
pub fn render(id: &str, role: &str, d: &Desk) -> RgbImage {
    let dt = Local::now().naive_local();
    let today = dt.date();
    let clock = dt.format("%H:%M").to_string();
    let small = role == "b360";
    let (w, h) = if small { (320, 240) } else { (960, 360) };
    let mut c = Canvas::new(w, h, [245, 248, 252]);
    match id {
        "paper_tasks" => tasks(&mut c, d, small, today, &clock),
        "paper_days" => days(&mut c, d, small, today, &clock),
        "paper_shift" => shift(
            &mut c,
            d,
            small,
            (dt.hour() * 60 + dt.minute()) as i32,
            &clock,
        ),
        _ => year(&mut c, small, today, dt.time(), &clock),
    }
    c.to_rgb()
}
fn tasks(c: &mut Canvas, d: &Desk, small: bool, date: NaiveDate, clock: &str) {
    let count = d.tasks.iter().filter(|s| !s.is_empty()).count();
    let done = d.done.iter().filter(|v| **v).count();
    let pct = done as f32 / count.max(1) as f32;
    let status = if count == 0 {
        "暂无待办".to_string()
    } else if done == count {
        "全部完成".into()
    } else {
        format!("剩余 {} 项", count - done)
    };
    c.fill_rect(0., 0., 320., 360., [9, 83, 78, 255]);
    if small {
        c.stroke_circle(160., 119., 96., 12., [38, 115, 107, 255]);
        c.stroke_arc(160., 119., 96., -90., -90. + 360. * pct, 12., MINT);
        txt(
            c,
            55.,
            60.,
            210.,
            74.,
            &format!("{done} / {count}"),
            72.,
            WHITE,
            true,
        );
        txt(c, 60., 137., 200., 40., &status, 28., MINT, true);
        return;
    }
    for i in 0..6 {
        c.stroke_circle(19., 397., 79. + (i as f32) * 18., 1.5, [155, 245, 218, 52]);
    }
    txt(c, 27., 34., 260., 46., &date_text(date), 30., MINT, false);
    txt(c, 21., 81., 277., 121., clock, 119., WHITE, false);
    txt(c, 28., 235., 258., 48., &status, 30., WHITE, false);
    bar(c, 30., 300., 255., 8., pct, MINT, [91, 157, 145, 255]);
    txt(c, 361., 19., 300., 39., "待办清单", 27., GREEN, false);
    txt(c, 754., 19., 176., 39., "轻触勾选", 21., MUTE, true);
    for i in 0..3 {
        let y = 112. + i as f32 * 89.;
        line(c, 362., y - 44., 560., [211, 224, 227, 255]);
        let on = d.done[i];
        let empty = d.tasks[i].is_empty();
        if on {
            c.fill_rounded_rect(364., y - 17., 34., 34., 9., GREEN);
            c.stroke_polyline(&[(372., y), (380., y + 8.), (391., y - 8.)], 4., WHITE)
        } else {
            c.stroke_rounded_rect(
                365.,
                y - 16.,
                32.,
                32.,
                8.,
                2.5,
                if empty { [184, 199, 206, 255] } else { GREEN },
            )
        }
        txt(
            c,
            421.,
            y - 31.,
            492.,
            62.,
            if empty { "待填写" } else { &d.tasks[i] },
            35.,
            if on || empty { MUTE } else { NAVY },
            false,
        );
    }
}
fn days(c: &mut Canvas, d: &Desk, small: bool, date: NaiveDate, clock: &str) {
    let target = d.target(date);
    let diff = (target - date).num_days();
    let desc = if diff > 0 {
        "还有"
    } else if diff < 0 {
        "已过"
    } else {
        "就是今天"
    };
    let num = if diff == 0 {
        "今天".to_owned()
    } else {
        format!("{} 天", diff.unsigned_abs())
    };
    let (w, h) = if small { (320., 240.) } else { (960., 360.) };
    let sky = [35, 46, 97, 255];
    let light = [250, 231, 212, 255];
    c.fill_rect(0., 0., w, h, sky);
    for i in 0..38 {
        let x = ((i * 167 + 32) % 947) as f32 / 960. * w;
        let y = ((i * i * 57 + 24) % 238) as f32 / 360. * h;
        c.fill_circle(
            x,
            y,
            if i % 6 == 0 { 1.7 } else { 0.95 },
            [255, 239, 215, 118],
        )
    }
    let sx = if small { 277. } else { 723. };
    let sy = if small { 224. } else { 154. };
    let r = if small { 54. } else { 99. };
    for i in (1..=5).rev() {
        c.fill_circle(sx, sy, r + 11. * i as f32, [254, 146, 116, 15])
    }
    c.fill_circle(sx, sy, r, GOLD);
    let edge = if small { 235. } else { 209. };
    for (i, col) in [
        [165, 102, 135, 255],
        [101, 82, 133, 255],
        [52, 60, 110, 255],
        [27, 35, 78, 255],
    ]
    .iter()
    .enumerate()
    {
        let mut pts = vec![(0., h)];
        for n in 0..=80 {
            let x = n as f32 * w / 80.;
            let phase = n as f32 / 8. + i as f32 * 2.5;
            let wave = (phase.sin() * 20. + (phase * 0.53).cos() * 22. + (phase * 3.4).sin() * 3.)
                * (x / w).powf(1.5);
            pts.push((
                x,
                edge + 30. * i as f32 + wave + if small { 0. } else { 62. * (1. - x / w) },
            ));
        }
        pts.push((w, h));
        c.fill_polygon(&pts, *col)
    }
    if small {
        txt(c, 20., 20., 280., 43., &d.title, 30., light, true);
        txt(
            c,
            38.,
            67.,
            244.,
            34.,
            if diff == 0 { "重要日" } else { desc },
            21.,
            GOLD,
            true,
        );
        txt(c, 24., 97., 272., 83., &num, 74., WHITE, true);
        txt(
            c,
            24.,
            181.,
            216.,
            33.,
            &target.format("%Y.%m.%d").to_string(),
            25.,
            light,
            true,
        );
    } else {
        txt(c, 46., 25., 481., 69., &d.title, 48., WHITE, false);
        if diff != 0 {
            txt(c, 48., 121., 85., 59., desc, 34., GOLD, false);
        }
        txt(
            c,
            if diff == 0 { 45. } else { 144. },
            84.,
            377.,
            132.,
            &num,
            108.,
            WHITE,
            false,
        );
        txt(
            c,
            50.,
            205.,
            445.,
            42.,
            &target.format("%Y 年 %m 月 %d 日").to_string(),
            29.,
            light,
            false,
        );
        txt(
            c,
            45.,
            315.,
            400.,
            42.,
            &format!("今天  {}", date_text(date)),
            24.,
            light,
            false,
        );
        txt(c, 762., 298., 173., 48., clock, 46., WHITE, true);
    }
}
fn interval(start: i32, end: i32, now: i32) -> (i32, i32, i32) {
    let span = (end - start).rem_euclid(1440);
    let elapsed = (now - start).rem_euclid(1440);
    if elapsed < span {
        (elapsed, span - elapsed, span)
    } else if start < end && now >= end {
        (span, 0, span)
    } else {
        (0, 1440 - elapsed, span)
    }
}
fn shift(c: &mut Canvas, d: &Desk, small: bool, now: i32, clock: &str) {
    let (spent, left, total) = interval(minutes(&d.start).unwrap(), minutes(&d.end).unwrap(), now);
    let ratio = spent as f32 / total as f32;
    let active = spent > 0 && spent < total
        || spent == 0 && left == total && now == minutes(&d.start).unwrap();
    let label = if active {
        "距离下班"
    } else if left == 0 {
        "今日已下班"
    } else {
        "距离上班"
    };
    let rest = if left == 0 {
        "好好休息".into()
    } else {
        format!("{:02}:{:02}", left / 60, left % 60)
    };
    let (w, h) = if small { (320., 240.) } else { (960., 360.) };
    c.fill_rect(0., 0., w, h, [213, 242, 243, 255]);
    let orange = [241, 114, 55, 255];
    if small {
        txt(c, 15., 22., 290., 44., label, 27., GREEN, true);
        txt(c, 14., 64., 292., 94., &rest, 90., NAVY, true);
        bar(c, 34., 173., 252., 10., ratio, GREEN, [166, 210, 213, 255]);
        txt(
            c,
            12.,
            188.,
            296.,
            36.,
            &format!("{}  –  {}", d.start, d.end),
            22.,
            MUTE,
            true,
        );
        return;
    }
    // The sun follows the configured interval. The ticks cover the whole shift.
    let arch = |p: f32| {
        (
            70. + 820. * p,
            269. - 109. * (std::f32::consts::PI * p).sin(),
        )
    };
    let pts: Vec<_> = (0..=100).map(|i| arch(i as f32 / 100.)).collect();
    c.stroke_polyline(&pts, 4., [164, 205, 211, 255]);
    c.stroke_polyline(&pts[..=(ratio * 100.) as usize], 5., GREEN);
    for i in 0..=16 {
        let (x, y) = arch(i as f32 / 16.);
        c.fill_circle(
            x,
            y,
            if i % 4 == 0 { 6. } else { 3. },
            if i as f32 / 16. <= ratio {
                GREEN
            } else {
                [115, 168, 174, 255]
            },
        )
    }
    let (x, y) = arch(ratio);
    c.fill_circle(x, y, 32., [255, 223, 153, 155]);
    c.fill_circle(x, y, 22., orange);
    txt(c, 44., 21., 310., 46., label, 32., GREEN, false);
    txt(c, 40., 64., 296., 104., &rest, 101., NAVY, false);
    txt(c, 698., 25., 219., 80., clock, 75., NAVY, true);
    txt(
        c,
        688.,
        115.,
        240.,
        35.,
        &format!("已完成  {:.0}%", (ratio * 100.).floor()),
        25.,
        GREEN,
        true,
    );
    for (x, s) in [(12., &d.start), (832., &d.end)] {
        txt(c, x, 303., 116., 44., s, 32., NAVY, true)
    }
    txt(
        c,
        270.,
        280.,
        420.,
        51.,
        if active {
            "剩余时间  ·  小时 / 分钟"
        } else if left == 0 {
            "工作时段已结束"
        } else {
            "工作时段尚未开始"
        },
        24.,
        MUTE,
        true,
    );
}
fn year(c: &mut Canvas, small: bool, date: NaiveDate, time: NaiveTime, clock: &str) {
    let index = date.ordinal0();
    let total = if date.leap_year() { 366 } else { 365 };
    let fraction = time.num_seconds_from_midnight() as f32 / 86400.;
    let value = (index as f32 + fraction) / total as f32;
    let dim = [216, 225, 244, 255];
    let month_days = |m: u32| {
        (28..=31)
            .rev()
            .find(|day| NaiveDate::from_ymd_opt(date.year(), m, *day).is_some())
            .unwrap()
    };
    if small {
        txt(c, 21., 10., 277., 44., &date_text(date), 26., NAVY, false);
        let pct = [
            fraction,
            (date.weekday().num_days_from_monday() as f32 + fraction) / 7.,
            (date.day0() as f32 + fraction) / month_days(date.month()) as f32,
        ];
        for (i, title) in ["今天", "本周", "本月"].iter().enumerate() {
            let y = 58. + i as f32 * 57.;
            txt(c, 22., y, 85., 31., title, 21., MUTE, false);
            txt(
                c,
                222.,
                y,
                74.,
                31.,
                &format!("{}%", (pct[i] * 100.).floor()),
                24.,
                NAVY,
                true,
            );
            bar(
                c,
                23.,
                y + 34.,
                273.,
                9.,
                pct[i],
                [BLUE, GREEN, [190, 89, 35, 255]][i],
                dim,
            );
        }
        return;
    }
    c.fill_rect(0., 0., 284., 360., [32, 53, 124, 255]);
    txt(
        c,
        24.,
        27.,
        235.,
        48.,
        &format!("{} 年进度", date.year()),
        30.,
        WHITE,
        false,
    );
    txt(
        c,
        18.,
        81.,
        249.,
        94.,
        &format!("{:.1}%", (value * 1000.).floor() / 10.),
        85.,
        WHITE,
        false,
    );
    txt(
        c,
        25.,
        181.,
        239.,
        43.,
        &format!("今年还剩 {} 天", total - index - 1),
        25.,
        [194, 222, 255, 255],
        false,
    );
    line(c, 25., 249., 227., [106, 136, 209, 255]);
    txt(c, 25., 272., 227., 55., clock, 53., WHITE, false);
    txt(c, 314., 14., 279., 41., &date_text(date), 26., NAVY, false);
    txt(
        c,
        665.,
        15.,
        265.,
        39.,
        &format!("第 {} 周    第 {} 天", date.iso_week().week(), index + 1),
        23.,
        MUTE,
        true,
    );
    let mut n = 0;
    for m in 1..=12 {
        let y = 77. + (m - 1) as f32 * 23.;
        txt(
            c,
            303.,
            y - 11.,
            49.,
            22.,
            &format!("{m}月"),
            17.,
            if date.month() == m { BLUE } else { MUTE },
            true,
        );
        for day in 0..month_days(m) {
            let x = 365. + day as f32 * 18.6;
            let col = if n < index {
                BLUE
            } else if n == index {
                [240, 103, 37, 255]
            } else {
                dim
            };
            if n == index {
                c.stroke_circle(x, y, 8.7, 2., col)
            }
            c.fill_circle(x, y, 5.8, col);
            n += 1
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn intervals() {
        assert_eq!(interval(540, 1080, 480), (0, 60, 540));
        assert_eq!(interval(540, 1080, 810), (270, 270, 540));
        assert_eq!(interval(540, 1080, 1080), (540, 0, 540));
        assert_eq!(interval(1320, 360, 60), (180, 300, 480));
        assert_eq!(interval(1320, 360, 600), (0, 720, 480));
    }
    #[test]
    fn validate_data() {
        let mut d = Desk::default();
        let today = NaiveDate::from_ymd_opt(2028, 1, 1).unwrap();
        assert_eq!(d.target(today), today);
        d.date = "2027-02-29".into();
        assert!(d.validate().is_err());
        d.date = "2028-02-29".into();
        assert!(d.validate().is_ok());
        d.start = d.end.clone();
        assert!(d.validate().is_err());
    }
}
