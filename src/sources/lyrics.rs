//! Local, user-supplied LRC timed text. Never fetches or exports music data.
use crate::paths::{app_paths, save_json};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Lyrics {
    lines: Vec<(i64, String)>,
}

fn path(track: &str) -> PathBuf {
    let hash = track.as_bytes().iter().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ (*b as u64)).wrapping_mul(0x100000001b3)
    });
    app_paths()
        .data_root
        .join("lyrics")
        .join(format!("{hash:016x}.json"))
}
impl Lyrics {
    fn parse(raw: &str) -> Result<Self, String> {
        if raw.len() > 512 * 1024 {
            return Err("歌词文件超过 512 KB".into());
        }
        let mut offset = 0;
        let mut rows = vec![];
        for line in raw.trim_start_matches('\u{feff}').lines() {
            let mut rest = line.trim();
            let mut times = vec![];
            while let Some((tag, tail)) = rest.strip_prefix('[').and_then(|s| s.split_once(']')) {
                rest = tail;
                if let Some(v) = tag.strip_prefix("offset:") {
                    offset = v.trim().parse::<i64>().unwrap_or(0).clamp(-60000, 60000);
                    continue;
                }
                let Some((m, s)) = tag.split_once(':') else {
                    continue;
                };
                let (Ok(minutes), Ok(seconds)) = (m.parse::<u32>(), s.parse::<f64>()) else {
                    continue;
                };
                if minutes > 1440 || !(0.0..60.).contains(&seconds) {
                    continue;
                }
                times.push(minutes as i64 * 60000 + (1000. * seconds).round() as i64);
            }
            let text: String = rest
                .trim()
                .chars()
                .filter(|c| !c.is_control())
                .take(100)
                .collect();
            for t in times {
                if rows.len() >= 5000 {
                    return Err("最多同时导入 5000 行歌词".into());
                }
                rows.push((t, text.clone()));
            }
        }
        if !rows.iter().any(|(_, v)| !v.is_empty()) {
            return Err("没有找到有效时间标签，请使用 UTF-8 编码的 LRC 文件".into());
        }
        for (t, _) in &mut rows {
            *t -= offset;
        }
        rows.sort_by_key(|v| v.0);
        Ok(Self { lines: rows })
    }
    pub fn load(track: &str) -> Self {
        fs::read(path(track))
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default()
    }
    pub fn import(track: &str, raw: &str) -> Result<Self, String> {
        let parsed = Self::parse(raw)?;
        let dest = path(track);
        fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
        save_json(&dest, &parsed)?;
        Ok(parsed)
    }
    pub fn at(&self, time: f64) -> [String; 2] {
        let at = (time * 1000.) as i64;
        let next = self.lines.partition_point(|v| v.0 <= at);
        [
            next.checked_sub(1)
                .and_then(|i| self.lines.get(i))
                .map(|v| v.1.clone())
                .unwrap_or_default(),
            self.lines
                .get(next)
                .map(|v| v.1.clone())
                .unwrap_or_default(),
        ]
    }
    pub fn available(&self) -> bool {
        !self.lines.is_empty()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn multi_stamp_shift_and_seek() {
        let text = "[offset:500]\n[00:04.00][00:12.0]回声\n[00:01.200]起点";
        let lines = Lyrics::parse(text).unwrap();
        assert_eq!(lines.at(0.), ["", "起点"]);
        assert_eq!(lines.at(3.6), ["回声", "回声"]);
        assert_eq!(lines.at(1.), ["起点", "回声"]);
        assert_eq!(lines.at(12.), ["回声", ""]);
        assert!(Lyrics::parse("[00:bad]no time stamp").is_err());
    }
}
