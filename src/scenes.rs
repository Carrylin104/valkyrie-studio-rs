//! Named dual-display scenes with a separate, non-persistent automation override.
use crate::{
    engine::{StudioConfig, VALID_MODES},
    paths::{app_paths, save_json},
    renderers::layout::Layout,
};
use chrono::{Local, Timelike};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Scene {
    pub id: String,
    pub name: String,
    pub settings: Value,
}
fn uid() -> String {
    format!("{:016x}", rand::random::<u64>())
}
fn title(s: &str) -> Result<String, String> {
    let text = s.trim();
    if text.is_empty() || text.chars().count() > 28 || text.chars().any(char::is_control) {
        return Err("名称需要 1 到 28 个字符".into());
    }
    Ok(text.into())
}

pub(crate) fn screen_setting(key: &str) -> bool {
    if key == "music_skin" || key == "deck_tiles" {
        return true;
    }
    let Some(tail) = key
        .strip_prefix("vk03_")
        .or_else(|| key.strip_prefix("b360_"))
    else {
        return false;
    };
    matches!(
        tail,
        "mode"
            | "wallpaper"
            | "wallpaper_fx"
            | "wallpaper_hud"
            | "fps"
            | "brightness"
            | "fit"
            | "speed"
            | "loop_mode"
            | "video_hud"
            | "media"
            | "mirror_hwnd"
            | "mirror_monitor"
            | "mirror_region"
            | "layout"
            | "panorama"
    )
}
pub fn snapshot(cfg: &StudioConfig) -> Value {
    let mut value = json!(cfg);
    value
        .as_object_mut()
        .unwrap()
        .retain(|key, _| screen_setting(key));
    value
}
/// Shared themes deliberately omit commands, desktop capture, file paths and network streams.
pub(crate) fn portable(value: &Value) -> Result<Value, String> {
    let Some(obj) = value.as_object() else {
        return Err("无法识别场景内容".into());
    };
    let mut out = serde_json::Map::new();
    for (key, v) in obj {
        if !screen_setting(key)
            || key == "deck_tiles"
            || key.ends_with("_media")
            || key.contains("_mirror_")
        {
            continue;
        }
        if matches!(key.as_str(), "vk03_mode" | "b360_mode") {
            let mode = v.as_str().unwrap_or("");
            if !VALID_MODES.contains(&mode) || matches!(mode, "mirror" | "video") {
                return Err("镜像和本地媒体场景仅可保存在本机".into());
            }
        }
        let role = if key.starts_with("vk03_") {
            "vk03"
        } else {
            "b360"
        };
        let active = &value[format!("{role}_mode")];
        if (key.ends_with("_wallpaper") && active != "wallpaper")
            || (key.ends_with("_layout") && active != "layout")
        {
            continue;
        }
        if key.ends_with("_wallpaper") && v.as_str().is_some_and(|s| s.starts_with("custom_")) {
            out.insert(key.clone(), json!("aurora_camp"));
            continue;
        }
        if key.ends_with("_layout") {
            let mut layout = serde_json::from_value::<Layout>(v.clone())
                .map_err(|_| "组件数据错误")?
                .normalize(role);
            if !matches!(layout.background.as_str(), "ambient" | "wallpaper")
                || layout.wallpaper.starts_with("custom_")
            {
                layout.wallpaper = "aurora_camp".into();
            }
            layout.elements.retain(|e| !e.hidden && e.opacity > 0);
            for e in &mut layout.elements {
                if !matches!(e.kind.as_str(), "text" | "button") {
                    e.text.clear();
                }
                if e.kind != "image" || e.image.starts_with("custom_") {
                    e.image = "aurora_camp".into();
                }
            }
            out.insert(key.clone(), json!(layout));
        } else {
            out.insert(key.clone(), v.clone());
        }
    }
    let val = Value::Object(out);
    if !val["vk03_mode"].is_string() || !val["b360_mode"].is_string() {
        return Err("缺少双屏模式".into());
    }
    for r in ["vk03", "b360"] {
        if val[format!("{r}_mode")] == "layout" && !val[format!("{r}_layout")].is_object() {
            return Err("主题缺少已启用的布局".into());
        }
    }
    serde_json::from_value::<StudioConfig>(val.clone()).map_err(|_| "场景字段格式错误")?;
    Ok(val)
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub id: String,
    pub scene: String,
    pub enabled: bool,
    pub kind: String,
    pub start: u16,
    pub end: u16,
    pub app: String,
    pub threshold: i32,
}
impl Default for Rule {
    fn default() -> Self {
        Self {
            id: uid(),
            scene: String::new(),
            enabled: true,
            kind: "time".into(),
            start: 1320,
            end: 420,
            app: String::new(),
            threshold: 78,
        }
    }
}
pub struct Signals {
    pub minute: u16,
    pub music: bool,
    pub app: String,
    pub temp: i32,
}
impl Rule {
    fn valid(&self, book: &Library) -> Result<(), String> {
        if book.get(&self.scene).is_none() {
            return Err("请选择一个已有场景".into());
        }
        match self.kind.as_str() {
            "time" if self.start < 1440 && self.end < 1440 && self.start != self.end => Ok(()),
            "app"
                if self.app.len() <= 165
                    && self.app.to_ascii_lowercase().ends_with(".exe")
                    && !self.app.contains(['\\', '/']) =>
            {
                Ok(())
            }
            "music" => Ok(()),
            "temp" if (40..=110).contains(&self.threshold) => Ok(()),
            _ => Err("请检查时间、温度或程序文件名，例如 blender.exe".into()),
        }
    }
    fn matches(&self, s: &Signals, current: bool) -> bool {
        self.enabled
            && match self.kind.as_str() {
                "time" if self.start < self.end => (self.start..self.end).contains(&s.minute),
                "time" if self.start > self.end => s.minute >= self.start || s.minute < self.end,
                "app" => !self.app.is_empty() && self.app.eq_ignore_ascii_case(&s.app),
                "music" => s.music,
                "temp" => s.temp > 0 && s.temp >= self.threshold - if current { 3 } else { 0 },
                _ => false,
            }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Library {
    pub scenes: Vec<Scene>,
    pub rules: Vec<Rule>,
    pub enabled: bool,
    #[serde(default)]
    pub favorites: Vec<String>,
    #[serde(default)]
    pub gallery_order: Vec<String>,
    #[serde(default)]
    pub theme_likes: Vec<String>,
    #[serde(default = "default_appearance")]
    pub appearance: String,
}
fn default_appearance() -> String {
    "pearl".into()
}
impl Default for Library {
    fn default() -> Self {
        let mut scenes = Vec::new();
        for (id, name, v, b) in [
            ("tide", "潮汐漫游", "panorama", "panorama"),
            ("studio", "极光工作台", "layout", "deck"),
            ("focus", "专注时光", "clock", "clock"),
            ("music", "听歌现场", "music", "music"),
            ("orbit", "星轨巡航", "panorama", "panorama"),
            ("night", "晚安", "layout", "layout"),
        ] {
            let mut cfg = StudioConfig {
                vk03_mode: v.into(),
                b360_mode: b.into(),
                ..Default::default()
            };
            if id == "orbit" {
                cfg.vk03_panorama = "orbit".into();
                cfg.b360_panorama = "orbit".into();
            }
            if id == "night" {
                cfg.vk03_brightness = 0.27;
                cfg.b360_brightness = 0.22;
                cfg.vk03_layout.wallpaper = "twilight_harbor".into();
                cfg.vk03_layout.elements.truncate(2);
                cfg.b360_layout.wallpaper = "twilight_harbor".into();
                cfg.b360_layout.elements.remove(0);
                let clock = &mut cfg.b360_layout.elements[0];
                clock.x = 16;
                clock.y = 70;
                clock.w = 288;
                clock.h = 100;
                clock.size = 96;
            }
            let mut settings = snapshot(&cfg);
            // Factory scenes keep users' own macro bindings.
            settings.as_object_mut().unwrap().remove("deck_tiles");
            scenes.push(Scene {
                id: id.into(),
                name: name.into(),
                settings,
            });
        }
        Self {
            scenes,
            rules: vec![],
            enabled: false,
            favorites: vec![],
            gallery_order: vec![],
            theme_likes: vec![],
            appearance: default_appearance(),
        }
    }
}

impl Library {
    pub fn get(&self, id: &str) -> Option<&Scene> {
        self.scenes.iter().find(|v| v.id == id)
    }
    fn unique(&self, name: &str, id: &str) -> Result<(), String> {
        if self.scenes.iter().any(|s| s.name == name && s.id != id) {
            Err("这个名称已经使用，请换一个名字".into())
        } else {
            Ok(())
        }
    }
    fn modify(&mut self, p: &Value, cfg: &StudioConfig) -> Result<String, String> {
        let id = p["id"].as_str().unwrap_or("");
        let op = p["op"].as_str().unwrap_or("");
        let name = || title(p["name"].as_str().unwrap_or(""));
        let idx = self.scenes.iter().position(|v| v.id == id);
        match op {
            "save" | "import" => {
                if self.scenes.len() >= 80 {
                    return Err("最多保存 80 个场景".into());
                }
                let name = name()?;
                self.unique(&name, "")?;
                let settings = if op == "save" {
                    snapshot(cfg)
                } else {
                    if p["format"] != "valkyrie-theme-1" {
                        return Err("主题文件版本不兼容".into());
                    }
                    portable(&p["settings"])?
                };
                let id = uid();
                self.scenes.insert(
                    0,
                    Scene {
                        id: id.clone(),
                        name,
                        settings,
                    },
                );
                return Ok(id);
            }
            "replace" => {
                self.scenes[idx.ok_or("未找到场景")?].settings = snapshot(cfg);
            }
            "rename" => {
                let n = name()?;
                self.unique(&n, id)?;
                self.scenes[idx.ok_or("未找到场景")?].name = n;
            }
            "delete" => {
                if self.rules.iter().any(|r| r.scene == id) {
                    return Err("请先删除或修改使用这个场景的自动规则".into());
                }
                self.scenes.remove(idx.ok_or("未找到场景")?);
                let key = format!("local:{id}");
                self.theme_likes.retain(|k| k != &key);
            }
            "move" => {
                shift(
                    &mut self.scenes,
                    idx.ok_or("未找到场景")?,
                    p["delta"].as_i64().unwrap_or(1),
                );
            }
            "rule" => {
                let mut rule: Rule =
                    serde_json::from_value(p["rule"].clone()).map_err(|_| "规则格式错误")?;
                rule.app = rule.app.trim().to_string();
                rule.valid(self)?;
                if let Some(old) = self.rules.iter_mut().find(|r| r.id == rule.id) {
                    *old = rule;
                } else {
                    if self.rules.len() >= 40 {
                        return Err("最多保存 40 条规则".into());
                    }
                    rule.id = uid();
                    self.rules.push(rule);
                }
            }
            "rule_delete" | "rule_move" | "rule_toggle" => {
                let i = self
                    .rules
                    .iter()
                    .position(|v| v.id == id)
                    .ok_or("找不到规则")?;
                match op {
                    "rule_delete" => {
                        self.rules.remove(i);
                    }
                    "rule_toggle" => self.rules[i].enabled = !self.rules[i].enabled,
                    _ => shift(&mut self.rules, i, p["delta"].as_i64().unwrap_or(1)),
                }
            }
            "enabled" => self.enabled = p["enabled"].as_bool().ok_or("需要指定是否启用")?,
            "favorite" => {
                if id.is_empty() || id.chars().count() > 175 {
                    return Err("壁纸编号错误".into());
                }
                if let Some(i) = self.favorites.iter().position(|v| v == id) {
                    self.favorites.remove(i);
                } else {
                    self.favorites.push(id.into());
                }
            }
            "appearance" => {
                if !crate::showcase::PALETTES.contains(&id) {
                    return Err("未知的工作台外观".into());
                }
                self.appearance = id.to_string();
            }
            "theme_like" => {
                if !crate::showcase::collection()
                    .iter()
                    .any(|theme| theme.id == id)
                    && !id
                        .strip_prefix("local:")
                        .is_some_and(|key| self.get(key).is_some())
                {
                    return Err("这个主题已不可用".into());
                }
                if let Some(index) = self.theme_likes.iter().position(|key| key == id) {
                    self.theme_likes.remove(index);
                } else {
                    self.theme_likes.push(id.into());
                }
            }
            "gallery_order" => {
                let ids: Vec<String> =
                    serde_json::from_value(p["ids"].clone()).map_err(|_| "壁纸顺序错误")?;
                if ids.len() > 4096 || ids.iter().any(|s| s.len() > 768) {
                    return Err("壁纸顺序太长".into());
                }
                self.gallery_order = ids;
            }
            _ => return Err("不支持此操作".into()),
        }
        Ok(id.into())
    }
}
fn shift<T>(items: &mut [T], i: usize, delta: i64) {
    let next = (i as i64 + delta.signum()).clamp(0, items.len() as i64 - 1) as usize;
    items.swap(i, next);
}

pub struct Director {
    pub book: Library,
    pub revision: u64,
    pub active: Option<String>,
    pub suspended: Option<String>,
    previous: Option<Value>,
    candidate: Option<String>,
    pub message: String,
}
fn path() -> PathBuf {
    app_paths().config_path.with_file_name("scenes_v44.json")
}
impl Director {
    pub fn load() -> Self {
        let mut message = String::new();
        let latest = path();
        let v43 = latest.with_file_name("scenes_v43.json");
        let v42 = latest.with_file_name("scenes_v42.json");
        let previous = latest.with_file_name("scenes_v41.json");
        let source = if latest.exists() {
            latest
        } else if v43.exists() {
            v43
        } else if v42.exists() {
            v42
        } else if previous.exists() {
            previous
        } else {
            latest.with_file_name("scenes_v4.json")
        };
        let book = if source.exists() {
            fs::read(source)
                .ok()
                .and_then(|v| serde_json::from_slice(&v).ok())
                .unwrap_or_else(|| {
                    message = "场景文件读取失败，已使用内置场景。原文件将留作备份。".into();
                    Library::default()
                })
        } else {
            Library::default()
        };
        Self::new(book, message)
    }
    fn new(book: Library, message: String) -> Self {
        Self {
            book,
            revision: 1,
            active: None,
            suspended: None,
            previous: None,
            candidate: None,
            message,
        }
    }
    pub fn idle(&self) -> bool {
        !self.book.enabled && self.previous.is_none()
    }
    pub fn edit(
        &mut self,
        p: &Value,
        cfg: &StudioConfig,
        wp: &crate::renderers::wallpaper::LiveWallpaperRenderer,
    ) -> Result<Value, String> {
        let id = p["id"].as_str().unwrap_or("");
        if p["op"] == "export" {
            let scene = self.book.get(id).ok_or("未找到场景")?;
            return crate::themes::export(scene, wp, p["include_art"].as_bool().unwrap_or(false));
        }
        let mut next = self.book.clone();
        let changed = next.modify(p, cfg)?;
        let mut staged = crate::themes::StagedAssets::default();
        if p["op"] == "import" {
            let scene = next
                .scenes
                .iter_mut()
                .find(|s| s.id == changed)
                .ok_or("没有找到导入的场景")?;
            staged.install(&mut scene.settings, &p["artwork"])?;
        }
        if !self.message.is_empty() && path().exists() {
            fs::copy(path(), path().with_extension(format!("{}.bak", uid())))
                .map_err(|e| e.to_string())?;
        }
        save_json(&path(), &next)?;
        staged.commit();
        self.message.clear();
        self.book = next;
        self.revision += 1;
        if matches!(
            p["op"].as_str(),
            Some("enabled" | "rule" | "rule_toggle" | "rule_move" | "rule_delete" | "replace")
        ) {
            self.active = None;
            self.suspended = None;
            self.candidate = None;
        }
        Ok(json!({"ok":true,"id":changed,"revision":self.revision}))
    }
    pub fn baseline(&self) -> Option<Value> {
        self.previous.clone()
    }
    pub fn manual(&mut self) {
        self.suspended = self
            .active
            .take()
            .or_else(|| self.suspended.take())
            .or_else(|| self.candidate.clone());
        self.previous = None;
    }
    pub fn signals(&self, music: bool, temp: i32, isolated: bool) -> Signals {
        let dt = Local::now();
        let need_app = !isolated
            && self.book.enabled
            && self.book.rules.iter().any(|r| r.enabled && r.kind == "app");
        Signals {
            minute: (dt.hour() * 60 + dt.minute()) as u16,
            music,
            app: if need_app {
                foreground()
            } else {
                String::new()
            },
            temp,
        }
    }
    pub fn step(&mut self, s: &Signals, cfg: &StudioConfig) -> Option<Value> {
        let matched = if self.book.enabled {
            self.book.rules.iter().find(|r| {
                r.matches(s, self.active.as_ref() == Some(&r.id))
                    && self.book.get(&r.scene).is_some()
            })
        } else {
            None
        };
        let next = matched.map(|r| r.id.clone());
        // Require a second sample for transient media, foreground and temperature changes.
        if self.candidate != next {
            self.candidate = next.clone();
            if self.book.enabled && matched.is_none_or(|r| r.kind != "time") {
                return None;
            }
        }
        if self.suspended.is_some() && next == self.suspended {
            return None;
        }
        self.suspended = None;
        if self.active == next && (next.is_some() || self.previous.is_none()) {
            return None;
        }
        self.active = next;
        if let Some(rule) = matched {
            let scene = self.book.get(&rule.scene)?;
            let base = self.previous.get_or_insert_with(|| {
                let mut backup = snapshot(cfg);
                backup["selected_scene"] = json!(cfg.selected_scene);
                backup["dim_restore"] = json!(cfg.dim_restore);
                backup
            });
            // Apply each scene to the original baseline so partial scenes don't leak across rules.
            let mut cfg = base.clone();
            cfg.as_object_mut()?
                .extend(scene.settings.as_object()?.clone());
            cfg["selected_scene"] = json!(scene.id);
            cfg["dim_restore"] = Value::Null;
            Some(cfg)
        } else {
            self.previous.take()
        }
    }
}
fn foreground() -> String {
    use windows::core::PWSTR;
    use windows::Win32::{
        Foundation::CloseHandle,
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
            PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    };
    unsafe {
        let mut pid = 0;
        let _ = GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
        let Ok(proc) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok =
            QueryFullProcessImageNameW(proc, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
                .is_ok();
        let _ = CloseHandle(proc);
        if !ok {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
            .rsplit('\\')
            .next()
            .unwrap_or("")
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn signals(minute: u16) -> Signals {
        Signals {
            minute,
            app: "".into(),
            music: false,
            temp: 0,
        }
    }
    #[test]
    fn overnight_and_manual() {
        let mut book = Library::default();
        book.enabled = true;
        book.rules.push(Rule {
            scene: "focus".into(),
            ..Default::default()
        });
        let mut d = Director::new(book, String::new());
        let cfg = StudioConfig::default();
        assert!(d.step(&signals(1000), &cfg).is_none());
        assert_eq!(d.step(&signals(1320), &cfg).unwrap()["vk03_mode"], "clock");
        assert!(d.step(&signals(270), &cfg).is_none());
        assert!(d.step(&signals(420), &cfg).is_none());
        assert_eq!(
            d.step(&signals(420), &cfg).unwrap()["vk03_mode"],
            cfg.vk03_mode
        );
        assert!(d.step(&signals(1400), &cfg).is_some());
        d.manual();
        assert!(d.step(&signals(1405), &cfg).is_none());
        assert!(d.step(&signals(450), &cfg).is_none());
        assert!(d.step(&signals(450), &cfg).is_none());
        assert!(d.step(&signals(1330), &cfg).is_some());
    }
    #[test]
    fn share_no_private_settings() {
        let mut cfg = StudioConfig::default();
        cfg.vk03_media = "do not export".into();
        let p = portable(&json!(cfg)).unwrap();
        assert!(
            p.get("vk03_media").is_none()
                && p.get("hardware_enabled").is_none()
                && p.get("deck_tiles").is_none()
        );
        cfg.vk03_mode = "mirror".into();
        assert!(portable(&json!(cfg)).is_err());
    }
    #[test]
    fn hide_inactive_layers_and_artwork() {
        let mut cfg = StudioConfig::default();
        cfg.vk03_mode = "layout".into();
        cfg.b360_layout.elements[0].text = "private".into();
        cfg.vk03_layout.elements[0].hidden = true;
        cfg.vk03_layout.elements[0].text = "private".into();
        cfg.vk03_layout.elements[0].kind = "text".into();
        cfg.vk03_layout.elements[1].text = "private".into();
        cfg.vk03_wallpaper = "custom_private".into();
        let p = portable(&json!(cfg)).unwrap();
        assert!(!p.to_string().contains("private"));
        assert_eq!(
            p["vk03_layout"]["elements"].as_array().unwrap().len(),
            cfg.vk03_layout.elements.len() - 1
        );
        assert!(p.get("b360_layout").is_none() && p.get("vk03_wallpaper").is_none());
    }
    #[test]
    fn rule_filter() {
        let mut s = signals(120);
        let mut r = Rule {
            kind: "app".into(),
            app: "Blender.exe".into(),
            ..Default::default()
        };
        s.app = "blender.EXE".into();
        assert!(r.matches(&s, false));
        r.kind = "temp".into();
        s.temp = 77;
        assert!(!r.matches(&s, false));
        assert!(r.matches(&s, true));
        r.kind = "music".into();
        assert!(!r.matches(&s, false));
        s.music = true;
        assert!(r.matches(&s, false));
    }
}
