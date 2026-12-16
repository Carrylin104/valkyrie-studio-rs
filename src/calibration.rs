//! Infer screen orientation from three non-collinear raw touch samples.
//! Scale and translation cancel out. No hardware settings or firmware are changed.
use crate::driver::touch::TouchEvent;
use crate::renderers::canvas::{Canvas, FontKind};
use image::RgbImage;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Calibration {
    active: Option<Instant>,
    last: Option<Instant>,
    points: Vec<[i32; 2]>,
    message: String,
}

fn orientation(p: &[[i32; 2]]) -> Option<(bool, bool, bool)> {
    if p.len() != 3 {
        return None;
    }
    let dx = [p[1][0] - p[0][0], p[1][1] - p[0][1]];
    let dy = [p[2][0] - p[0][0], p[2][1] - p[0][1]];
    let swap = dx[0].abs() + dy[1].abs() < dx[1].abs() + dy[0].abs();
    let i = usize::from(swap);
    let j = 1 - i;
    if dx[i].abs() < 80
        || dy[j].abs() < 80
        || dx[j].abs() * 3 > dy[j].abs()
        || dy[i].abs() * 3 > dx[i].abs()
    {
        return None;
    }
    Some((swap, dx[i] < 0, dy[j] < 0))
}

impl Calibration {
    pub fn start(&mut self) {
        self.active = Some(Instant::now());
        self.points.clear();
        self.last = None;
        self.message.clear();
    }
    pub fn cancel(&mut self) {
        self.active = None;
        self.points.clear();
    }
    pub(crate) fn active(&mut self) -> bool {
        if self
            .active
            .is_some_and(|t| t.elapsed() > Duration::from_secs(60))
        {
            self.cancel();
            self.message = "校准已超时，原设置未变更".into();
        }
        self.active.is_some()
    }
    pub fn receive(&mut self, ev: &TouchEvent) -> bool {
        if !self.active() {
            return false;
        }
        if ev.kind == "down"
            && self.points.len() < 3
            && self
                .last
                .is_none_or(|v| v.elapsed() > Duration::from_millis(240))
        {
            self.points.push([ev.raw_x as i32, ev.raw_y as i32]);
            self.last = Some(Instant::now());
            self.message.clear();
            if self.points.len() == 3 && orientation(&self.points).is_none() {
                self.message = "采样位置相距太近，请从左上角重新开始".into();
                self.points.clear();
            }
        }
        true
    }
    pub fn patch(&mut self) -> Option<Value> {
        if !self.active() {
            return None;
        }
        let (swap, x, y) = orientation(&self.points)?;
        self.cancel();
        Some(json!({"touch_swap_xy":swap,"touch_invert_x":x,"touch_invert_y":y}))
    }
    pub fn status(&mut self) -> Value {
        let active = self.active();
        let ready = active && self.points.len() == 3;
        let message = if !self.message.is_empty() {
            self.message.clone()
        } else if ready {
            "采样完成，点击「应用校准」保存方向。".into()
        } else if active {
            format!(
                "第 {} / 3 步，请轻触实屏{}的圆心",
                self.points.len() + 1,
                ["左上角", "右上角", "左下角"][self.points.len()]
            )
        } else {
            "校准已结束".into()
        };
        json!({"ok":true,"active":active,"ready":ready,"message":message})
    }
    pub fn frame(&mut self) -> Option<RgbImage> {
        if !self.active() {
            return None;
        }
        let mut c = Canvas::new(960, 360, [8, 18, 35]);
        let idx = self.points.len();
        for (i, (x, y)) in [(99., 63.), (861., 63.), (99., 297.)]
            .into_iter()
            .enumerate()
        {
            let color = if i == idx {
                [96, 223, 255, 255]
            } else if i < idx {
                [91, 225, 172, 255]
            } else {
                [83, 102, 132, 255]
            };
            if i == idx {
                c.stroke_circle(x, y, 35., 2., color);
            }
            c.stroke_circle(x, y, 22., 3., color);
            c.fill_circle(x, y, 6., color);
        }
        let caption = if idx == 3 {
            "采样完成，请在控制台确认".into()
        } else {
            format!("轻触亮起的圆心    {} / 3", idx + 1)
        };
        c.draw_text_centered(
            480.,
            180.,
            &caption,
            36.,
            FontKind::Cn,
            [241, 248, 255, 255],
        );
        Some(c.to_rgb())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_eight_orientations() {
        for swap in [false, true] {
            for x in [false, true] {
                for y in [false, true] {
                    let points = [[100, 60], [860, 60], [100, 300]].map(|[a, b]| {
                        let a = if x { 960 - a } else { a };
                        let b = if y { 360 - b } else { b };
                        if swap {
                            [b, a]
                        } else {
                            [a, b]
                        }
                    });
                    assert_eq!(orientation(&points), Some((swap, x, y)));
                }
            }
        }
        assert_eq!(orientation(&[[10, 10], [10, 15], [12, 10]]), None);
    }
}
