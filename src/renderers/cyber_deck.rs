//! Cyber Telemetry + VK03 Customizable 6-Key Touch Stream Deck & B360 Arc Reactor Gauge.

use std::sync::Mutex;

use chrono::Local;
use image::RgbImage;
use serde::{Deserialize, Serialize};

use super::canvas::{Canvas, FontKind};
use crate::sources::telemetry::TelemetrySnapshot;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeckTile {
    pub title: String,
    pub action: String,
    pub icon: String,
    pub color: String,
}

pub fn default_deck_tiles() -> Vec<DeckTile> {
    vec![
        DeckTile {
            title: "播放/暂停".into(),
            action: "media:play_pause".into(),
            icon: "play_pause".into(),
            color: "#00dcff".into(),
        },
        DeckTile {
            title: "下一首".into(),
            action: "media:next".into(),
            icon: "next".into(),
            color: "#38ef7d".into(),
        },
        DeckTile {
            title: "一键静音".into(),
            action: "media:mute".into(),
            icon: "mute".into(),
            color: "#ffaf37".into(),
        },
        DeckTile {
            title: "视频播放".into(),
            action: "mode:video".into(),
            icon: "video".into(),
            color: "#ff50af".into(),
        },
        DeckTile {
            title: "番茄时钟".into(),
            action: "mode:clock".into(),
            icon: "music".into(),
            color: "#a56eff".into(),
        },
        DeckTile {
            title: "夜间调暗".into(),
            action: "dim:toggle".into(),
            icon: "pet".into(),
            color: "#41e1c8".into(),
        },
    ]
}

fn temp_color(temp: i32, warn: i32) -> [u8; 3] {
    if temp <= 0 {
        [0, 225, 255]
    } else if temp < warn - 17 {
        [56, 239, 125]
    } else if temp < warn {
        [255, 195, 50]
    } else {
        [255, 70, 95]
    }
}

fn hex_to_rgb(s: &str) -> [u8; 3] {
    let h = s.trim().trim_start_matches('#');
    if h.len() == 6 && h.is_ascii() {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        ) {
            return [r, g, b];
        }
    }
    [0, 220, 255]
}

fn draw_sparkline(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, vals: &[f32], rgb: [u8; 3]) {
    c.fill_rounded_rect(x, y, w, h, 6.0, [8, 13, 24, 255]);
    c.stroke_rounded_rect(x, y, w, h, 6.0, 1.0, [28, 42, 66, 255]);
    if vals.len() < 2 {
        return;
    }
    let iw = w - 8.0;
    let ih = h - 8.0;
    let n = vals.len();
    let pts: Vec<(f32, f32)> = vals
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let vx = x + 4.0 + (i as f32 / (n - 1) as f32) * iw;
            let vy = y + h - 4.0 - (v.clamp(0.0, 100.0) / 100.0) * ih;
            (vx, vy)
        })
        .collect();
    c.stroke_polyline(&pts, 2.0, [rgb[0], rgb[1], rgb[2], 255]);
}

struct DeckState {
    tiles: Vec<DeckTile>,
    flash_idx: Option<usize>,
    flash_until: f32,
}

pub struct CyberDeckRenderer {
    st: Mutex<DeckState>,
}

impl CyberDeckRenderer {
    pub fn new(tiles: Vec<DeckTile>) -> Self {
        Self {
            st: Mutex::new(DeckState {
                tiles: Self::normalize_tiles(tiles),
                flash_idx: None,
                flash_until: 0.0,
            }),
        }
    }

    pub fn normalize_tiles(src: Vec<DeckTile>) -> Vec<DeckTile> {
        let mut out = default_deck_tiles();
        for (i, t) in src.into_iter().take(6).enumerate() {
            if !t.title.is_empty() {
                out[i].title = t.title.chars().take(6).collect();
            }
            if !t.action.is_empty() {
                out[i].action = t.action.chars().take(1024).collect();
            }
            if !t.icon.is_empty() {
                out[i].icon = t.icon;
            }
            if t.color.starts_with('#')
                && t.color.len() == 7
                && t.color[1..].bytes().all(|c| c.is_ascii_hexdigit())
            {
                out[i].color = t.color;
            }
        }
        out
    }

    pub fn set_tiles(&self, tiles: Vec<DeckTile>) -> Vec<DeckTile> {
        let norm = Self::normalize_tiles(tiles);
        self.st.lock().unwrap().tiles = norm.clone();
        norm
    }

    fn tile_rect(idx: usize) -> (f32, f32, f32, f32) {
        let col = (idx % 3) as f32;
        let row = (idx / 3) as f32;
        let x0 = 492.0 + col * 150.0;
        let y0 = 72.0 + row * 134.0;
        (x0, y0, 138.0, 120.0)
    }

    pub fn hit_test_vk03(&self, nx: f32, ny: f32, now: f32) -> Option<String> {
        let px = nx * 960.0;
        let py = ny * 360.0;
        let mut s = self.st.lock().unwrap();
        for (idx, tile) in s.tiles.iter().enumerate() {
            let (x, y, w, h) = Self::tile_rect(idx);
            if px >= x && px <= x + w && py >= y && py <= y + h {
                let act = tile.action.clone();
                s.flash_idx = Some(idx);
                s.flash_until = now + 0.35;
                return Some(act);
            }
        }
        None
    }

    pub fn render_vk03(&self, tel: &TelemetrySnapshot, now: f32) -> RgbImage {
        let s = self.st.lock().unwrap();
        let mut c = Canvas::new(960, 360, [7, 11, 20]);
        c.stroke_rect(2.0, 2.0, 956.0, 356.0, 2.0, [0, 210, 255, 255]);

        let now_str = Local::now().format("%Y-%m-%d  %H:%M:%S").to_string();
        c.draw_text(
            22.0,
            14.0,
            "VALKYRIE CYBER DECK",
            26.0,
            FontKind::Tech,
            [248, 250, 255, 255],
        );
        c.draw_text(
            310.0,
            20.0,
            "实时监控 + 触控宏面板",
            17.0,
            FontKind::Cn,
            [95, 185, 225, 255],
        );
        c.draw_text(
            705.0,
            18.0,
            &now_str,
            19.0,
            FontKind::Mono,
            [215, 230, 248, 255],
        );
        c.stroke_line(20.0, 54.0, 940.0, 54.0, 2.0, [26, 42, 68, 255]);

        // CPU Box
        c.fill_rounded_rect(20.0, 72.0, 220.0, 128.0, 12.0, [13, 21, 36, 255]);
        c.stroke_rounded_rect(20.0, 72.0, 220.0, 128.0, 12.0, 2.0, [34, 58, 92, 255]);
        c.draw_text(
            34.0,
            82.0,
            "CPU 负载",
            16.0,
            FontKind::Cn,
            [120, 195, 245, 255],
        );
        c.draw_text(
            34.0,
            106.0,
            &format!("{:.0}%", tel.cpu_pct),
            34.0,
            FontKind::Tech,
            [255, 255, 255, 255],
        );
        c.draw_text(
            130.0,
            118.0,
            &format!("{:.2} GHz", tel.cpu_freq_ghz),
            15.0,
            FontKind::Tech,
            [140, 170, 205, 255],
        );
        draw_sparkline(
            &mut c,
            32.0,
            152.0,
            196.0,
            38.0,
            &tel.cpu_history,
            [0, 220, 255],
        );

        // GPU Box
        let g_col = temp_color(tel.gpu_temp, tel.warn_temp);
        c.fill_rounded_rect(252.0, 72.0, 222.0, 128.0, 12.0, [13, 21, 36, 255]);
        c.stroke_rounded_rect(252.0, 72.0, 222.0, 128.0, 12.0, 2.0, [34, 58, 92, 255]);
        let gname: String = if tel.gpu_available {
            tel.gpu_name.chars().take(18).collect()
        } else {
            "GPU".into()
        };
        c.draw_text(
            266.0,
            82.0,
            &gname,
            15.0,
            FontKind::Tech,
            [255, 165, 95, 255],
        );
        c.draw_text(
            266.0,
            106.0,
            &if tel.gpu_temp > 0 {
                format!("{}°C", tel.gpu_temp)
            } else {
                "—".into()
            },
            34.0,
            FontKind::Tech,
            [g_col[0], g_col[1], g_col[2], 255],
        );
        c.draw_text(
            374.0,
            112.0,
            &if tel.gpu_available {
                format!("{}%", tel.gpu_util)
            } else {
                "—".into()
            },
            20.0,
            FontKind::Tech,
            [245, 250, 255, 255],
        );
        c.draw_text(
            374.0,
            134.0,
            &if tel.gpu_power > 0. {
                format!("{:.0}W", tel.gpu_power)
            } else {
                "— W".into()
            },
            13.0,
            FontKind::Tech,
            [150, 175, 205, 255],
        );
        draw_sparkline(&mut c, 264.0, 152.0, 198.0, 38.0, &tel.gpu_history, g_col);

        // RAM Box
        c.fill_rounded_rect(20.0, 214.0, 220.0, 112.0, 12.0, [13, 21, 36, 255]);
        c.stroke_rounded_rect(20.0, 214.0, 220.0, 112.0, 12.0, 2.0, [34, 58, 92, 255]);
        c.draw_text(
            34.0,
            224.0,
            "内存 RAM",
            16.0,
            FontKind::Cn,
            [185, 140, 255, 255],
        );
        c.draw_text(
            34.0,
            248.0,
            &format!("{:.0}%", tel.ram_pct),
            30.0,
            FontKind::Tech,
            [255, 255, 255, 255],
        );
        c.draw_text(
            116.0,
            256.0,
            &format!("{:.1}/{:.0}G", tel.ram_used_gb, tel.ram_total_gb),
            16.0,
            FontKind::Tech,
            [155, 175, 205, 255],
        );
        c.fill_rounded_rect(34.0, 296.0, 192.0, 14.0, 5.0, [22, 32, 52, 255]);
        c.fill_rounded_rect(
            34.0,
            296.0,
            (192.0 * tel.ram_pct / 100.0).clamp(4.0, 192.0),
            14.0,
            5.0,
            [165, 95, 255, 255],
        );

        // NET Box
        c.fill_rounded_rect(252.0, 214.0, 222.0, 112.0, 12.0, [13, 21, 36, 255]);
        c.stroke_rounded_rect(252.0, 214.0, 222.0, 112.0, 12.0, 2.0, [34, 58, 92, 255]);
        c.draw_text(
            266.0,
            224.0,
            "网络吞吐",
            16.0,
            FontKind::Cn,
            [70, 235, 165, 255],
        );
        let down_s = if tel.net_down_kbps >= 1024.0 {
            format!("{:.2} MB/s", tel.net_down_kbps / 1024.0)
        } else {
            format!("{:.0} KB/s", tel.net_down_kbps)
        };
        let up_s = if tel.net_up_kbps >= 1024.0 {
            format!("{:.2} MB/s", tel.net_up_kbps / 1024.0)
        } else {
            format!("{:.0} KB/s", tel.net_up_kbps)
        };
        c.icon_arrow(276.0, 267.0, 12.0, "down", [56, 239, 125]);
        c.draw_text(
            290.0,
            254.0,
            &down_s,
            22.0,
            FontKind::Tech,
            [56, 239, 125, 255],
        );
        c.icon_arrow(276.0, 300.0, 12.0, "up", [95, 185, 255]);
        c.draw_text(
            290.0,
            288.0,
            &up_s,
            20.0,
            FontKind::Tech,
            [95, 185, 255, 255],
        );

        // 6-Key Customizable Touch Stream Deck
        for (idx, tile) in s.tiles.iter().enumerate() {
            let (x, y, w, h) = Self::tile_rect(idx);
            let accent = hex_to_rgb(&tile.color);
            let flashing = s.flash_idx == Some(idx) && now < s.flash_until;
            let fill_c = if flashing {
                [accent[0], accent[1], accent[2], 255]
            } else {
                [16, 25, 42, 255]
            };
            let out_c = if flashing {
                [255, 255, 255, 255]
            } else {
                [accent[0], accent[1], accent[2], 255]
            };
            c.fill_rounded_rect(x, y, w, h, 14.0, fill_c);
            c.stroke_rounded_rect(x, y, w, h, 14.0, 2.0, out_c);
            c.fill_rounded_rect(
                x + 16.0,
                y + 8.0,
                w - 32.0,
                5.0,
                2.0,
                if flashing {
                    [255, 255, 255, 255]
                } else {
                    [accent[0], accent[1], accent[2], 255]
                },
            );

            let cx = x + w * 0.5;
            let icy = y + 48.0;
            let ic_col = if flashing {
                [10, 14, 24]
            } else {
                [245, 250, 255]
            };
            match tile.icon.as_str() {
                "play_pause" => c.icon_play_pause(cx, icy, 30.0, ic_col),
                "next" => c.icon_next(cx, icy, 28.0, ic_col),
                "mute" => c.icon_mute(cx, icy, 28.0, ic_col),
                "video" => c.icon_video(cx, icy, 30.0, ic_col),
                "music" => c.icon_music_note(cx, icy, 28.0, ic_col),
                _ => c.icon_pet(cx, icy, 30.0, ic_col),
            }
            let lbl: String = tile.title.chars().take(6).collect();
            c.draw_text_centered(
                cx,
                y + 92.0,
                &lbl,
                18.0,
                FontKind::Cn,
                if flashing {
                    [10, 14, 24, 255]
                } else {
                    [220, 235, 250, 255]
                },
            );
        }

        c.to_rgb()
    }

    pub fn render_b360(&self, tel: &TelemetrySnapshot) -> RgbImage {
        let mut c = Canvas::new(320, 240, [7, 10, 18]);
        let g_col = temp_color(tel.gpu_temp, tel.warn_temp);
        let g_rgba = [g_col[0], g_col[1], g_col[2], 255];
        c.stroke_rect(2.0, 2.0, 316.0, 236.0, 2.0, g_rgba);

        let (cx, cy, r) = (160.0f32, 118.0f32, 82.0f32);
        c.stroke_arc(cx, cy, r, 135.0, 405.0, 13.0, [24, 36, 56, 255]);
        let temp_ratio = if tel.gpu_temp > 0 {
            ((tel.gpu_temp as f32 - 25.0) / 65.0).clamp(0.05, 1.0)
        } else {
            (tel.cpu_pct / 100.0).clamp(0.05, 1.0)
        };
        c.stroke_arc(cx, cy, r, 135.0, 135.0 + 270.0 * temp_ratio, 13.0, g_rgba);

        let r2 = 64.0f32;
        c.stroke_arc(cx, cy, r2, 135.0, 405.0, 6.0, [18, 28, 46, 255]);
        c.stroke_arc(
            cx,
            cy,
            r2,
            135.0,
            135.0 + 270.0 * (tel.cpu_pct / 100.0).clamp(0.02, 1.0),
            6.0,
            [0, 220, 255, 255],
        );

        if tel.gpu_temp > 0 {
            c.draw_text_centered(
                cx,
                cy - 12.0,
                &if tel.gpu_temp > 0 {
                    format!("{}°C", tel.gpu_temp)
                } else {
                    "—".into()
                },
                42.0,
                FontKind::Tech,
                [255, 255, 255, 255],
            );
            c.draw_text_centered(
                cx,
                cy + 28.0,
                &format!("GPU {}%", tel.gpu_util),
                18.0,
                FontKind::Tech,
                g_rgba,
            );
        } else {
            c.draw_text_centered(
                cx,
                cy - 12.0,
                &format!("{:.0}%", tel.cpu_pct),
                42.0,
                FontKind::Tech,
                [255, 255, 255, 255],
            );
            c.draw_text_centered(
                cx,
                cy + 28.0,
                "CPU",
                18.0,
                FontKind::Tech,
                [0, 220, 255, 255],
            );
        }

        let now_str = Local::now().format("%H:%M").to_string();
        c.draw_text(
            14.0,
            10.0,
            &format!("CPU {:.0}%", tel.cpu_pct),
            17.0,
            FontKind::Tech,
            [0, 220, 255, 255],
        );
        c.draw_text(
            250.0,
            10.0,
            &now_str,
            17.0,
            FontKind::Tech,
            [200, 215, 235, 255],
        );
        c.draw_text_centered(
            160.0,
            216.0,
            "COOLING CORE",
            15.0,
            FontKind::Tech,
            [120, 150, 185, 255],
        );
        c.to_rgb()
    }
}
