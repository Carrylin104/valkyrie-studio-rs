//! Portable themes embed opt-in original artwork under anonymous keys. All imports
//! are decoded and validated before any new file is committed.
use crate::{
    paths::{app_paths, unique_upload},
    renderers::{art::Artwork, wallpaper::LiveWallpaperRenderer},
    scenes::Scene,
};
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, io::Write, path::PathBuf};
const MAX_ART: usize = 8 * 1024 * 1024;
const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn encode(data: &[u8]) -> String {
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let bits = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            s.push(if i <= c.len() {
                ALPHABET[((bits >> (18 - i * 6)) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    s
}
fn decode(s: &str) -> Option<Vec<u8>> {
    fn bits(v: u8) -> Option<u8> {
        match v {
            b'A'..=b'Z' => Some(v - b'A'),
            b'a'..=b'z' => Some(v - b'a' + 26),
            b'0'..=b'9' => Some(v - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    if s.len() > MAX_ART.div_ceil(3) * 4 || !s.len().is_multiple_of(4) {
        return None;
    }
    let mut data = Vec::with_capacity(s.len() / 4 * 3);
    let mut groups = s.as_bytes().chunks_exact(4).peekable();
    while let Some(c) = groups.next() {
        let a = bits(c[0])?;
        let b = bits(c[1])?;
        data.push((a << 2) | (b >> 4));
        if c[2] == b'=' && c[3] == b'=' && groups.peek().is_none() {
            break;
        }
        let d = bits(c[2])?;
        data.push((b << 4) | (d >> 2));
        if c[3] == b'=' && groups.peek().is_none() {
            break;
        }
        data.push((d << 6) | bits(c[3])?);
    }
    Some(data)
}
fn rewrite_images(
    settings: &mut Value,
    mut rewrite: impl FnMut(&str) -> Result<String, String>,
) -> Result<(), String> {
    for r in ["vk03", "b360"] {
        let mode = settings[format!("{r}_mode")]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        if mode == "wallpaper" {
            if let Some(key) = settings.get_mut(format!("{r}_wallpaper")) {
                *key = json!(rewrite(key.as_str().unwrap_or_default())?);
            }
        } else if mode == "layout" {
            let layout = &mut settings[format!("{r}_layout")];
            if matches!(layout["background"].as_str(), Some("ambient" | "wallpaper")) {
                let id = rewrite(layout["wallpaper"].as_str().unwrap_or("aurora_camp"))?;
                layout["wallpaper"] = json!(id);
            }
            if let Some(nodes) = layout["elements"].as_array_mut() {
                for node in nodes
                    .iter_mut()
                    .filter(|v| v["kind"] == "image" && v["hidden"] != true && v["opacity"] != 0)
                {
                    let id = rewrite(node["image"].as_str().unwrap_or("aurora_camp"))?;
                    node["image"] = json!(id);
                }
            }
        }
    }
    Ok(())
}

pub fn export(scene: &Scene, wp: &LiveWallpaperRenderer, include: bool) -> Result<Value, String> {
    let mut settings = scene.settings.clone();
    let mut assets = BTreeMap::new();
    let mut replacements = BTreeMap::<String, String>::new();
    if include {
        let mut total = 0;
        rewrite_images(&mut settings, |id| {
            if !id.starts_with("custom_") {
                return Ok(id.into());
            }
            if let Some(name) = replacements.get(id) {
                return Ok(name.clone());
            }
            let src = wp
                .get_entry(id)
                .filter(|w| w.id == id)
                .and_then(|w| w.custom_path)
                .ok_or("部分自定义图片不存在，可以取消勾选图片后再导出")?;
            let len = fs::metadata(&src).map_err(|e| e.to_string())?.len();
            if len > MAX_ART as u64 {
                return Err("内嵌图片合计不可超过 8 MB".into());
            }
            let raw = fs::read(src).map_err(|e| e.to_string())?;
            total += raw.len();
            if total > MAX_ART || assets.len() >= 16 {
                return Err("最多携带 16 张图片，合计不超过 8 MB".into());
            }
            let name = format!("@art{}", assets.len());
            assets.insert(name.clone(), encode(&raw));
            replacements.insert(id.into(), name.clone());
            Ok(name)
        })?;
    }
    Ok(
        json!({"format":"valkyrie-theme-1","name":scene.name,"settings":crate::scenes::portable(&settings)?,"artwork":assets}),
    )
}

#[derive(Default)]
pub struct StagedAssets {
    new: Vec<PathBuf>,
}
impl Drop for StagedAssets {
    fn drop(&mut self) {
        for path in self.new.drain(..) {
            let _ = fs::remove_file(path);
        }
    }
}
impl StagedAssets {
    pub fn commit(mut self) {
        self.new.clear();
    }
    pub fn install(&mut self, settings: &mut Value, artwork: &Value) -> Result<(), String> {
        let mut replaced = BTreeMap::<String, String>::new();
        let mut total = 0;
        rewrite_images(settings, |id| {
            if !id.starts_with("@art") {
                return Ok(id.into());
            }
            if let Some(value) = replaced.get(id) {
                return Ok(value.clone());
            }
            let data = artwork[id]
                .as_str()
                .and_then(decode)
                .ok_or("主题引用的图片数据不完整")?;
            total += data.len();
            if total > MAX_ART || replaced.len() >= 16 {
                return Err("最多导入 16 张图片，合计不超过 8 MB".into());
            }
            let ext = match image::guess_format(&data) {
                Ok(image::ImageFormat::Jpeg) => "jpg",
                Ok(image::ImageFormat::Png) => "png",
                Ok(image::ImageFormat::WebP) => "webp",
                Ok(image::ImageFormat::Gif) => "gif",
                Ok(image::ImageFormat::Bmp) => "bmp",
                _ => return Err("不支持的图片格式".into()),
            };
            Artwork::load(&data)?;
            let name = format!("主题图片-{:08x}.{ext}", rand::random::<u32>());
            let (path, mut file) = unique_upload(&app_paths().custom_wallpapers_dir, &name, true)?;
            let key = format!("custom_{}", path.file_stem().unwrap().to_string_lossy());
            self.new.push(path);
            file.write_all(&data).map_err(|e| e.to_string())?;
            replaced.insert(id.into(), key.clone());
            Ok(key)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn image_encoding() {
        for (bytes, s) in [
            (&b"a"[..], "YQ=="),
            (&b"ab"[..], "YWI="),
            (&b"abc"[..], "YWJj"),
            (&b"\xff\xff\xff"[..], "////"),
        ] {
            assert_eq!(encode(bytes), s);
            assert_eq!(&decode(s).unwrap(), bytes);
        }
        let data: Vec<u8> = (0..=255).collect();
        assert_eq!(decode(&encode(&data)), Some(data));
        for s in ["!!", "A===", "AA==AA==", "%%%%"] {
            assert!(decode(s).is_none());
        }
    }
}
