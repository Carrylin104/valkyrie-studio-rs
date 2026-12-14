//! Bounded RGBA art cache for layout image layers. Animations respect per-frame GIF delays.
use super::canvas::Canvas;
use super::layout::Element;
use super::wallpaper::WallpaperEntry;
use image::{AnimationDecoder, ImageFormat, ImageReader, RgbaImage};
use std::collections::VecDeque;
use std::io::Cursor;
use std::sync::{Arc, Mutex};

const MAX_PIXELS: u64 = 14_000_000;
const CACHE_SIZE: usize = 128 * 1024 * 1024;
pub struct Artwork {
    frames: Vec<(u32, RgbaImage)>,
    duration: u32,
    bytes: usize,
}
impl Artwork {
    pub fn load(src: &[u8]) -> Result<Self, String> {
        let reader = ImageReader::new(Cursor::new(src))
            .with_guessed_format()
            .map_err(|_| "无法识别图片")?;
        let gif = reader.format() == Some(ImageFormat::Gif);
        let (w, h) = reader.into_dimensions().map_err(|_| "无法读取图片尺寸")?;
        let pixels = u64::from(w) * u64::from(h);
        if pixels == 0 || w > 16000 || h > 16000 || pixels > 40_000_000 {
            return Err("图片尺寸过大，最多 4000 万像素".into());
        }
        let mut frames = vec![];
        let mut duration: u32 = 0;
        if gif {
            if pixels > 2_000_000 {
                return Err("作为组件的 GIF 单帧最多 200 万像素，较大的文件请用媒体播放".into());
            }
            let decoder = image::codecs::gif::GifDecoder::new(Cursor::new(src))
                .map_err(|_| "无法读取 GIF")?;
            for (i, part) in decoder.into_frames().enumerate() {
                if i >= 360 || pixels * (i as u64 + 1) > MAX_PIXELS {
                    return Err("此 GIF 过长或过大，请使用媒体播放或缩小后再插入".into());
                }
                let frame = part.map_err(|_| "GIF 帧损坏")?;
                let (n, d) = frame.delay().numer_denom_ms();
                duration = duration.saturating_add((n / d.max(1)).clamp(20, 60_000));
                frames.push((duration, frame.into_buffer()));
            }
        } else {
            let img = image::load_from_memory(src).map_err(|_| "无法解码图片")?;
            let img = if w > 1280 || h > 1280 {
                img.thumbnail(1280, 1280)
            } else {
                img
            };
            frames.push((0, img.into_rgba8()));
        }
        if frames.is_empty() {
            return Err("没有可显示的图片帧".into());
        }
        let bytes = frames.iter().map(|x| x.1.as_raw().len()).sum();
        Ok(Self {
            frames,
            duration,
            bytes,
        })
    }
    fn at(&self, now: f32) -> &RgbaImage {
        let time = (now.max(0.) as f64 * 1000.) as u64 % self.duration.max(1) as u64;
        let i = self.frames.partition_point(|(end, _)| *end as u64 <= time);
        &self.frames[i.min(self.frames.len() - 1)].1
    }
    pub fn draw(&self, c: &mut Canvas, e: &Element, now: f32) {
        let src = self.at(now);
        let (sw, sh) = src.dimensions();
        let (w, h) = (e.w as f32, e.h as f32);
        let scale = if e.fit == "contain" {
            (w / sw as f32).min(h / sh as f32)
        } else {
            (w / sw as f32).max(h / sh as f32)
        };
        let (dw, dh) = if e.fit == "stretch" {
            (e.w as u32, e.h as u32)
        } else {
            (
                (sw as f32 * scale).round().max(1.) as u32,
                (sh as f32 * scale).round().max(1.) as u32,
            )
        };
        let (ox, oy) = ((e.w - dw as i32) / 2, (e.h - dh as i32) / 2);
        let stride = c.width as usize;
        let data = c.pixmap.data_mut();
        let radius = e.radius.min(e.w.min(e.h) / 2);
        for y in 0..e.h {
            if y < oy || y - oy >= dh as i32 {
                continue;
            }
            let sy = ((y - oy) as u64 * sh as u64 / dh as u64) as u32;
            for x in 0..e.w {
                if x < ox || x - ox >= dw as i32 {
                    continue;
                }
                let dx = (radius - x.min(e.w - x - 1)).max(0);
                let dy = (radius - y.min(e.h - y - 1)).max(0);
                if dx * dx + dy * dy > radius * radius {
                    continue;
                }
                let sx = ((x - ox) as u64 * sw as u64 / dw as u64) as u32;
                let px = src.get_pixel(sx, sy);
                let a = px[3] as u32 * e.opacity as u32 / 100;
                let offset = 4 * ((e.y + y) as usize * stride + (e.x + x) as usize);
                for ch in 0..3 {
                    data[offset + ch] =
                        ((px[ch] as u32 * a + data[offset + ch] as u32 * (255 - a)) / 255) as u8;
                }
            }
        }
    }
}
#[derive(Default)]
pub struct ArtCache(Mutex<VecDeque<(String, Option<Arc<Artwork>>)>>);
impl ArtCache {
    pub fn get(&self, entry: &WallpaperEntry) -> Option<Arc<Artwork>> {
        {
            let mut q = self.0.lock().unwrap();
            if let Some(i) = q.iter().position(|(k, _)| k == &entry.id) {
                let cached = q.remove(i)?;
                let value = cached.1.clone();
                q.push_back(cached);
                return value;
            }
        }
        let art = if let Some(path) = entry.custom_path.as_deref() {
            if std::fs::metadata(path).ok()?.len() > 32 * 1024 * 1024 {
                return None;
            }
            Artwork::load(&std::fs::read(path).ok()?)
        } else {
            Artwork::load(super::wallpaper::find_embedded_bytes(&entry.vk03_file)?)
        }
        .ok()
        .map(Arc::new);
        let mut q = self.0.lock().unwrap();
        q.retain(|(key, _)| key != &entry.id);
        q.push_back((entry.id.clone(), art.clone()));
        while q.len() > 32
            || q.iter()
                .flat_map(|(_, v)| v.as_ref())
                .map(|a| a.bytes)
                .sum::<usize>()
                > CACHE_SIZE
        {
            q.pop_front();
        }
        art
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn animation_timing_and_alpha() {
        use image::{codecs::gif::GifEncoder, Delay, Frame, Rgba};
        let mut bytes = Vec::new();
        {
            let mut encoder = GifEncoder::new(&mut bytes);
            for color in [[255, 0, 0, 255], [0, 255, 0, 255]] {
                encoder
                    .encode_frame(Frame::from_parts(
                        RgbaImage::from_pixel(12, 12, Rgba(color)),
                        0,
                        0,
                        Delay::from_numer_denom_ms(100, 1),
                    ))
                    .unwrap();
            }
        }
        let art = Artwork::load(&bytes).unwrap();
        assert_eq!(art.at(0.05).get_pixel(1, 1)[0], 255);
        assert_eq!(art.at(0.15).get_pixel(1, 1)[1], 255);
        assert_eq!(art.at(0.25).get_pixel(1, 1)[0], 255);
        let mut c = Canvas::new(16, 16, [0, 0, 0]);
        art.draw(
            &mut c,
            &Element {
                x: 0,
                y: 0,
                w: 16,
                h: 16,
                radius: 0,
                opacity: 50,
                ..Default::default()
            },
            0.05,
        );
        assert_eq!(c.to_rgb().get_pixel(3, 3)[0], 127);
    }
}
