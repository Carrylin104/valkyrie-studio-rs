//! Dual-screen gallery with shared and B360-only designs, live utilities and custom uploads.
//! with Ken Burns smooth drift, themed ambient particles, audio beat reactivity, and glass HUD.

use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use image::{imageops, RgbImage};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};

use super::canvas::Canvas;
use super::overlays::draw_hud_on_canvas;
use crate::paths::{app_paths, BUILTIN_WALLPAPERS};
use crate::sources::audio::AudioSnapshot;
use crate::sources::media_player::resize_cover;
use crate::sources::telemetry::TelemetrySnapshot;

pub const VALID_WALLPAPER_FX: &[&str] = &["ambient", "kenburns", "audio", "static"];

#[derive(Debug, Clone, Deserialize)]
struct CatalogItem {
    id: String,
    name: String,
    tag: String,
    particle: String,
    accent: String,
    vk03_file: String,
    b360_file: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct WallpaperEntry {
    pub id: String,
    pub name: String,
    pub tag: String,
    pub particle: String,
    pub accent: String,
    pub thumb_url: String,
    pub builtin: bool,
    pub animated: bool,
    #[serde(skip)]
    pub vk03_file: String,
    #[serde(skip)]
    pub b360_file: String,
    #[serde(skip)]
    pub custom_path: Option<PathBuf>,
}

#[derive(Clone, Copy)]
struct Particle {
    x: f32,
    y: f32,
    r: f32,
    phase: f32,
    speed: f32,
}

struct WallpaperCache {
    catalog: Vec<WallpaperEntry>,
    images: HashMap<(String, String), Arc<RgbImage>>,
}

pub struct LiveWallpaperRenderer {
    pub papers: super::desk::Papers,
    cache: Mutex<WallpaperCache>,
    art: super::art::ArtCache,
    particles_vk: Vec<Particle>,
    particles_b: Vec<Particle>,
}

pub(crate) fn find_embedded_bytes(filename: &str) -> Option<&'static [u8]> {
    BUILTIN_WALLPAPERS
        .iter()
        .find(|(name, _)| *name == filename)
        .map(|(_, bytes)| *bytes)
}

impl LiveWallpaperRenderer {
    pub fn new() -> Self {
        let mut rng = StdRng::seed_from_u64(2026);
        let particles_vk = (0..52)
            .map(|_| Particle {
                x: rng.gen_range(0.0..960.0),
                y: rng.gen_range(0.0..360.0),
                r: rng.gen_range(1.5..4.2),
                phase: rng.gen_range(0.0..TAU),
                speed: rng.gen_range(0.6..1.8),
            })
            .collect();
        let particles_b = (0..24)
            .map(|_| Particle {
                x: rng.gen_range(0.0..320.0),
                y: rng.gen_range(0.0..240.0),
                r: rng.gen_range(1.2..3.2),
                phase: rng.gen_range(0.0..TAU),
                speed: rng.gen_range(0.6..1.8),
            })
            .collect();

        let renderer = Self {
            papers: super::desk::Papers::default(),
            art: super::art::ArtCache::default(),
            cache: Mutex::new(WallpaperCache {
                catalog: Vec::new(),
                images: HashMap::new(),
            }),
            particles_vk,
            particles_b,
        };
        renderer.reload_catalog();
        renderer
    }

    pub fn reload_catalog(&self) -> Vec<WallpaperEntry> {
        let mut items = Vec::new();
        let mut seen = HashSet::new();

        // 1. Built-in embedded catalog (always available, zero missing files)
        if let Some(cat_bytes) = find_embedded_bytes("catalog.json") {
            if let Ok(parsed) = serde_json::from_slice::<Vec<CatalogItem>>(cat_bytes) {
                for it in parsed {
                    if it.id.is_empty() || seen.contains(&it.id) {
                        continue;
                    }
                    seen.insert(it.id.clone());
                    items.push(WallpaperEntry {
                        thumb_url: format!("/api/wallpapers/{}/thumb", it.id),
                        id: it.id,
                        name: it.name,
                        tag: it.tag,
                        particle: it.particle,
                        accent: it.accent,
                        builtin: true,
                        animated: false,
                        vk03_file: it.vk03_file,
                        b360_file: it.b360_file,
                        custom_path: None,
                    });
                }
            }
        }

        for &(id, name, style) in super::b360::PRINTS
            .iter()
            .chain(super::b360::ART)
            .chain(super::b360::METERS)
        {
            let meter = super::b360::meter(id);
            items.push(WallpaperEntry {
                thumb_url: format!("/api/wallpapers/{id}/thumb"),
                id: id.into(),
                name: name.into(),
                tag: if meter {
                    style.into()
                } else if id.starts_with("b360_print_") {
                    "B360 版画".into()
                } else {
                    "B360 插画".into()
                },
                particle: if meter { "none".into() } else { style.into() },
                accent: "#68e1dc".into(),
                builtin: true,
                animated: false,
                vk03_file: String::new(),
                b360_file: String::new(),
                custom_path: None,
            });
        }

        // 2. Custom uploaded wallpapers in %LOCALAPPDATA%\ValkyrieDualStudio\wallpapers\custom
        let custom_dir = &app_paths().custom_wallpapers_dir;
        if let Ok(rd) = fs::read_dir(custom_dir) {
            let mut files: Vec<(std::time::SystemTime, PathBuf)> = rd
                .flatten()
                .filter_map(|e| {
                    let p = e.path();
                    if !p.is_file() {
                        return None;
                    }
                    let ext = p.extension()?.to_str()?.to_ascii_lowercase();
                    if !matches!(
                        ext.as_str(),
                        "jpg" | "jpeg" | "png" | "webp" | "bmp" | "gif"
                    ) {
                        return None;
                    }
                    let mt = e.metadata().ok()?.modified().ok()?;
                    Some((mt, p))
                })
                .collect();
            files.sort_by(|a, b| b.0.cmp(&a.0));
            for (_mt, p) in files {
                let stem = p
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("custom")
                    .to_string();
                let wid = format!("custom_{stem}");
                if seen.contains(&wid) {
                    continue;
                }
                seen.insert(wid.clone());
                items.push(WallpaperEntry {
                    thumb_url: format!("/api/wallpapers/{wid}/thumb"),
                    id: wid,
                    name: stem.chars().take(20).collect(),
                    tag: "自定义壁纸".into(),
                    particle: "stars".into(),
                    accent: "#38bdf8".into(),
                    builtin: false,
                    animated: p.extension().is_some_and(|v| v.eq_ignore_ascii_case("gif")),
                    vk03_file: String::new(),
                    b360_file: String::new(),
                    custom_path: Some(p),
                });
            }
        }

        let mut g = self.cache.lock().unwrap();
        g.catalog = items.clone();
        items
    }

    pub fn list_wallpapers(&self) -> Vec<WallpaperEntry> {
        let g = self.cache.lock().unwrap();
        g.catalog.clone()
    }

    pub fn get_entry(&self, wp_id: &str) -> Option<WallpaperEntry> {
        let g = self.cache.lock().unwrap();
        g.catalog
            .iter()
            .find(|x| x.id == wp_id)
            .or_else(|| g.catalog.first())
            .cloned()
    }

    /// Raw JPEG/image bytes for Web Gallery `/api/wallpapers/{id}/thumb`.
    pub fn get_thumb_bytes(&self, wp_id: &str) -> Option<Vec<u8>> {
        if super::desk::owns(wp_id) {
            return self.papers.jpeg(wp_id);
        }
        let entry = self.get_entry(wp_id).filter(|e| e.id == wp_id)?;
        if entry.builtin {
            find_embedded_bytes(&entry.vk03_file).map(|b| b.to_vec())
        } else {
            let img = self.load_supersampled(&entry, "vk03")?;
            let thumb = imageops::resize(&*img, 480, 180, imageops::FilterType::Triangle);
            let mut out = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85)
                .encode_image(&thumb)
                .ok()?;
            Some(out)
        }
    }

    pub fn animated(&self, id: &str) -> bool {
        self.cache
            .lock()
            .unwrap()
            .catalog
            .iter()
            .any(|v| v.id == id && v.animated)
    }
    pub fn art(&self, id: &str) -> Option<Arc<super::art::Artwork>> {
        let entry = self.get_entry(id).filter(|v| v.id == id)?;
        self.art.get(&entry)
    }

    fn load_supersampled(&self, entry: &WallpaperEntry, role: &str) -> Option<Arc<RgbImage>> {
        let key = (entry.id.clone(), role.to_string());
        {
            let g = self.cache.lock().unwrap();
            if let Some(img) = g.images.get(&key) {
                return Some(img.clone());
            }
        }

        let decoded = if let Some(tile) = super::b360::tile(&entry.id) {
            tile.clone()
        } else if entry.builtin {
            let fname = if role == "vk03" {
                &entry.vk03_file
            } else {
                &entry.b360_file
            };
            let bytes = find_embedded_bytes(fname)?;
            image::load_from_memory(bytes).ok()?.to_rgb8()
        } else {
            let p = entry.custom_path.as_ref()?;
            image::ImageReader::open(p)
                .ok()?
                .with_guessed_format()
                .ok()?
                .decode()
                .ok()?
                .to_rgb8()
        };

        let (tw, th) = if role == "vk03" {
            (1080, 405)
        } else {
            (360, 270)
        };
        let fitted = if decoded.dimensions() == (tw, th) {
            decoded
        } else {
            resize_cover(&decoded, tw, th)
        };

        let mut g = self.cache.lock().unwrap();
        if g.images.len() >= 28 {
            g.images.clear();
        }
        let fitted = Arc::new(fitted);
        g.images.insert(key, fitted.clone());
        Some(fitted)
    }

    fn crop_kenburns(
        src: &RgbImage,
        target_w: u32,
        target_h: u32,
        now: f32,
        enable_motion: bool,
    ) -> RgbImage {
        let (sw, sh) = src.dimensions();
        if !enable_motion {
            let x0 = sw.saturating_sub(target_w) / 2;
            let y0 = sh.saturating_sub(target_h) / 2;
            return imageops::crop_imm(src, x0, y0, target_w.min(sw), target_h.min(sh)).to_image();
        }

        let zoom = 1.0 + 0.055 * (0.5 + 0.5 * (now * 0.35).sin());
        let mut crop_w = ((sw as f32 / zoom) as u32).clamp(target_w.min(sw), sw);
        let mut crop_h = ((sh as f32 / zoom) as u32).clamp(target_h.min(sh), sh);

        if (crop_w as f32 / crop_h as f32) > (target_w as f32 / target_h as f32) {
            crop_w = ((crop_h as f32 * (target_w as f32 / target_h as f32)) as u32).min(sw);
        } else {
            crop_h = ((crop_w as f32 * (target_h as f32 / target_w as f32)) as u32).min(sh);
        }

        let max_dx = sw.saturating_sub(crop_w) as f32;
        let max_dy = sh.saturating_sub(crop_h) as f32;
        let cx = (max_dx * (0.5 + 0.45 * (now * 0.24).sin())).clamp(0.0, max_dx) as u32;
        let cy = (max_dy * (0.5 + 0.45 * (now * 0.19).cos())).clamp(0.0, max_dy) as u32;

        let cropped = imageops::crop_imm(src, cx, cy, crop_w, crop_h).to_image();
        if cropped.dimensions() != (target_w, target_h) {
            imageops::resize(&cropped, target_w, target_h, imageops::FilterType::Triangle)
        } else {
            cropped
        }
    }

    fn draw_particles(&self, c: &mut Canvas, role: &str, style: &str, now: f32) {
        let w = c.width as f32;
        let h = c.height as f32;
        let parts = if role == "vk03" {
            &self.particles_vk
        } else {
            &self.particles_b
        };

        for p in parts {
            let t = now * p.speed + p.phase;
            match style {
                "drizzle" => {
                    let x = (p.x - t * 16.).rem_euclid(w);
                    let y = (p.y + t * 180.).rem_euclid(h);
                    c.stroke_line(x, y, x - 1., y + 8., 1., [202, 223, 255, 87]);
                }
                "snow" | "mist" => {
                    let falling = style == "snow";
                    let x = (p.x + t * 12. + (t + p.phase).sin() * 12.).rem_euclid(w);
                    let y = (p.y + if falling { t * 22. } else { t.sin() * 5. }).rem_euclid(h);
                    c.fill_circle(
                        x,
                        y,
                        p.r * if falling { 0.54 } else { 0.35 },
                        if falling {
                            [236, 247, 255, 154]
                        } else {
                            [255, 218, 138, 159]
                        },
                    );
                }
                "rain" => {
                    let x = (p.x - t * 42.0).rem_euclid(w);
                    let y = (p.y + t * 230.0).rem_euclid(h);
                    let ln = if role == "vk03" { 13.0 } else { 8.0 };
                    let col = if ((p.phase * 10.0) as i32) % 2 == 0 {
                        [0, 235, 255, 140]
                    } else {
                        [255, 80, 195, 125]
                    };
                    c.stroke_line(x, y, x - 3.0, y + ln, 1.2, col);
                }
                "sakura" => {
                    let x = (p.x + t * 26.0 + (t * 2.0).sin() * 18.0).rem_euclid(w);
                    let y = (p.y + t * 34.0).rem_euclid(h);
                    let r = p.r * 1.25;
                    c.fill_ellipse(x, y, r, r * 0.65, [255, 170, 215, 190]);
                }
                "aurora" => {
                    let x = (p.x + (t * 1.1).sin() * 24.0).rem_euclid(w);
                    let y = (p.y - t * 18.0).rem_euclid(h);
                    let a = (100.0 + 110.0 * (0.5 + 0.5 * (t * 2.8).sin())) as u8;
                    let col = if ((p.phase * 10.0) as i32) % 2 == 0 {
                        [80, 255, 200, a]
                    } else {
                        [180, 140, 255, a]
                    };
                    c.fill_circle(x, y, p.r * 0.9, col);
                }
                "sparks" => {
                    let x = (p.x + (t * 1.8).sin() * 16.0).rem_euclid(w);
                    let y = (p.y - t * 46.0).rem_euclid(h);
                    let a = (120.0 + 120.0 * (0.5 + 0.5 * (t * 4.0).sin())) as u8;
                    c.fill_circle(x, y, p.r, [90, 240, 255, a]);
                }
                _ => {
                    let x = (p.x + t * 8.0).rem_euclid(w);
                    let y = (p.y + (t * 0.9).sin() * 8.0).rem_euclid(h);
                    let a = (75.0 + 165.0 * (0.5 + 0.5 * (t * 3.2).sin())) as u8;
                    c.fill_circle(x, y, (p.r * 0.75).max(1.2), [235, 245, 255, a]);
                }
            }
        }
    }

    fn draw_audio_overlay(c: &mut Canvas, role: &str, media: &AudioSnapshot) {
        let w = c.width as f32;
        let h = c.height as f32;
        let bands = &media.public.bands;
        let bass = media.public.bass;

        let alpha_edge = (70.0 + bass * 150.0).min(220.0) as u8;
        c.stroke_rect(
            1.5,
            1.5,
            w - 3.0,
            h - 3.0,
            if role == "vk03" { 3.0 } else { 2.0 },
            [56, 189, 248, alpha_edge],
        );

        let n = if role == "vk03" { 32 } else { 16 };
        let max_h = if role == "vk03" { 56.0 } else { 34.0 };
        let pad = if role == "vk03" { 16.0 } else { 10.0 };
        let step = (w - pad * 2.0) / n as f32;
        let bw = (step - 3.0).max(3.0);

        for i in 0..n {
            let v = bands
                .get(i % bands.len().max(1))
                .copied()
                .unwrap_or(0.05)
                .clamp(0.05, 1.0);
            let bh = v * max_h;
            let bx = pad + i as f32 * step;
            let u = i as f32 / (n - 1).max(1) as f32;
            let r = (255.0 * u) as u8;
            let g = (235.0 - 155.0 * u) as u8;
            let b = (255.0 - 60.0 * u) as u8;
            c.fill_rounded_rect(bx, h - bh - 4.0, bw, bh, 2.0, [r, g, b, 195]);
        }
    }

    pub fn render(
        &self,
        role: &str,
        wp_id: &str,
        fx: &str,
        show_hud: bool,
        tel: Option<&TelemetrySnapshot>,
        media: Option<&AudioSnapshot>,
        now: f32,
    ) -> RgbImage {
        if super::desk::owns(wp_id) {
            return self.papers.paint(wp_id, role);
        }
        let (tw, th) = if role == "vk03" {
            (960, 360)
        } else {
            (320, 240)
        };
        let Some(entry) = self.get_entry(wp_id) else {
            return Canvas::new(tw, th, [10, 14, 26]).to_rgb();
        };
        if entry.animated {
            if let Some(art) = self.art(wp_id) {
                let mut c = Canvas::new(tw, th, [7, 14, 23]);
                art.draw(
                    &mut c,
                    &super::layout::Element {
                        x: 0,
                        y: 0,
                        w: tw as i32,
                        h: th as i32,
                        fit: "cover".into(),
                        radius: 0,
                        ..Default::default()
                    },
                    if fx == "static" { 0. } else { now },
                );
                if let Some(m) = media {
                    Self::draw_audio_overlay(&mut c, role, m);
                }
                if let Some(t) = tel {
                    draw_hud_on_canvas(&mut c, role, t);
                }
                return c.to_rgb();
            }
        }
        let Some(src) = self.load_supersampled(&entry, role) else {
            return Canvas::new(tw, th, [10, 14, 26]).to_rgb();
        };

        let use_motion = matches!(fx, "ambient" | "kenburns" | "audio");
        let base = Self::crop_kenburns(&src, tw, th, now, use_motion);
        if !show_hud && matches!(fx, "static" | "kenburns") {
            return base;
        }
        let mut canvas = Canvas::from_rgb(&base);

        if matches!(fx, "ambient" | "audio") {
            self.draw_particles(&mut canvas, role, &entry.particle, now);
        }
        if fx == "audio" {
            if let Some(m) = media {
                Self::draw_audio_overlay(&mut canvas, role, m);
            }
        }
        if show_hud {
            if let Some(t) = tel {
                draw_hud_on_canvas(&mut canvas, role, t);
            }
        }
        canvas.to_rgb()
    }
}
