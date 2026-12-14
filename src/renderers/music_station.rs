//! Cyber Music Station renderer: VK03 32-band FFT + album art + touch controls, B360 rotating vinyl.

use std::f32::consts::TAU;
use std::sync::Mutex;

use image::{imageops, RgbImage};

use super::canvas::{Canvas, FontKind};
use crate::sources::audio::AudioSnapshot;
use crate::sources::media_player::resize_cover;

fn fmt_time(sec: f64) -> String {
    let s = sec.max(0.0) as u64;
    format!("{:02}:{:02}", s / 60, s % 60)
}

fn bar_color(idx: usize, total: usize, ratio: f32) -> [u8; 3] {
    let u = idx as f32 / total.saturating_sub(1).max(1) as f32;
    let (r, g, b) = if u < 0.5 {
        let k = u * 2.0;
        (80.0 * k, 235.0 - 105.0 * k, 255.0)
    } else {
        let k = (u - 0.5) * 2.0;
        (80.0 + 175.0 * k, 130.0 - 70.0 * k, 255.0 - 65.0 * k)
    };
    let boost = 0.72 + 0.28 * ratio;
    [
        (r * boost).min(255.0) as u8,
        (g * boost).min(255.0) as u8,
        (b * boost).min(255.0) as u8,
    ]
}

struct TouchButton {
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    action: &'static str,
    icon: &'static str,
    label: &'static str,
    sub: &'static str,
}

const BUTTONS: &[TouchButton] = &[
    TouchButton {
        x1: 742.0,
        y1: 34.0,
        x2: 940.0,
        y2: 102.0,
        action: "media:play_pause",
        icon: "play_pause",
        label: "播放 / 暂停",
        sub: "PLAY / PAUSE",
    },
    TouchButton {
        x1: 742.0,
        y1: 114.0,
        x2: 836.0,
        y2: 198.0,
        action: "media:prev",
        icon: "prev",
        label: "",
        sub: "上一首",
    },
    TouchButton {
        x1: 846.0,
        y1: 114.0,
        x2: 940.0,
        y2: 198.0,
        action: "media:next",
        icon: "next",
        label: "",
        sub: "下一首",
    },
    TouchButton {
        x1: 742.0,
        y1: 210.0,
        x2: 836.0,
        y2: 294.0,
        action: "media:mute",
        icon: "mute",
        label: "",
        sub: "静音",
    },
    TouchButton {
        x1: 846.0,
        y1: 210.0,
        x2: 940.0,
        y2: 294.0,
        action: "mode:next",
        icon: "mode",
        label: "",
        sub: "切模式",
    },
];

struct MusicState {
    vinyl_angle: f32,
    last_t: f32,
    cached_thumb_id: u64,
    bg_vk: Option<RgbImage>,
    art_vk: Option<RgbImage>,
    art_b360: Option<RgbImage>,
    flash_action: String,
    flash_until: f32,
}

pub struct MusicStationRenderer {
    st: Mutex<MusicState>,
}

impl MusicStationRenderer {
    pub fn new() -> Self {
        Self {
            st: Mutex::new(MusicState {
                vinyl_angle: 0.0,
                last_t: 0.0,
                cached_thumb_id: 0,
                bg_vk: None,
                art_vk: None,
                art_b360: None,
                flash_action: String::new(),
                flash_until: 0.0,
            }),
        }
    }

    pub fn hit_test_vk03(&self, nx: f32, ny: f32, now: f32) -> Option<String> {
        let px = nx * 960.0;
        let py = ny * 360.0;
        let mut s = self.st.lock().unwrap();
        for b in BUTTONS {
            if px >= b.x1 && px <= b.x2 && py >= b.y1 && py <= b.y2 {
                s.flash_action = b.action.to_string();
                s.flash_until = now + 0.35;
                return Some(b.action.to_string());
            }
        }
        if (20.0..=245.0).contains(&px) && (40.0..=310.0).contains(&py) {
            s.flash_action = "media:play_pause".into();
            s.flash_until = now + 0.35;
            return Some("media:play_pause".into());
        }
        None
    }

    fn sync_art(s: &mut MusicState, media: &AudioSnapshot) {
        if media.thumb_id == s.cached_thumb_id && (media.thumb_id == 0 || s.art_vk.is_some()) {
            return;
        }
        s.cached_thumb_id = media.thumb_id;
        let Some(ref thumb) = media.thumbnail else {
            s.bg_vk = None;
            s.art_vk = None;
            s.art_b360 = None;
            return;
        };

        let mut bg = resize_cover(thumb, 960, 360);
        bg = imageops::blur(&bg, 14.0);
        for p in bg.pixels_mut() {
            p[0] = ((p[0] as u32 * 24) / 100) as u8;
            p[1] = ((p[1] as u32 * 24) / 100) as u8;
            p[2] = ((p[2] as u32 * 24) / 100) as u8;
        }
        s.bg_vk = Some(bg);
        s.art_vk = Some(resize_cover(thumb, 204, 204));
        s.art_b360 = Some(resize_cover(thumb, 112, 112));
    }

    pub fn render_vk03(&self, media: &AudioSnapshot, now: f32, skin: &str) -> RgbImage {
        let mut s = self.st.lock().unwrap();
        Self::sync_art(&mut s, media);

        let mut c = match &s.bg_vk {
            Some(bg) => Canvas::from_rgb(bg),
            None => Canvas::new(960, 360, [9, 13, 24]),
        };

        let m = &media.public;
        let bass = m.bass;
        let accent = m.accent_rgb;
        let boost = 0.78 + 0.22 * bass;
        let border_c = [
            ((accent[0] as f32) * boost).min(255.0) as u8,
            ((accent[1] as f32) * boost).min(255.0) as u8,
            ((accent[2] as f32) * boost).min(255.0) as u8,
            255,
        ];
        c.stroke_rect(2.0, 2.0, 956.0, 356.0, 2.0, border_c);

        // Left album art card
        c.fill_rounded_rect(18.0, 22.0, 236.0, 316.0, 16.0, [14, 20, 34, 238]);
        c.stroke_rounded_rect(18.0, 22.0, 236.0, 316.0, 16.0, 2.0, [36, 56, 88, 255]);

        if let Some(ref art) = s.art_vk {
            let pad = bass * 4.0;
            let ring_c = if m.status == "PLAYING" {
                [0, 230, 255, 255]
            } else {
                [90, 110, 140, 255]
            };
            c.stroke_rounded_rect(
                34.0 - pad,
                38.0 - pad,
                204.0 + pad * 2.0,
                204.0 + pad * 2.0,
                14.0,
                3.0,
                ring_c,
            );
            c.blit_rgb(art, 34, 38);
        } else {
            let (cx, cy) = (136.0, 140.0);
            for (rr, col) in [
                (86.0, [22, 34, 58, 255]),
                (72.0, [0, 195, 255, 255]),
                (52.0, [16, 22, 38, 255]),
                (28.0, [255, 65, 175, 255]),
            ] {
                c.stroke_circle(cx, cy, rr, 4.0, col);
            }
            c.icon_music_note(cx, cy, 36.0, [245, 250, 255]);
        }

        // Status pill
        let (badge_bg, badge_fg, badge_txt) = if m.wasapi_live {
            (
                [18, 70, 48, 255],
                [64, 245, 145, 255],
                "● WASAPI 实时频谱".to_string(),
            )
        } else if m.status == "PLAYING" {
            (
                [24, 48, 74, 255],
                [100, 220, 255, 255],
                "● PLAYING".to_string(),
            )
        } else {
            (
                [28, 38, 62, 255],
                [140, 195, 240, 255],
                "○ 待机律动".to_string(),
            )
        };
        c.fill_rounded_rect(32.0, 260.0, 208.0, 34.0, 8.0, badge_bg);
        c.stroke_rounded_rect(32.0, 260.0, 208.0, 34.0, 8.0, 1.2, badge_fg);
        c.draw_text(44.0, 268.0, &badge_txt, 16.0, FontKind::Cn, badge_fg);

        let app_short: String = m.app.chars().take(18).collect();
        c.draw_text(
            34.0,
            304.0,
            &format!("来源: {app_short}"),
            15.0,
            FontKind::Cn,
            [135, 155, 185, 255],
        );

        // Center panel: Title + 32-band FFT + progress bar
        c.fill_rounded_rect(270.0, 22.0, 454.0, 316.0, 16.0, [11, 17, 30, 238]);
        c.stroke_rounded_rect(270.0, 22.0, 454.0, 316.0, 16.0, 2.0, [34, 52, 82, 255]);

        let title_chars: Vec<char> = m.title.chars().collect();
        let show_title = if title_chars.len() > 16 {
            let mut padded = title_chars;
            padded.extend("     ✦     ".chars());
            let shift = ((now * 3.0) as usize) % padded.len();
            (0..18)
                .map(|k| padded[(shift + k) % padded.len()])
                .collect()
        } else {
            m.title.clone()
        };
        c.draw_text(
            290.0,
            34.0,
            &show_title,
            26.0,
            FontKind::Cn,
            [248, 250, 255, 255],
        );
        let artist_short: String = m.artist.chars().take(28).collect();
        c.draw_text(
            290.0,
            72.0,
            &artist_short,
            18.0,
            FontKind::Cn,
            [130, 195, 245, 255],
        );

        // Spectrum area
        let (sx0, sy0, sw, sh) = (288.0f32, 114.0f32, 418.0f32, 162.0f32);
        c.fill_rounded_rect(
            sx0 - 6.0,
            sy0 - 4.0,
            sw + 12.0,
            sh + 10.0,
            10.0,
            [7, 11, 21, 255],
        );
        let n = m.bands.len().min(32).max(1);
        let step = sw / n as f32;
        let bw = (step - 4.0).max(4.0);

        match skin {
            "lyrics" => {
                let current = if !m.has_lyrics {
                    "为当前曲目导入 LRC 歌词"
                } else if m.lyrics[0].is_empty() {
                    "♪"
                } else {
                    m.lyrics[0].as_str()
                };
                for (line, y, size, col) in [
                    (current, 176., 29., [138, 237, 255, 255]),
                    (m.lyrics[1].as_str(), 225., 20., [147, 171, 205, 255]),
                ] {
                    let width = c.measure_text(line, 100., FontKind::Cn).0.max(1.);
                    c.draw_text_centered(
                        497.,
                        y,
                        line,
                        (40000. / width).min(size),
                        FontKind::Cn,
                        col,
                    );
                }
            }
            "mirror" => {
                let mid_y = sy0 + sh * 0.5;
                c.stroke_line(sx0, mid_y, sx0 + sw, mid_y, 1.0, [25, 42, 68, 255]);
                for i in 0..n {
                    let v = m.bands[i].clamp(0.04, 1.0);
                    let half = v * (sh * 0.5 - 6.0);
                    let bx = sx0 + i as f32 * step + 2.0;
                    let rgb = bar_color(i, n, v);
                    c.fill_rounded_rect(
                        bx,
                        mid_y - half,
                        bw,
                        half * 2.0,
                        3.0,
                        [rgb[0], rgb[1], rgb[2], 255],
                    );
                }
            }
            "wave" => {
                let mid_y = sy0 + sh * 0.5;
                let mut up = Vec::with_capacity(n);
                let mut dn = Vec::with_capacity(n);
                for i in 0..n {
                    let v = m.bands[i].clamp(0.03, 1.0);
                    let px = sx0 + i as f32 * step + step * 0.5;
                    let amp = v * (sh * 0.44);
                    up.push((px, mid_y - amp));
                    dn.push((px, mid_y + amp));
                }
                for i in (0..n).step_by(2) {
                    c.stroke_line(up[i].0, up[i].1, dn[i].0, dn[i].1, 1.2, [40, 85, 130, 200]);
                }
                c.stroke_polyline(&up, 3.5, [0, 235, 255, 255]);
                c.stroke_polyline(&dn, 3.0, [255, 70, 175, 255]);
            }
            _ => {
                for i in 0..n {
                    let v = m.bands[i].clamp(0.03, 1.0);
                    let pk = m.peaks.get(i).copied().unwrap_or(v).clamp(v, 1.0);
                    let bh = v * (sh - 10.0);
                    let bx = sx0 + i as f32 * step + 2.0;
                    let by = sy0 + sh - bh;
                    let rgb = bar_color(i, n, v);
                    c.fill_rounded_rect(bx, by, bw, bh, 2.0, [rgb[0], rgb[1], rgb[2], 255]);
                    let py_dot = (sy0 + sh - pk * (sh - 10.0) - 4.0).max(sy0);
                    c.fill_rect(bx, py_dot, bw, 3.0, [240, 248, 255, 255]);
                }
            }
        }

        // Progress bar
        let ratio = if m.duration > 0.0 {
            (m.position / m.duration).clamp(0.0, 1.0) as f32
        } else if m.status == "PLAYING" {
            (now * 0.04).fract()
        } else {
            0.0
        };
        c.fill_rounded_rect(290.0, 300.0, 414.0, 8.0, 4.0, [28, 40, 62, 255]);
        if ratio > 0.005 {
            c.fill_rounded_rect(290.0, 300.0, 414.0 * ratio, 8.0, 4.0, [0, 225, 255, 255]);
        }
        c.draw_text(
            290.0,
            312.0,
            &fmt_time(m.position),
            14.0,
            FontKind::Mono,
            [150, 175, 205, 255],
        );
        let dur_txt = if m.duration > 0.0 {
            fmt_time(m.duration)
        } else {
            "--:--".into()
        };
        c.draw_text(
            660.0,
            312.0,
            &dur_txt,
            14.0,
            FontKind::Mono,
            [150, 175, 205, 255],
        );

        // Right touch controls
        c.draw_text(
            748.0,
            10.0,
            "VK03 触控区",
            14.0,
            FontKind::Cn,
            [100, 190, 230, 255],
        );
        for b in BUTTONS {
            let flashing = s.flash_action == b.action && now < s.flash_until;
            let bg_c = if flashing {
                [0, 145, 195, 255]
            } else {
                [18, 28, 46, 255]
            };
            let out_c = if flashing {
                [255, 255, 255, 255]
            } else if b.action == "media:play_pause" {
                [0, 210, 255, 255]
            } else {
                [55, 85, 130, 255]
            };
            c.fill_rounded_rect(b.x1, b.y1, b.x2 - b.x1, b.y2 - b.y1, 12.0, bg_c);
            c.stroke_rounded_rect(b.x1, b.y1, b.x2 - b.x1, b.y2 - b.y1, 12.0, 2.0, out_c);

            if b.icon == "play_pause" {
                let ic = if flashing {
                    [255, 255, 255]
                } else {
                    [0, 230, 255]
                };
                c.icon_play_pause(b.x1 + 32.0, (b.y1 + b.y2) * 0.5, 24.0, ic);
                c.draw_text(
                    b.x1 + 58.0,
                    b.y1 + 14.0,
                    b.label,
                    20.0,
                    FontKind::Cn,
                    [255, 255, 255, 255],
                );
                c.draw_text(
                    b.x1 + 58.0,
                    b.y1 + 43.0,
                    b.sub,
                    12.0,
                    FontKind::Tech,
                    [145, 215, 245, 255],
                );
            } else {
                let cx = (b.x1 + b.x2) * 0.5;
                let icy = b.y1 + 31.0;
                match b.icon {
                    "prev" => c.icon_prev(cx, icy, 24.0, [255, 255, 255]),
                    "next" => c.icon_next(cx, icy, 24.0, [255, 255, 255]),
                    "mute" => c.icon_mute(
                        cx,
                        icy,
                        24.0,
                        if flashing {
                            [255, 255, 255]
                        } else {
                            [255, 175, 75]
                        },
                    ),
                    _ => c.icon_grid(
                        cx,
                        icy,
                        22.0,
                        if flashing {
                            [255, 255, 255]
                        } else {
                            [0, 225, 255]
                        },
                    ),
                }
                c.draw_text_centered(
                    cx,
                    b.y1 + 65.0,
                    b.sub,
                    15.0,
                    FontKind::Cn,
                    [175, 208, 240, 255],
                );
            }
        }
        c.draw_text(
            744.0,
            308.0,
            "轻触屏幕直接切歌",
            15.0,
            FontKind::Cn,
            [115, 145, 180, 255],
        );

        c.to_rgb()
    }

    pub fn render_b360(&self, media: &AudioSnapshot, now: f32) -> RgbImage {
        let mut s = self.st.lock().unwrap();
        let dt = if s.last_t > 0.0 {
            (now - s.last_t).clamp(0.0, 0.2)
        } else {
            0.04
        };
        s.last_t = now;
        Self::sync_art(&mut s, media);

        let m = &media.public;
        let bass = m.bass;
        let playing = m.status == "PLAYING" || m.wasapi_live;
        if playing {
            s.vinyl_angle = (s.vinyl_angle - dt * (48.0 + bass * 42.0)).rem_euclid(360.0);
        }

        let mut c = Canvas::new(320, 240, [8, 11, 20]);
        let (cx, cy) = (160.0f32, 108.0f32);

        let base_r = 84.0 + bass * 8.0;
        c.stroke_circle(cx, cy, base_r + 4.0, 2.0, [0, 220, 255, 255]);

        let num_ticks = 24usize;
        for i in 0..num_ticks {
            let ang = (i as f32 / num_ticks as f32) * TAU + s.vinyl_angle * 0.015;
            let bv = m
                .bands
                .get(i % m.bands.len().max(1))
                .copied()
                .unwrap_or(0.05);
            let r0 = 86.0;
            let r1 = 88.0 + bv * 22.0;
            let rgb = bar_color(i, num_ticks, bv);
            c.stroke_line(
                cx + ang.cos() * r0,
                cy + ang.sin() * r0,
                cx + ang.cos() * r1,
                cy + ang.sin() * r1,
                3.0,
                [rgb[0], rgb[1], rgb[2], 255],
            );
        }

        // Vinyl body + grooves
        c.fill_circle(cx, cy, 80.0, [18, 20, 26, 255]);
        c.stroke_circle(cx, cy, 80.0, 2.0, [60, 72, 92, 255]);
        for gr in [72.0, 64.0, 56.0] {
            c.stroke_circle(cx, cy, gr, 1.0, [36, 42, 54, 255]);
        }

        if let Some(ref art) = s.art_b360 {
            c.blit_circle_rotated(art, cx as i32, cy as i32, 50, s.vinyl_angle);
        } else {
            c.fill_circle(cx, cy, 44.0, [255, 65, 160, 255]);
            c.stroke_circle(cx, cy, 44.0, 2.0, [255, 220, 240, 255]);
            let rad = (-s.vinyl_angle).to_radians();
            c.fill_circle(
                cx + rad.cos() * 26.0,
                cy + rad.sin() * 26.0,
                6.0,
                [0, 235, 255, 255],
            );
        }

        // Spindle hole
        c.fill_circle(cx, cy, 8.0, [10, 12, 18, 255]);
        c.stroke_circle(cx, cy, 8.0, 2.0, [160, 180, 205, 255]);

        // Tonearm
        let arm_ang: f32 = if playing { -0.35 } else { -0.68 };
        let (ax0, ay0) = (282.0f32, 24.0f32);
        let ax1 = ax0 + arm_ang.sin() * 95.0;
        let ay1 = ay0 + arm_ang.cos() * 95.0;
        c.fill_circle(ax0, ay0, 9.0, [150, 170, 200, 255]);
        c.stroke_line(ax0, ay0, ax1, ay1, 4.0, [210, 225, 245, 255]);

        // Bottom scrolling title
        let title_chars: Vec<char> = m.title.chars().collect();
        let show_t = if title_chars.len() > 14 {
            let mut padded = title_chars;
            padded.extend("   ✦   ".chars());
            let shift = ((now * 2.8) as usize) % padded.len();
            (0..15)
                .map(|k| padded[(shift + k) % padded.len()])
                .collect()
        } else if m.title.is_empty() {
            "CYBER VINYL".into()
        } else {
            m.title.clone()
        };
        c.fill_rounded_rect(8.0, 204.0, 304.0, 30.0, 8.0, [14, 22, 38, 255]);
        c.stroke_rounded_rect(8.0, 204.0, 304.0, 30.0, 8.0, 1.2, [38, 62, 98, 255]);
        c.draw_text(
            18.0,
            210.0,
            &show_t,
            17.0,
            FontKind::Cn,
            [245, 250, 255, 255],
        );

        c.to_rgb()
    }
}
