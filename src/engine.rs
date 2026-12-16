//! Central DualScreenEngine coordinating VK03 (960x360) + B360 (320x240) rendering,
//! USB MS9132 streaming, touch events, media playback, wallpapers, and Myth.Cool coexistence.

use crate::renderers::{b360, layout::Layout, panorama};
use crate::scenes::Director;
use std::collections::HashMap;
use std::fs;
use std::io::Cursor;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use image::codecs::jpeg::JpegEncoder;
use image::RgbImage;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::watch;

use crate::driver::panel::{discover_panels, ValkyriePanel};
use crate::driver::touch::{TouchEvent, TouchSnapshot, Vk03TouchListener};
use crate::paths::{app_paths, sanitize_filename, MYTHCOOL_EXE};
use crate::renderers::canvas::{Canvas, FontKind};
use crate::renderers::cyber_deck::{default_deck_tiles, CyberDeckRenderer, DeckTile};
use crate::renderers::flip_clock::{FlipClockPomodoroRenderer, PomodoroStatus};
use crate::renderers::music_station::MusicStationRenderer;
use crate::renderers::overlays::apply_hud_overlay;
use crate::renderers::pixel_pet::PixelPetRenderer;
use crate::renderers::retro_arcade::{CyberDinoGameRenderer, MatrixRainRenderer};
use crate::renderers::testcard::{render_b360_testcard, render_vk03_testcard};
use crate::renderers::wallpaper::{LiveWallpaperRenderer, WallpaperEntry, VALID_WALLPAPER_FX};
use crate::sources::audio::{AudioPublicSnapshot, AudioSmtcProvider};
use crate::sources::macros::{execute_macro_action, shell_open};
use crate::sources::media_player::{probe_media_info, FFmpegVideoSource, MediaMeta};
use crate::sources::screen_mirror::{
    grab_screen_frame, list_monitors, list_visible_windows, MonitorItem, WindowItem,
};
use crate::sources::telemetry::{is_mythcool_running, TelemetryProvider, TelemetrySnapshot};

pub const VALID_MODES: &[&str] = &[
    "wallpaper",
    "music",
    "video",
    "mirror",
    "deck",
    "clock",
    "pet",
    "dino",
    "matrix",
    "testcard",
    "layout",
    "panorama",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct StudioConfig {
    pub selected_scene: String,
    pub vk03_layout: Layout,
    pub b360_layout: Layout,
    pub vk03_panorama: String,
    pub b360_panorama: String,
    pub extra_sensors: bool,
    pub warn_temp: i32,
    pub gestures: bool,
    pub dim_restore: Option<[f32; 2]>,
    pub vk03_mode: String,
    pub b360_mode: String,
    pub vk03_wallpaper: String,
    pub b360_wallpaper: String,
    pub vk03_wallpaper_fx: String,
    pub b360_wallpaper_fx: String,
    pub vk03_wallpaper_hud: bool,
    pub b360_wallpaper_hud: bool,
    pub vk03_rotate: i32,
    pub b360_rotate: i32,
    pub vk03_fps: i32,
    pub b360_fps: i32,
    pub vk03_brightness: f32,
    pub b360_brightness: f32,
    pub vk03_fit: String,
    pub b360_fit: String,
    pub vk03_speed: f32,
    pub b360_speed: f32,
    pub vk03_loop_mode: String,
    pub b360_loop_mode: String,
    pub vk03_video_hud: bool,
    pub b360_video_hud: bool,
    pub vk03_media: String,
    pub b360_media: String,
    pub vk03_mirror_hwnd: isize,
    pub b360_mirror_hwnd: isize,
    pub vk03_mirror_monitor: usize,
    pub b360_mirror_monitor: usize,
    pub vk03_mirror_region: Vec<i32>,
    pub b360_mirror_region: Vec<i32>,
    pub music_skin: String,
    pub deck_tiles: Vec<DeckTile>,
    pub swap_panels: bool,
    pub hardware_enabled: bool,
    pub touch_swap_xy: bool,
    pub touch_invert_x: bool,
    pub touch_invert_y: bool,
}

impl Default for StudioConfig {
    fn default() -> Self {
        Self {
            selected_scene: String::new(),
            vk03_layout: Layout::initial("vk03"),
            b360_layout: Layout::initial("b360"),
            vk03_panorama: "ocean".into(),
            b360_panorama: "ocean".into(),
            extra_sensors: false,
            warn_temp: 78,
            gestures: true,
            dim_restore: None,
            vk03_mode: "wallpaper".into(),
            b360_mode: "wallpaper".into(),
            vk03_wallpaper: "cyber_neon".into(),
            b360_wallpaper: "cyber_neon".into(),
            vk03_wallpaper_fx: "ambient".into(),
            b360_wallpaper_fx: "ambient".into(),
            vk03_wallpaper_hud: true,
            b360_wallpaper_hud: true,
            vk03_rotate: 270,
            b360_rotate: 0,
            vk03_fps: 18,
            b360_fps: 22,
            vk03_brightness: 1.0,
            b360_brightness: 1.0,
            vk03_fit: "blurpad".into(),
            b360_fit: "cover".into(),
            vk03_speed: 1.0,
            b360_speed: 1.0,
            vk03_loop_mode: "one".into(),
            b360_loop_mode: "one".into(),
            vk03_video_hud: true,
            b360_video_hud: false,
            vk03_media: String::new(),
            b360_media: String::new(),
            vk03_mirror_hwnd: 0,
            b360_mirror_hwnd: 0,
            vk03_mirror_monitor: 1,
            b360_mirror_monitor: 1,
            vk03_mirror_region: Vec::new(),
            b360_mirror_region: Vec::new(),
            music_skin: "bars".into(),
            deck_tiles: default_deck_tiles(),
            swap_panels: false,
            hardware_enabled: true,
            touch_swap_xy: true,
            touch_invert_x: false,
            touch_invert_y: true,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct HardwareStatus {
    pub mythcool_running: bool,
    pub vk03_connected: bool,
    pub b360_connected: bool,
    pub vk03_fps_actual: f32,
    pub b360_fps_actual: f32,
    pub vk03_sn: String,
    pub b360_sn: String,
    pub message: String,
    pub last_error: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MediaFileItem {
    pub name: String,
    pub path: String,
    pub size_mb: f64,
    pub ext: String,
    pub duration: f64,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct TouchApiStatus {
    pub available: bool,
    pub status: String,
    pub last_action: String,
    pub last_time: f64,
    pub last_xy: [f32; 2],
    pub last_raw_x: u16,
    pub last_raw_y: u16,
    pub last_raw_hex: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct FullStatus {
    pub version: &'static str,
    pub isolated: bool,
    pub scene_status: Value,
    pub health: Value,
    pub config: StudioConfig,
    pub hardware: HardwareStatus,
    pub touch: TouchApiStatus,
    pub video: Value,
    pub desk_revision: u64,
    pub pomodoro: PomodoroStatus,
    pub telemetry: TelemetrySnapshot,
    pub audio: AudioPublicSnapshot,
    pub media_files: Vec<MediaFileItem>,
    pub wallpapers: Vec<WallpaperEntry>,
    pub monitors: Vec<MonitorItem>,
    pub windows: Vec<WindowItem>,
    pub pet_merit: u32,
    pub dino_high_score: u32,
}

fn unix_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn encode_jpeg(img: &RgbImage, brightness: f32, quality: u8) -> Bytes {
    let mut out = Cursor::new(Vec::with_capacity(64 * 1024));
    let mut enc = JpegEncoder::new_with_quality(&mut out, quality);
    if brightness < 0.99 {
        let br = brightness.clamp(0.05, 1.0);
        let mut dimmed = img.clone();
        for px in dimmed.as_mut() {
            *px = (*px as f32 * br) as u8;
        }
        let _ = enc.encode_image(&dimmed);
    } else {
        let _ = enc.encode_image(img);
    }
    Bytes::from(out.into_inner())
}

impl HardwareStatus {
    fn disconnect(&mut self, role: &str) {
        if role == "vk03" {
            self.vk03_connected = false;
            self.vk03_fps_actual = 0.0;
            self.vk03_sn.clear();
        } else {
            self.b360_connected = false;
            self.b360_fps_actual = 0.0;
            self.b360_sn.clear();
        }
        self.update_message();
    }

    fn update_message(&mut self) {
        self.message = match (self.vk03_connected, self.b360_connected) {
            (true, true) => "双屏已就绪 · VK03 (960×360) + B360 (320×240) Rust 原生同步推流中",
            (true, false) => "VK03 在线，等待 B360 连接",
            (false, true) => "B360 在线，等待 VK03 连接",
            (false, false) => "等待屏幕连接，请检查 USB 线或驱动",
        }
        .into();
    }
}

pub struct DualScreenEngine {
    start_instant: Instant,
    running: Arc<AtomicBool>,
    pub config: Mutex<StudioConfig>,
    pub isolated: bool,
    calibration: Mutex<crate::calibration::Calibration>,
    change_lock: Mutex<()>,
    pub director: Mutex<Director>,
    save_error: Mutex<String>,
    config_revision: AtomicU64,
    render_threads: [OnceLock<thread::Thread>; 2],
    supervisor: OnceLock<thread::Thread>,
    static_reuses: AtomicU64,
    pub render_count: AtomicU64,
    pub preview_count: AtomicU64,
    gesture: Mutex<Option<(f32, f32, f32, f32, f64)>>,
    dependencies: Value,
    media_meta_cache: Mutex<HashMap<String, MediaMeta>>,

    pub telemetry: Arc<TelemetryProvider>,
    pub audio: Arc<AudioSmtcProvider>,
    pub video_vk03: Arc<FFmpegVideoSource>,
    pub video_b360: Arc<FFmpegVideoSource>,
    pub touch: Arc<Vk03TouchListener>,

    pub wallpaper_renderer: LiveWallpaperRenderer,
    pub music_renderer: MusicStationRenderer,
    pub deck_renderer: CyberDeckRenderer,
    pub clock_renderer: FlipClockPomodoroRenderer,
    pub pet_renderer: PixelPetRenderer,
    pub matrix_renderer: MatrixRainRenderer,
    pub dino_renderer: CyberDinoGameRenderer,

    last_touch_action: Mutex<(String, f64)>,

    panels: Mutex<HashMap<String, Arc<ValkyriePanel>>>,
    hw_status: Mutex<HardwareStatus>,

    preview_vk03_tx: watch::Sender<Bytes>,
    preview_b360_tx: watch::Sender<Bytes>,
}

impl DualScreenEngine {
    pub fn new(isolated: bool) -> Arc<Self> {
        let paths = app_paths();
        let (mut cfg, error) = Self::load_config(&paths.config_path);
        if isolated {
            cfg.hardware_enabled = false;
            cfg.extra_sensors = false;
        }
        cfg.vk03_layout = cfg.vk03_layout.normalize("vk03");
        cfg.b360_layout = cfg.b360_layout.normalize("b360");
        cfg.deck_tiles = CyberDeckRenderer::normalize_tiles(cfg.deck_tiles);
        if !VALID_MODES.contains(&cfg.vk03_mode.as_str()) {
            cfg.vk03_mode = "wallpaper".into();
        }
        if !VALID_MODES.contains(&cfg.b360_mode.as_str()) {
            cfg.b360_mode = "wallpaper".into();
        }
        let telemetry = TelemetryProvider::new(60);
        telemetry.set_options(cfg.extra_sensors, cfg.warn_temp);
        let wallpaper_renderer = LiveWallpaperRenderer::new();
        let wp_list = wallpaper_renderer.list_wallpapers();
        if let Some(first) = wp_list.first() {
            if b360::owns(&cfg.vk03_wallpaper)
                || !wp_list.iter().any(|w| w.id == cfg.vk03_wallpaper)
            {
                cfg.vk03_wallpaper = first.id.clone();
            }
            if !wp_list.iter().any(|w| w.id == cfg.b360_wallpaper) {
                cfg.b360_wallpaper = first.id.clone();
            }
        }

        let playlist_dir = paths.media_dir.clone();
        let playlist_fn = Arc::new(move || list_media_paths_in(&playlist_dir));

        let deck_renderer = CyberDeckRenderer::new(cfg.deck_tiles.clone());
        let touch =
            Vk03TouchListener::new(cfg.touch_swap_xy, cfg.touch_invert_x, cfg.touch_invert_y);

        let (vk_tx, _vk_rx) = watch::channel(Bytes::new());
        let (b_tx, _b_rx) = watch::channel(Bytes::new());

        let engine = Arc::new(Self {
            start_instant: Instant::now(),
            running: Arc::new(AtomicBool::new(false)),
            config: Mutex::new(cfg),
            isolated,
            calibration: Mutex::default(),
            change_lock: Mutex::new(()),
            director: Mutex::new(Director::load()),
            save_error: Mutex::new(error),
            config_revision: AtomicU64::new(1),
            render_threads: Default::default(),
            supervisor: OnceLock::new(),
            static_reuses: AtomicU64::new(0),
            render_count: AtomicU64::new(0),
            preview_count: AtomicU64::new(0),
            gesture: Mutex::new(None),
            dependencies: crate::sources::media_player::dependencies(),
            media_meta_cache: Mutex::new(HashMap::new()),
            telemetry,
            audio: AudioSmtcProvider::new(32),
            video_vk03: FFmpegVideoSource::new(960, 360, Some(playlist_fn.clone())),
            video_b360: FFmpegVideoSource::new(320, 240, Some(playlist_fn)),
            touch,
            wallpaper_renderer,
            music_renderer: MusicStationRenderer::new(),
            deck_renderer,
            clock_renderer: FlipClockPomodoroRenderer::new(),
            pet_renderer: PixelPetRenderer::new(),
            matrix_renderer: MatrixRainRenderer::new(),
            dino_renderer: CyberDinoGameRenderer::new(),
            last_touch_action: Mutex::new((String::new(), 0.0)),
            panels: Mutex::new(HashMap::new()),
            hw_status: Mutex::new(HardwareStatus {
                mythcool_running: false,
                vk03_connected: false,
                b360_connected: false,
                vk03_fps_actual: 0.0,
                b360_fps_actual: 0.0,
                vk03_sn: String::new(),
                b360_sn: String::new(),
                message: "初始化中...".into(),
                last_error: String::new(),
            }),
            preview_vk03_tx: vk_tx,
            preview_b360_tx: b_tx,
        });

        let weak = Arc::downgrade(&engine);
        engine.touch.set_callback(Arc::new(move |ev: TouchEvent| {
            if let Some(eng) = weak.upgrade() {
                eng.handle_touch(ev);
            }
        }));

        engine
    }

    pub fn elapsed_sec(&self) -> f32 {
        self.start_instant.elapsed().as_secs_f32()
    }

    fn load_config(path: &Path) -> (StudioConfig, String) {
        let legacy = path.with_file_name("studio_config.json");
        let v43 = path.with_file_name("studio_v43.json");
        let v42 = path.with_file_name("studio_v42.json");
        let v41 = path.with_file_name("studio_v41.json");
        let v4 = path.with_file_name("studio_v4.json");
        let source = if path.exists() {
            path
        } else if v43.exists() {
            v43.as_path()
        } else if v42.exists() {
            v42.as_path()
        } else if v41.exists() {
            v41.as_path()
        } else if v4.exists() {
            v4.as_path()
        } else {
            legacy.as_path()
        };
        if !source.exists() {
            return (StudioConfig::default(), String::new());
        }
        if let Some(cfg) = fs::read(source)
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
        {
            return (cfg, String::new());
        }
        (
            StudioConfig::default(),
            "配置读取失败，已使用默认设置。请检查配置文件。".into(),
        )
    }
    fn save_config(&self) {
        let cfg = self.config.lock().unwrap().clone();
        self.save_snapshot(&cfg);
    }

    fn save_snapshot(&self, cfg: &impl serde::Serialize) {
        let path = &app_paths().config_path;
        let mut error = self.save_error.lock().unwrap();
        if error.starts_with("配置读取失败")
            && path.exists()
            && fs::copy(
                path,
                path.with_extension(format!("{}.bak", rand::random::<u64>())),
            )
            .is_err()
        {
            return;
        }
        *error = crate::paths::save_json(path, cfg).err().unwrap_or_default();
    }
    pub fn start(self: &Arc<Self>) {
        if self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        self.telemetry.start();
        if !self.isolated {
            self.audio.start();
            let me_hw = Arc::clone(self);
            let _ = thread::Builder::new()
                .name("HWSupervisor".into())
                .spawn(move || me_hw.hardware_supervisor());
        } else {
            self.hw_status.lock().unwrap().message =
                "独立预览模式，USB、桌面捕获与系统控制已停用".into();
        }
        let cfg = self.config.lock().unwrap().clone();
        self.sync_video(&cfg, true, true);
        let auto = Arc::clone(self);
        let _ = thread::Builder::new()
            .name("SceneDirector".into())
            .spawn(move || {
                while auto.running.load(Ordering::Acquire) {
                    auto.clock_renderer.advance(auto.elapsed_sec());
                    auto.evaluate_rules();
                    thread::sleep(Duration::from_millis(800));
                }
            });
        let me_vk = Arc::clone(self);
        let _ = thread::Builder::new()
            .name("Render-VK03".into())
            .spawn(move || me_vk.screen_loop("vk03"));

        let me_b = Arc::clone(self);
        let _ = thread::Builder::new()
            .name("Render-B360".into())
            .spawn(move || me_b.screen_loop("b360"));
    }

    fn wake_screen(&self, role: &str) {
        if let Some(worker) = self.render_threads[usize::from(role == "b360")].get() {
            worker.unpark();
        }
    }
    fn invalidate_frames(&self) {
        self.config_revision.fetch_add(1, Ordering::Release);
        self.wake_screen("vk03");
        self.wake_screen("b360");
    }
    fn wake_supervisor(&self) {
        if let Some(worker) = self.supervisor.get() {
            worker.unpark();
        }
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        self.wake_supervisor();
        self.invalidate_frames();
        self.video_vk03.stop();
        self.video_b360.stop();
        self.touch.stop();
        self.audio.stop();
        self.telemetry.stop();
        self.release_hardware();
    }

    pub fn release_hardware(&self) {
        let old: Vec<_> = {
            let mut panels = self.panels.lock().unwrap();
            self.calibration.lock().unwrap().cancel();
            self.touch.stop();
            let mut st = self.hw_status.lock().unwrap();
            st.disconnect("vk03");
            st.disconnect("b360");
            st.last_error.clear();
            panels.drain().map(|(_, p)| p).collect()
        };
        for p in old {
            p.close();
        }
        self.wake_screen("vk03");
        self.wake_screen("b360");
    }

    pub fn switch_to_mythcool(&self) -> Value {
        if self.isolated {
            return json!({"ok":false,"message":"独立预览模式不操作设备"});
        }
        self.update_config_patch(&json!({"hardware_enabled":false}));
        if !Path::new(MYTHCOOL_EXE).exists() {
            return json!({"ok":false,"message":"已释放双屏，未找到 Myth.Cool，请手动启动"});
        }
        self.hw_status.lock().unwrap().message = "已安全释放双屏句柄，切回官方 Myth.Cool".into();
        if Path::new(MYTHCOOL_EXE).exists() && !is_mythcool_running() {
            if !shell_open("open", MYTHCOOL_EXE, None, false) {
                return json!({"ok": false, "message": "句柄已释放，但启动 Myth.Cool 失败"});
            }
        }
        json!({"ok": true, "message": "已释放双屏并拉起 Myth.Cool"})
    }

    pub fn request_close_mythcool_uac(&self) -> Value {
        if self.isolated {
            return json!({"ok":false,"message":"独立预览模式不操作设备"});
        }
        if !is_mythcool_running() {
            return self.resume_studio_hardware();
        }
        let ok = shell_open(
            "runas",
            "taskkill.exe",
            Some("/IM MythCool.exe /T /F"),
            true,
        );
        if ok {
            self.resume_studio_hardware();
            json!({"ok": true, "message": "已发起 Windows UAC 授权弹窗，确认后 2 秒内自动点亮双屏"})
        } else {
            json!({"ok": false, "message": "UAC 请求被取消，你也可以直接在系统托盘右键退出 Myth.Cool"})
        }
    }

    pub fn resume_studio_hardware(&self) -> Value {
        if self.isolated {
            return json!({"ok":false,"message":"独立预览模式不操作设备"});
        }
        self.update_config_patch(&json!({"hardware_enabled":true}));
        json!({"ok": true, "message": "已开启双屏硬件接管"})
    }

    pub fn toggle_night_dim(&self) -> Value {
        let _gate = self.change_lock.lock().unwrap();
        self.director.lock().unwrap().manual();
        let cfg = {
            let mut cfg = self.config.lock().unwrap();
            if let Some([v, b]) = cfg.dim_restore.take() {
                cfg.vk03_brightness = v;
                cfg.b360_brightness = b;
            } else {
                cfg.dim_restore = Some([cfg.vk03_brightness, cfg.b360_brightness]);
                cfg.vk03_brightness = cfg.vk03_brightness.min(0.35);
                cfg.b360_brightness = cfg.b360_brightness.min(0.35);
            }
            cfg.clone()
        };
        self.invalidate_frames();
        self.save_config();
        json!({"ok":true,"brightness":cfg.vk03_brightness,"config":cfg})
    }

    pub fn edit_scenes(&self, p: &Value) -> Result<Value, String> {
        let result = {
            let _gate = self.change_lock.lock().unwrap();
            let cfg = self.config.lock().unwrap().clone();
            let mut d = self.director.lock().unwrap();
            if p["op"] == "apply" {
                let mut scene = d
                    .book
                    .get(p["id"].as_str().unwrap_or(""))
                    .ok_or("场景不存在")?
                    .clone();
                d.manual();
                drop(d);
                scene.settings["selected_scene"] = json!(scene.id);
                let cfg = self.change_locked(&scene.settings, true);
                return Ok(json!({"ok":true,"config":cfg,"name":scene.name}));
            }
            let out = d.edit(p, &cfg, &self.wallpaper_renderer)?;
            if p["op"] == "import" {
                self.wallpaper_renderer.reload_catalog();
                self.invalidate_frames();
            }
            if matches!(p["op"].as_str(), Some("save" | "replace")) && d.active.is_none() {
                self.config.lock().unwrap().selected_scene =
                    out["id"].as_str().unwrap_or("").into();
                self.invalidate_frames();
                self.save_config();
            }
            out
        };
        self.evaluate_rules();
        Ok(result)
    }

    fn evaluate_rules(&self) {
        let _gate = self.change_lock.lock().unwrap();
        let mut d = self.director.lock().unwrap();
        if d.idle() {
            return;
        }
        if d.book.enabled && d.book.rules.iter().any(|r| r.enabled && r.kind == "music") {
            self.audio.request_audio(false);
        }
        let signals = d.signals(
            self.audio.snapshot().public.status == "PLAYING",
            self.telemetry.snapshot().gpu_temp,
            self.isolated,
        );
        let cfg = self.config.lock().unwrap().clone();
        let patch = d.step(&signals, &cfg);
        drop(d);
        if let Some(patch) = patch {
            self.change_locked(&patch, false);
        }
    }

    fn cycle_scene(&self, delta: i32) -> String {
        let _gate = self.change_lock.lock().unwrap();
        let cfg = self.config.lock().unwrap().clone();
        let current = crate::scenes::snapshot(&cfg);
        let mut d = self.director.lock().unwrap();
        let list = &d.book.scenes;
        if list.is_empty() {
            return "尚无已保存的场景".into();
        }
        let matches = |s: &crate::scenes::Scene| {
            s.settings
                .as_object()
                .is_some_and(|o| o.iter().all(|(k, v)| current[k] == *v))
        };
        let index = list
            .iter()
            .position(|s| s.id == cfg.selected_scene && matches(s))
            .or_else(|| list.iter().position(matches));
        let i = match index {
            Some(i) => (i as i32 + delta).rem_euclid(list.len() as i32) as usize,
            None if delta < 0 => list.len() - 1,
            _ => 0,
        };
        let mut next = list[i].clone();
        next.settings["selected_scene"] = json!(next.id);
        d.manual();
        drop(d);
        self.change_locked(&next.settings, true);
        next.name
    }

    pub fn update_config_patch(&self, patch: &Value) -> StudioConfig {
        let _gate = self.change_lock.lock().unwrap();
        let screen_change = patch.as_object().is_some_and(|obj| {
            obj.keys().any(|key| {
                crate::scenes::screen_setting(key)
                    || matches!(key.as_str(), "selected_scene" | "dim_restore")
            })
        });
        if screen_change {
            self.director.lock().unwrap().manual();
        } else {
            // Hardware, calibration and sensor changes keep the current rule and its original
            // display settings. Only the persistent baseline belongs in the startup profile.
            let baseline = self.director.lock().unwrap().baseline();
            if let Some(Value::Object(original)) = baseline {
                let current = self.change_locked(patch, false);
                let mut persistent = json!(&current);
                persistent.as_object_mut().unwrap().extend(original);
                self.save_snapshot(&persistent);
                return current;
            }
        }
        self.change_locked(patch, true)
    }

    fn change_locked(&self, patch: &Value, persist: bool) -> StudioConfig {
        let mut need_rebind = false;
        let mut restart_vk = false;
        let mut restart_b = false;

        let cfg_copy = {
            let mut cfg = self.config.lock().unwrap();
            let previous = cfg.clone();
            if let Some(obj) = patch.as_object() {
                if let Some(id) = obj.get("selected_scene").and_then(Value::as_str) {
                    cfg.selected_scene = id.chars().take(80).collect();
                }
                if obj.contains_key("vk03_brightness") || obj.contains_key("b360_brightness") {
                    cfg.dim_restore = None;
                }
                if let Some(v) = obj.get("dim_restore") {
                    cfg.dim_restore = serde_json::from_value(v.clone()).unwrap_or(None);
                }
                if let Some(v) = obj.get("gestures").and_then(Value::as_bool) {
                    cfg.gestures = v;
                }
                if let Some(v) = obj.get("extra_sensors").and_then(Value::as_bool) {
                    cfg.extra_sensors = !self.isolated && v;
                }
                if let Some(v) = obj.get("warn_temp").and_then(Value::as_i64) {
                    cfg.warn_temp = v.clamp(50, 110) as i32;
                }
                if let Some(v) = obj
                    .get("vk03_panorama")
                    .and_then(Value::as_str)
                    .filter(|v| matches!(*v, "ocean" | "orbit"))
                {
                    cfg.vk03_panorama = v.into();
                }
                if let Some(v) = obj
                    .get("b360_panorama")
                    .and_then(Value::as_str)
                    .filter(|v| matches!(*v, "ocean" | "orbit"))
                {
                    cfg.b360_panorama = v.into();
                }
                if let Some(l) = obj
                    .get("vk03_layout")
                    .and_then(|v| serde_json::from_value::<Layout>(v.clone()).ok())
                {
                    cfg.vk03_layout = l.normalize("vk03");
                }
                if let Some(l) = obj
                    .get("b360_layout")
                    .and_then(|v| serde_json::from_value::<Layout>(v.clone()).ok())
                {
                    cfg.b360_layout = l.normalize("b360");
                }

                if let Some(v) = obj.get("vk03_mode").and_then(|x| x.as_str()) {
                    if VALID_MODES.contains(&v) {
                        cfg.vk03_mode = v.into();
                    }
                }
                if let Some(v) = obj.get("b360_mode").and_then(|x| x.as_str()) {
                    if VALID_MODES.contains(&v) {
                        cfg.b360_mode = v.into();
                    }
                }
                if let Some(v) = obj.get("vk03_wallpaper").and_then(|x| x.as_str()) {
                    if !b360::owns(v) {
                        cfg.vk03_wallpaper = v.into();
                    }
                }
                if let Some(v) = obj.get("b360_wallpaper").and_then(|x| x.as_str()) {
                    cfg.b360_wallpaper = v.into();
                }
                if let Some(v) = obj.get("vk03_wallpaper_fx").and_then(|x| x.as_str()) {
                    if VALID_WALLPAPER_FX.contains(&v) {
                        cfg.vk03_wallpaper_fx = v.into();
                    }
                }
                if let Some(v) = obj.get("b360_wallpaper_fx").and_then(|x| x.as_str()) {
                    if VALID_WALLPAPER_FX.contains(&v) {
                        cfg.b360_wallpaper_fx = v.into();
                    }
                }
                if let Some(v) = obj.get("vk03_wallpaper_hud").and_then(|x| x.as_bool()) {
                    cfg.vk03_wallpaper_hud = v;
                }
                if let Some(v) = obj.get("b360_wallpaper_hud").and_then(|x| x.as_bool()) {
                    cfg.b360_wallpaper_hud = v;
                }
                if let Some(v) = obj.get("vk03_rotate").and_then(|x| x.as_i64()) {
                    cfg.vk03_rotate = if matches!(v, 0 | 90 | 180 | 270) {
                        v as i32
                    } else {
                        0
                    };
                }
                if let Some(v) = obj.get("b360_rotate").and_then(|x| x.as_i64()) {
                    cfg.b360_rotate = if matches!(v, 0 | 90 | 180 | 270) {
                        v as i32
                    } else {
                        0
                    };
                }
                if let Some(v) = obj.get("vk03_fps").and_then(|x| x.as_i64()) {
                    cfg.vk03_fps = (v as i32).clamp(5, 30);
                }
                if let Some(v) = obj.get("b360_fps").and_then(|x| x.as_i64()) {
                    cfg.b360_fps = (v as i32).clamp(5, 30);
                }
                if let Some(v) = obj.get("vk03_brightness").and_then(|x| x.as_f64()) {
                    cfg.vk03_brightness = ((v as f32).clamp(0.1, 1.0) * 100.0).round() / 100.0;
                }
                if let Some(v) = obj.get("b360_brightness").and_then(|x| x.as_f64()) {
                    cfg.b360_brightness = ((v as f32).clamp(0.1, 1.0) * 100.0).round() / 100.0;
                }
                if let Some(v) = obj.get("vk03_fit").and_then(|x| x.as_str()) {
                    if matches!(v, "cover" | "stretch" | "blurpad") && v != cfg.vk03_fit {
                        cfg.vk03_fit = v.into();
                        restart_vk = true;
                    }
                }
                if let Some(v) = obj.get("b360_fit").and_then(|x| x.as_str()) {
                    if matches!(v, "cover" | "stretch" | "blurpad") && v != cfg.b360_fit {
                        cfg.b360_fit = v.into();
                        restart_b = true;
                    }
                }
                if let Some(v) = obj.get("vk03_speed").and_then(|x| x.as_f64()) {
                    let s = ((v as f32).clamp(0.5, 2.0) * 100.0).round() / 100.0;
                    if (s - cfg.vk03_speed).abs() > 0.01 {
                        cfg.vk03_speed = s;
                        restart_vk = true;
                    }
                }
                if let Some(v) = obj.get("b360_speed").and_then(|x| x.as_f64()) {
                    let s = ((v as f32).clamp(0.5, 2.0) * 100.0).round() / 100.0;
                    if (s - cfg.b360_speed).abs() > 0.01 {
                        cfg.b360_speed = s;
                        restart_b = true;
                    }
                }
                if let Some(v) = obj.get("vk03_loop_mode").and_then(|x| x.as_str()) {
                    if matches!(v, "one" | "playlist") && v != cfg.vk03_loop_mode {
                        cfg.vk03_loop_mode = v.into();
                        restart_vk = true;
                    }
                }
                if let Some(v) = obj.get("b360_loop_mode").and_then(|x| x.as_str()) {
                    if matches!(v, "one" | "playlist") && v != cfg.b360_loop_mode {
                        cfg.b360_loop_mode = v.into();
                        restart_b = true;
                    }
                }
                if let Some(v) = obj.get("vk03_video_hud").and_then(|x| x.as_bool()) {
                    cfg.vk03_video_hud = v;
                }
                if let Some(v) = obj.get("b360_video_hud").and_then(|x| x.as_bool()) {
                    cfg.b360_video_hud = v;
                }
                if let Some(v) = obj.get("vk03_media").and_then(|x| x.as_str()) {
                    cfg.vk03_media = v.into();
                }
                if let Some(v) = obj.get("b360_media").and_then(|x| x.as_str()) {
                    cfg.b360_media = v.into();
                }
                if let Some(v) = obj.get("vk03_mirror_hwnd").and_then(|x| x.as_i64()) {
                    cfg.vk03_mirror_hwnd = v as isize;
                }
                if let Some(v) = obj.get("b360_mirror_hwnd").and_then(|x| x.as_i64()) {
                    cfg.b360_mirror_hwnd = v as isize;
                }
                if let Some(v) = obj.get("vk03_mirror_monitor").and_then(|x| x.as_u64()) {
                    cfg.vk03_mirror_monitor = v as usize;
                }
                if let Some(v) = obj.get("b360_mirror_monitor").and_then(|x| x.as_u64()) {
                    cfg.b360_mirror_monitor = v as usize;
                }
                if let Some(arr) = obj.get("vk03_mirror_region").and_then(|x| x.as_array()) {
                    cfg.vk03_mirror_region = arr
                        .iter()
                        .filter_map(|x| x.as_i64().map(|n| n as i32))
                        .collect();
                }
                if let Some(arr) = obj.get("b360_mirror_region").and_then(|x| x.as_array()) {
                    cfg.b360_mirror_region = arr
                        .iter()
                        .filter_map(|x| x.as_i64().map(|n| n as i32))
                        .collect();
                }
                if let Some(v) = obj.get("music_skin").and_then(|x| x.as_str()) {
                    if matches!(v, "bars" | "mirror" | "wave" | "lyrics") {
                        cfg.music_skin = v.into();
                    }
                }
                if let Some(v) = obj.get("deck_tiles") {
                    if let Ok(tiles) = serde_json::from_value::<Vec<DeckTile>>(v.clone()) {
                        cfg.deck_tiles = self.deck_renderer.set_tiles(tiles);
                    }
                }
                if let Some(v) = obj.get("swap_panels").and_then(|x| x.as_bool()) {
                    if v != cfg.swap_panels {
                        cfg.swap_panels = v;
                        need_rebind = true;
                    }
                }
                if let Some(v) = obj.get("hardware_enabled").and_then(|x| x.as_bool()) {
                    cfg.hardware_enabled = v && !self.isolated;
                    if !v {
                        need_rebind = true;
                    }
                }
                if let Some(v) = obj.get("touch_swap_xy").and_then(|x| x.as_bool()) {
                    cfg.touch_swap_xy = v;
                }
                if let Some(v) = obj.get("touch_invert_x").and_then(|x| x.as_bool()) {
                    cfg.touch_invert_x = v;
                }
                if let Some(v) = obj.get("touch_invert_y").and_then(|x| x.as_bool()) {
                    cfg.touch_invert_y = v;
                }
            }
            restart_vk |= cfg.vk03_mode != previous.vk03_mode
                || cfg.vk03_fps != previous.vk03_fps
                || cfg.vk03_media != previous.vk03_media
                || patch.get("vk03_media").is_some();
            restart_b |= cfg.b360_mode != previous.b360_mode
                || cfg.b360_fps != previous.b360_fps
                || cfg.b360_media != previous.b360_media
                || patch.get("b360_media").is_some();
            self.telemetry.set_options(cfg.extra_sensors, cfg.warn_temp);
            self.touch
                .set_calibration(cfg.touch_swap_xy, cfg.touch_invert_x, cfg.touch_invert_y);
            cfg.clone()
        };

        self.invalidate_frames();
        if persist {
            self.save_config();
        }
        if need_rebind {
            self.release_hardware();
        }
        if need_rebind || patch.get("hardware_enabled").is_some() {
            self.wake_supervisor();
        }
        self.sync_video(&cfg_copy, restart_vk, restart_b);
        cfg_copy
    }

    fn sync_video(&self, cfg: &StudioConfig, vk: bool, b: bool) {
        for (restart, source, mode, fit, fps, speed, loop_mode, player) in [
            (
                vk,
                &cfg.vk03_media,
                &cfg.vk03_mode,
                &cfg.vk03_fit,
                cfg.vk03_fps,
                cfg.vk03_speed,
                &cfg.vk03_loop_mode,
                &self.video_vk03,
            ),
            (
                b,
                &cfg.b360_media,
                &cfg.b360_mode,
                &cfg.b360_fit,
                cfg.b360_fps,
                cfg.b360_speed,
                &cfg.b360_loop_mode,
                &self.video_b360,
            ),
        ] {
            if !restart {
                continue;
            }
            if mode == "video" && !source.is_empty() && !(self.isolated && source.contains("://")) {
                player.play(source, fit, fps as f32, "", speed, loop_mode);
            } else {
                player.stop();
            }
        }
    }

    pub fn apply_preset(&self, preset: &str) -> StudioConfig {
        let patch = match preset {
            "layout" => json!({"vk03_mode":"layout","b360_mode":"layout"}),
            "ocean" | "orbit" => {
                json!({"vk03_mode":"panorama","b360_mode":"panorama","vk03_panorama":preset,"b360_panorama":preset})
            }
            "wallpaper" => json!({"vk03_mode": "wallpaper", "b360_mode": "wallpaper"}),
            "music" => json!({"vk03_mode": "music", "b360_mode": "music"}),
            "video" => json!({"vk03_mode": "video", "b360_mode": "video"}),
            "video_gauge" => json!({"vk03_mode": "video", "b360_mode": "deck"}),
            "deck" => json!({"vk03_mode": "deck", "b360_mode": "deck"}),
            "clock" => json!({"vk03_mode": "clock", "b360_mode": "clock"}),
            "pet" => json!({"vk03_mode": "pet", "b360_mode": "pet"}),
            "dino" => json!({"vk03_mode": "dino", "b360_mode": "dino"}),
            "matrix" => json!({"vk03_mode": "matrix", "b360_mode": "matrix"}),
            "mirror" => json!({"vk03_mode": "mirror", "b360_mode": "deck"}),
            "testcard" => json!({"vk03_mode": "testcard", "b360_mode": "testcard"}),
            _ => return self.config.lock().unwrap().clone(),
        };
        self.update_config_patch(&patch)
    }

    pub fn play_media(
        &self,
        target: &str,
        source: &str,
        fit_mode: Option<&str>,
        _display_name: &str,
        speed: Option<f32>,
        loop_mode: Option<&str>,
    ) -> Value {
        let cfg = self.config.lock().unwrap().clone();
        if !matches!(target, "vk03" | "b360" | "both") {
            return json!({"ok":false,"detail":"未知屏幕"});
        }
        let roles: Vec<&str> = if target == "both" {
            vec!["vk03", "b360"]
        } else {
            vec![target]
        };
        let mut map = serde_json::Map::new();
        for role in roles {
            match role {
                "vk03" => {
                    let fit = fit_mode.unwrap_or(&cfg.vk03_fit);
                    let spd = speed.unwrap_or(cfg.vk03_speed);
                    let lm = loop_mode.unwrap_or(&cfg.vk03_loop_mode);
                    map.insert("vk03_mode".into(), json!("video"));
                    map.insert("vk03_media".into(), json!(source));
                    map.insert("vk03_fit".into(), json!(fit));
                    map.insert("vk03_speed".into(), json!(spd));
                    map.insert("vk03_loop_mode".into(), json!(lm));
                }
                "b360" => {
                    let fit = fit_mode.unwrap_or(&cfg.b360_fit);
                    let spd = speed.unwrap_or(cfg.b360_speed);
                    let lm = loop_mode.unwrap_or(&cfg.b360_loop_mode);
                    map.insert("b360_mode".into(), json!("video"));
                    map.insert("b360_media".into(), json!(source));
                    map.insert("b360_fit".into(), json!(fit));
                    map.insert("b360_speed".into(), json!(spd));
                    map.insert("b360_loop_mode".into(), json!(lm));
                }
                _ => {}
            }
        }
        self.update_config_patch(&Value::Object(map));
        json!({
            "ok": true,
            "vk03": self.video_vk03.status(),
            "b360": self.video_b360.status(),
        })
    }

    pub fn apply_wallpaper(
        &self,
        target: &str,
        wp_id: &str,
        fx: Option<&str>,
        hud: Option<bool>,
    ) -> Value {
        if !matches!(target, "vk03" | "b360" | "both") {
            return json!({"ok":false,"detail":"未知屏幕"});
        }
        if b360::owns(wp_id) && target != "b360" {
            return json!({"ok":false,"detail":"此款仅适合 B360 水冷屏"});
        }
        let roles: Vec<&str> = if target == "both" {
            vec!["vk03", "b360"]
        } else {
            vec![target]
        };
        let mut map = serde_json::Map::new();
        for role in roles {
            map.insert(format!("{role}_mode"), json!("wallpaper"));
            map.insert(format!("{role}_wallpaper"), json!(wp_id));
            if let Some(f) = fx {
                if VALID_WALLPAPER_FX.contains(&f) {
                    map.insert(format!("{role}_wallpaper_fx"), json!(f));
                }
            }
            if let Some(h) = hud {
                map.insert(format!("{role}_wallpaper_hud"), json!(h));
            }
        }
        let cfg = self.update_config_patch(&Value::Object(map));
        json!({"ok": true, "config": cfg})
    }

    pub fn cycle_wallpaper(&self, target: &str) -> String {
        let mut items = self.wallpaper_renderer.list_wallpapers();
        if target != "b360" {
            items.retain(|item| !b360::owns(&item.id));
        }
        let order = self.director.lock().unwrap().book.gallery_order.clone();
        let position: HashMap<_, _> = order.into_iter().enumerate().map(|(i, k)| (k, i)).collect();
        items.sort_by_key(|item| position.get(&item.id).copied().unwrap_or(usize::MAX));
        if items.is_empty() {
            return String::new();
        }
        let cur = {
            let cfg = self.config.lock().unwrap();
            if target == "b360" {
                cfg.b360_wallpaper.clone()
            } else {
                cfg.vk03_wallpaper.clone()
            }
        };
        let nxt = match items.iter().position(|x| x.id == cur) {
            Some(i) => items[(i + 1) % items.len()].id.clone(),
            None => items[0].id.clone(),
        };
        self.apply_wallpaper(target, &nxt, None, None);
        format!("wallpaper:{nxt}")
    }

    pub fn add_custom_wallpaper(&self, filename: &str, content: &[u8], target: &str) -> Value {
        use std::io::Write;
        if !matches!(
            Path::new(filename)
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str(),
            "jpg" | "jpeg" | "bmp" | "png" | "webp" | "gif"
        ) || content.len() > 32 * 1024 * 1024
        {
            return json!({"ok":false,"detail":"请选择不超过 32 MB 的 JPG、PNG、BMP、GIF 或 WebP 图片"});
        }
        let expected = image::ImageFormat::from_path(filename).ok();
        let actual = image::guess_format(content).ok();
        if expected != actual || actual.is_none() {
            return json!({"ok":false,"detail":"图片格式与文件扩展名不一致"});
        }
        if let Err(message) = crate::renderers::art::Artwork::load(content) {
            return json!({"ok":false,"detail":message});
        }
        let (dest, mut file) =
            match crate::paths::unique_upload(&app_paths().custom_wallpapers_dir, filename, true) {
                Ok(v) => v,
                Err(e) => return json!({"ok":false,"detail":e}),
            };
        if let Err(e) = file.write_all(content) {
            drop(file);
            let _ = fs::remove_file(&dest);
            return json!({"ok": false, "detail": format!("保存失败: {e}")});
        }
        drop(file);
        self.wallpaper_renderer.reload_catalog();
        self.invalidate_frames();
        let stem = dest
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("wallpaper")
            .to_string();
        let wid = format!("custom_{stem}");
        if target != "library" {
            self.apply_wallpaper(target, &wid, None, None);
        }
        json!({"ok": true, "id": wid, "name": stem})
    }

    pub fn delete_media_file(&self, filename: &str) -> Value {
        let safe = sanitize_filename(filename);
        let dest = app_paths().media_dir.join(&safe);
        if !dest.is_file() {
            return json!({"ok": false, "message": "文件不存在"});
        }
        let dest_str = dest.to_string_lossy().to_string();
        let mut patch = json!({});
        {
            let cfg = self.config.lock().unwrap();
            if cfg.vk03_media == dest_str {
                patch["vk03_media"] = json!("");
            }
            if cfg.b360_media == dest_str {
                patch["b360_media"] = json!("");
            }
        }
        if self.video_vk03.status().source == dest_str {
            patch["vk03_mode"] = json!("wallpaper");
            patch["vk03_media"] = json!("");
            self.video_vk03.stop();
        }
        if self.video_b360.status().source == dest_str {
            patch["b360_mode"] = json!("wallpaper");
            patch["b360_media"] = json!("");
            self.video_b360.stop();
        }
        let trash = app_paths().media_dir.join("已移除");
        if let Err(e) = fs::create_dir_all(&trash) {
            return json!({"ok":false,"detail":e.to_string()});
        }
        let saved = trash.join(format!("{:08x}-{safe}", rand::random::<u32>()));
        match fs::rename(&dest, &saved) {
            Ok(_) => {
                if patch.as_object().is_some_and(|p| !p.is_empty()) {
                    self.update_config_patch(&patch);
                }
                self.media_meta_cache.lock().unwrap().remove(&dest_str);
                json!({"ok": true, "message": format!("{safe} 已移至媒体库的「已移除」目录")})
            }
            Err(e) => json!({"ok": false, "message": format!("删除失败: {e}")}),
        }
    }

    pub fn last_touch_action_str(&self) -> String {
        self.last_touch_action.lock().unwrap().0.clone()
    }

    pub fn gesture_action(&self, kind: &str) -> String {
        let a = match kind {
            "left" => self.cycle_scene(1),
            "right" => self.cycle_scene(-1),
            "up" | "down" => {
                let cfg = self.config.lock().unwrap().clone();
                let d = if kind == "up" { 0.1 } else { -0.1 };
                self.update_config_patch(&json!({"vk03_brightness":cfg.vk03_brightness+d,"b360_brightness":cfg.b360_brightness+d}));
                "已调整双屏亮度".into()
            }
            "hold" => {
                self.toggle_night_dim();
                "已切换夜间亮度".into()
            }
            _ => return String::new(),
        };
        *self.last_touch_action.lock().unwrap() = (a.clone(), unix_now());
        a
    }

    pub fn calibration(&self, command: &str) -> Value {
        let mut cal = self.calibration.lock().unwrap();
        match command {
            "start" => {
                if !self.touch.snapshot().available || self.isolated {
                    return json!({"ok":false,"detail":"需要连接机箱触控屏"});
                }
                self.gesture.lock().unwrap().take();
                cal.start();
            }
            "status" => return cal.status(),
            "cancel" => cal.cancel(),
            "apply" => {
                let Some(patch) = cal.patch() else {
                    return json!({"ok":false,"detail":"请重新完成三次采样"});
                };
                drop(cal);
                self.update_config_patch(&patch);
                return json!({"ok":true});
            }
            _ => return json!({"ok":false,"detail":"未知操作"}),
        }
        self.invalidate_frames();
        cal.status()
    }

    fn handle_touch(&self, mut ev: TouchEvent) {
        if self.calibration.lock().unwrap().receive(&ev) {
            self.invalidate_frames();
            return;
        }
        if ev.kind != "tap" && ev.kind != "synthetic" {
            if !self.config.lock().unwrap().gestures {
                return;
            }
            let mut gesture = self.gesture.lock().unwrap();
            match ev.kind.as_str() {
                "down" => {
                    *gesture = Some((ev.x, ev.y, ev.x, ev.y, ev.timestamp));
                    return;
                }
                "move" => {
                    if let Some(point) = gesture.as_mut() {
                        point.2 = ev.x;
                        point.3 = ev.y;
                    }
                    return;
                }
                "up" => {
                    let Some((x, y, ex, ey, when)) = gesture.take() else {
                        return;
                    };
                    drop(gesture);
                    // Many panels report zeros on lift, so use the last contact coordinates.
                    let dx = ex - x;
                    let dy = ey - y;
                    let kind = if dx.abs() >= 0.15 && dx.abs() > dy.abs() * 0.72 {
                        if dx < 0. {
                            "left"
                        } else {
                            "right"
                        }
                    } else if dy.abs() >= 0.23 {
                        if dy < 0. {
                            "up"
                        } else {
                            "down"
                        }
                    } else if ev.timestamp - when >= 0.8 {
                        "hold"
                    } else {
                        ""
                    };
                    if !kind.is_empty() {
                        self.gesture_action(kind);
                        return;
                    }
                    if dx.abs() > 0.08 || dy.abs() > 0.14 {
                        return;
                    }
                    ev.x = x;
                    ev.y = y;
                }
                _ => return,
            }
        } else if ev.kind == "tap" {
            if self.config.lock().unwrap().gestures {
                return;
            }
        }
        *self.last_touch_action.lock().unwrap() = (String::new(), unix_now());
        let now = self.elapsed_sec();
        let (mode, b360_mode) = {
            let c = self.config.lock().unwrap();
            (c.vk03_mode.clone(), c.b360_mode.clone())
        };
        // Button layers take priority. A miss on an interactive paper never cycles it.
        let surface = {
            let cfg = self.config.lock().unwrap();
            let id = match mode.as_str() {
                "wallpaper" => cfg.vk03_wallpaper.as_str(),
                "layout"
                    if matches!(cfg.vk03_layout.background.as_str(), "wallpaper" | "ambient")
                        && cfg.vk03_layout.hit(ev.x, ev.y).is_none() =>
                {
                    cfg.vk03_layout.wallpaper.as_str()
                }
                _ => "",
            };
            (id == "paper_tasks" || crate::renderers::desk_tools::owns(id)).then(|| id.to_owned())
        };
        if let Some(id) = surface {
            if let Some(msg) = self.wallpaper_renderer.papers.tap(&id, ev.x, ev.y) {
                *self.last_touch_action.lock().unwrap() = (msg, unix_now());
            }
            return;
        }
        let action_opt: Option<String> = match mode.as_str() {
            "layout" => self.config.lock().unwrap().vk03_layout.hit(ev.x, ev.y),
            "panorama" => {
                let theme = if self.config.lock().unwrap().vk03_panorama == "ocean" {
                    "orbit"
                } else {
                    "ocean"
                };
                self.apply_preset(theme);
                Some(if theme == "orbit" {
                    "星轨巡航".into()
                } else {
                    "潮汐漫游".into()
                })
            }
            "music" => self.music_renderer.hit_test_vk03(ev.x, ev.y, now),
            "deck" => self.deck_renderer.hit_test_vk03(ev.x, ev.y, now),
            "clock" => self.clock_renderer.hit_test_vk03(ev.x, ev.y, now),
            "pet" => Some(self.pet_renderer.on_touch_vk03(ev.x, ev.y, now)),
            "dino" => Some(self.dino_renderer.on_touch_vk03()),
            "video" => {
                let paused = self.video_vk03.toggle_pause();
                Some(
                    if paused {
                        "video:paused"
                    } else {
                        "video:playing"
                    }
                    .into(),
                )
            }
            "wallpaper" => {
                let tgt = if b360_mode == "wallpaper" {
                    "both"
                } else {
                    "vk03"
                };
                Some(self.cycle_wallpaper(tgt))
            }
            _ => None,
        };

        let Some(mut action) = action_opt else { return };
        if action.is_empty() {
            return;
        }

        if action == "scene:next" || action == "scene:prev" {
            action = self.cycle_scene(if action == "scene:next" { 1 } else { -1 });
        } else if self.isolated
            && ["hotkey:", "media:", "url:", "app:"]
                .iter()
                .any(|prefix| action.starts_with(prefix))
        {
            action = "预览模式不触发系统操作".into();
        } else if let Some(mk) = action.strip_prefix("media:") {
            self.audio.media_action(mk);
        } else if action == "dim:toggle" {
            self.toggle_night_dim();
        } else if action == "pomodoro:toggle" {
            self.clock_renderer.toggle(now);
        } else if action == "pomodoro:reset" {
            self.clock_renderer.reset();
        } else if action == "mode:next" {
            let cycle = [
                "wallpaper",
                "music",
                "deck",
                "clock",
                "pet",
                "dino",
                "matrix",
                "video",
            ];
            let nxt = cycle
                .iter()
                .position(|&m| m == mode)
                .map(|i| cycle[(i + 1) % cycle.len()])
                .unwrap_or("music");
            self.apply_preset(nxt);
        } else if let Some(preset) = action.strip_prefix("mode:") {
            self.apply_preset(preset);
        } else if action.starts_with("hotkey:")
            || action.starts_with("url:")
            || action.starts_with("app:")
        {
            let res = execute_macro_action(&action);
            if !res.is_empty() {
                action = res;
            }
        }

        *self.last_touch_action.lock().unwrap() = (action, unix_now());
    }

    fn hardware_supervisor(&self) {
        let _ = self.supervisor.set(thread::current());
        let mut last_scan = None::<Instant>;
        while self.running.load(Ordering::SeqCst) {
            let mc_running = is_mythcool_running();
            let (hw_enabled, swap) = {
                let c = self.config.lock().unwrap();
                (c.hardware_enabled, c.swap_panels)
            };
            self.hw_status.lock().unwrap().mythcool_running = mc_running;

            if !hw_enabled {
                if !self.panels.lock().unwrap().is_empty() {
                    self.release_hardware();
                }
                self.hw_status.lock().unwrap().message = "硬件推流已暂停（仅预览模式）".into();
                thread::park_timeout(Duration::from_secs(2));
                continue;
            }

            if mc_running {
                if !self.panels.lock().unwrap().is_empty() {
                    self.release_hardware();
                }
                self.hw_status.lock().unwrap().message =
                    "检测到 Myth.Cool 正在占用屏幕 — 退出 Myth.Cool 后 2 秒内自动点亮双屏".into();
                thread::park_timeout(Duration::from_secs(2));
                continue;
            }

            let active = {
                let p = self.panels.lock().unwrap();
                if p.len() == 2 {
                    None
                } else {
                    Some(
                        p.values()
                            .map(|panel| panel.info.clone())
                            .collect::<Vec<_>>(),
                    )
                }
            };
            if let Some(active) = active {
                // Bound rescans if a flaky port repeatedly drops the first write.
                if let Some(delay) =
                    last_scan.and_then(|t| Duration::from_millis(500).checked_sub(t.elapsed()))
                {
                    thread::park_timeout(delay);
                    continue;
                }
                last_scan = Some(Instant::now());
                match discover_panels(&active, swap) {
                    Err(e) => {
                        self.hw_status.lock().unwrap().last_error = e;
                    }
                    Ok(discovered) if discovered.is_empty() => {
                        self.hw_status.lock().unwrap().update_message();
                    }
                    Ok(discovered) => {
                        for info in discovered {
                            let role = info.role.clone();
                            if role != "vk03" && role != "b360" {
                                continue;
                            }
                            if self.panels.lock().unwrap().contains_key(&role) {
                                continue;
                            }

                            let sn_label = if !info.flash_sn.is_empty() {
                                info.flash_sn.clone()
                            } else {
                                info.composite_parent.clone()
                            };
                            let panel = Arc::new(ValkyriePanel::new(info));
                            match panel.connect() {
                                Ok(()) => {
                                    let cfg = self.config.lock().unwrap();
                                    if !cfg.hardware_enabled
                                        || !self.running.load(Ordering::Relaxed)
                                        || cfg.swap_panels != swap
                                    {
                                        panel.close();
                                        continue;
                                    }
                                    let mut panels = self.panels.lock().unwrap();
                                    panels.insert(role.clone(), panel);
                                    drop(cfg);
                                    if role == "vk03" {
                                        self.touch.start();
                                    }
                                    let mut st = self.hw_status.lock().unwrap();
                                    if role == "vk03" {
                                        st.vk03_connected = true;
                                        st.vk03_sn = sn_label;
                                    } else {
                                        st.b360_connected = true;
                                        st.b360_sn = sn_label;
                                    }
                                    st.update_message();
                                    if (st.vk03_connected && st.b360_connected)
                                        || st.last_error.starts_with(&role)
                                    {
                                        st.last_error.clear();
                                    }
                                    self.wake_screen(&role);
                                }
                                Err(e) => {
                                    panel.close();
                                    self.hw_status.lock().unwrap().last_error =
                                        format!("{role}: {e}");
                                }
                            }
                        }
                    }
                }
            }

            thread::park_timeout(Duration::from_secs(2));
        }
    }

    fn render_placeholder(role: &str, title: &str, subtitle: &str) -> RgbImage {
        let (w, h) = if role == "vk03" {
            (960, 360)
        } else {
            (320, 240)
        };
        let mut c = Canvas::new(w, h, [10, 14, 26]);
        c.stroke_rect(
            2.0,
            2.0,
            (w - 4) as f32,
            (h - 4) as f32,
            2.0,
            [0, 200, 255, 255],
        );
        if role == "vk03" {
            c.draw_text(64.0, 120.0, title, 34.0, FontKind::Cn, [245, 250, 255, 255]);
            c.draw_text(
                64.0,
                178.0,
                subtitle,
                22.0,
                FontKind::Cn,
                [130, 190, 235, 255],
            );
        } else {
            c.draw_text(24.0, 86.0, title, 22.0, FontKind::Cn, [245, 250, 255, 255]);
            c.draw_text(
                24.0,
                126.0,
                subtitle,
                15.0,
                FontKind::Cn,
                [130, 190, 235, 255],
            );
        }
        c.to_rgb()
    }

    pub fn render_one(&self, role: &str, now: f32) -> RgbImage {
        if role == "vk03" {
            if let Some(pic) = self.calibration.lock().unwrap().frame() {
                return pic;
            }
        }
        let cfg = self.config.lock().unwrap().clone();
        let mode = if role == "vk03" {
            &cfg.vk03_mode
        } else {
            &cfg.b360_mode
        };

        match mode.as_str() {
            "layout" => {
                let spec = if role == "vk03" {
                    &cfg.vk03_layout
                } else {
                    &cfg.b360_layout
                };
                if let Some(spectrum) = spec.audio_demand() {
                    self.audio.request_audio(spectrum);
                }
                spec.render(
                    role,
                    &self.wallpaper_renderer,
                    &self.telemetry.snapshot(),
                    &self.audio.snapshot(),
                    &self.clock_renderer.status(),
                    now,
                )
            }
            "panorama" => panorama::render_canvas(
                role,
                if role == "vk03" {
                    &cfg.vk03_panorama
                } else {
                    &cfg.b360_panorama
                },
                now,
            )
            .to_rgb(),
            "wallpaper" => {
                let (wp_id, fx, hud) = if role == "vk03" {
                    (
                        &cfg.vk03_wallpaper,
                        &cfg.vk03_wallpaper_fx,
                        cfg.vk03_wallpaper_hud,
                    )
                } else {
                    (
                        &cfg.b360_wallpaper,
                        &cfg.b360_wallpaper_fx,
                        cfg.b360_wallpaper_hud,
                    )
                };
                if role == "b360" && b360::meter(wp_id) {
                    return b360::render(wp_id, &self.telemetry.snapshot());
                }
                let tel = if hud {
                    Some(self.telemetry.snapshot())
                } else {
                    None
                };
                let media = if fx == "audio" && !crate::renderers::desk::owns(wp_id) {
                    self.audio.request_audio(true);
                    Some(self.audio.snapshot())
                } else {
                    None
                };
                self.wallpaper_renderer.render(
                    role,
                    wp_id,
                    fx,
                    hud,
                    tel.as_ref(),
                    media.as_ref(),
                    now,
                )
            }
            "music" => {
                self.audio.request_audio(true);
                let snap = self.audio.snapshot();
                if role == "vk03" {
                    self.music_renderer.render_vk03(&snap, now, &cfg.music_skin)
                } else {
                    self.music_renderer.render_b360(&snap, now)
                }
            }
            "deck" => {
                let tel = self.telemetry.snapshot();
                if role == "vk03" {
                    self.deck_renderer.render_vk03(&tel, now)
                } else {
                    self.deck_renderer.render_b360(&tel)
                }
            }
            "clock" => {
                let tel = self.telemetry.snapshot();
                if role == "vk03" {
                    self.clock_renderer.render_vk03(&tel, now)
                } else {
                    self.clock_renderer.render_b360(&tel, now)
                }
            }
            "pet" => {
                let tel = self.telemetry.snapshot();
                if role == "vk03" {
                    self.pet_renderer.render_vk03(&tel, now)
                } else {
                    self.pet_renderer.render_b360(&tel, now)
                }
            }
            "dino" => {
                if role == "vk03" {
                    self.dino_renderer.render_vk03(now)
                } else {
                    self.dino_renderer.render_b360()
                }
            }
            "matrix" => {
                let tel = self.telemetry.snapshot();
                if role == "vk03" {
                    self.matrix_renderer.render_vk03(&tel, now)
                } else {
                    self.matrix_renderer.render_b360(&tel, now)
                }
            }
            "testcard" => {
                let hw = self.hw_status.lock().unwrap().clone();
                if role == "vk03" {
                    render_vk03_testcard(now, hw.vk03_fps_actual, &hw.vk03_sn)
                } else {
                    render_b360_testcard(now, hw.b360_fps_actual)
                }
            }
            "video" => {
                let (player, hud) = if role == "vk03" {
                    (&self.video_vk03, cfg.vk03_video_hud)
                } else {
                    (&self.video_b360, cfg.b360_video_hud)
                };
                if let Some(frame) = player.get_frame() {
                    if hud {
                        return apply_hud_overlay(&frame, role, &self.telemetry.snapshot());
                    }
                    return (*frame).clone();
                }
                let st = player.status();
                if !st.error.is_empty() {
                    let msg: String = st.error.chars().take(40).collect();
                    Self::render_placeholder(role, "播放出错", &msg)
                } else if !st.source.is_empty() {
                    Self::render_placeholder(
                        role,
                        "正在准备画面",
                        &st.name.chars().take(32).collect::<String>(),
                    )
                } else {
                    Self::render_placeholder(
                        role,
                        "等待拖入视频 / GIF / B站链接",
                        "打开媒体播放选择内置演示片或本地文件",
                    )
                }
            }
            "mirror" => {
                if self.isolated {
                    return Self::render_placeholder(role, "独立预览", "此模式不捕获桌面");
                }
                let (w, h, hwnd, mon, region, hud) = if role == "vk03" {
                    (
                        960,
                        360,
                        cfg.vk03_mirror_hwnd,
                        cfg.vk03_mirror_monitor,
                        &cfg.vk03_mirror_region,
                        cfg.vk03_video_hud,
                    )
                } else {
                    (
                        320,
                        240,
                        cfg.b360_mirror_hwnd,
                        cfg.b360_mirror_monitor,
                        &cfg.b360_mirror_region,
                        cfg.b360_video_hud,
                    )
                };
                if let Some(frame) = grab_screen_frame(w, h, hwnd, mon, region, "cover") {
                    if hud {
                        return apply_hud_overlay(&frame, role, &self.telemetry.snapshot());
                    }
                    return frame;
                }
                Self::render_placeholder(role, "桌面镜像准备中", "请选择要投屏的显示器、窗口或区域")
            }
            other => Self::render_placeholder(role, "VALKYRIE DUAL STUDIO", other),
        }
    }

    fn screen_loop(&self, role: &'static str) {
        let mut fps_window_t = Instant::now();
        let mut fps_cnt = 0u32;
        let mut last_preview_t = Instant::now() - Duration::from_secs(2);
        let mut last_render_t = last_preview_t;
        let mut revision = 0;
        let mut had_preview = false;
        let _ = self.render_threads[usize::from(role == "b360")].set(thread::current());
        let mut last_panel = Weak::<ValkyriePanel>::new();
        let mut still: Option<RgbImage> = None;
        let mut cached_jpeg = Bytes::new();
        let sender = if role == "vk03" {
            &self.preview_vk03_tx
        } else {
            &self.preview_b360_tx
        };
        let player = if role == "vk03" {
            &self.video_vk03
        } else {
            &self.video_b360
        };
        while self.running.load(Ordering::Acquire) {
            let panel_opt = self.panels.lock().unwrap().get(role).cloned();
            let preview = sender.receiver_count() > 0;
            let connected = panel_opt.is_some();
            player.set_demand(connected || preview);
            if !preview && had_preview {
                sender.send_replace(Bytes::new());
                cached_jpeg = Bytes::new();
            }
            if !connected && !preview {
                still = None;
                had_preview = false;
                last_panel = Weak::new();
                // New viewers and newly attached devices signal us immediately.
                thread::park_timeout(Duration::from_secs(2));
                continue;
            }
            let loop_t0 = Instant::now();
            let rev = self.config_revision.load(Ordering::Acquire);
            let attached = panel_opt
                .as_ref()
                .is_some_and(|panel| last_panel.as_ptr() != Arc::as_ptr(panel));
            let changed = revision != rev || attached || (!had_preview && preview);
            if attached || !connected {
                last_panel = panel_opt.as_ref().map(Arc::downgrade).unwrap_or_default();
            }
            if attached {
                fps_window_t = Instant::now();
                fps_cnt = 0;
            }
            had_preview = preview;
            let (target_fps, rotate, brightness, static_wallpaper) = {
                let cfg = self.config.lock().unwrap();
                let (fps, rot, br, mode, fx, layout) = if role == "vk03" {
                    (
                        cfg.vk03_fps,
                        cfg.vk03_rotate,
                        cfg.vk03_brightness,
                        &cfg.vk03_mode,
                        &cfg.vk03_wallpaper_fx,
                        &cfg.vk03_layout,
                    )
                } else {
                    (
                        cfg.b360_fps,
                        cfg.b360_rotate,
                        cfg.b360_brightness,
                        &cfg.b360_mode,
                        &cfg.b360_wallpaper_fx,
                        &cfg.b360_layout,
                    )
                };
                let cap = if !connected {
                    fps.clamp(5, 12)
                } else {
                    fps.clamp(5, 30)
                };
                let fps = match mode.as_str() {
                    "wallpaper" if role == "b360" && b360::meter(&cfg.b360_wallpaper) => 1,
                    "wallpaper"
                        if fx == "static"
                            || crate::renderers::desk::owns(if role == "vk03" {
                                &cfg.vk03_wallpaper
                            } else {
                                &cfg.b360_wallpaper
                            }) =>
                    {
                        1
                    }
                    "layout" if !layout.dynamic(&self.wallpaper_renderer) => 1,
                    "clock" if self.last_touch_action.lock().unwrap().1 + 0.5 < unix_now() => 2,
                    "video" if player.is_still() => 1,
                    _ => cap,
                };
                let (wallpaper, hud) = if role == "vk03" {
                    (&cfg.vk03_wallpaper, cfg.vk03_wallpaper_hud)
                } else {
                    (&cfg.b360_wallpaper, cfg.b360_wallpaper_hud)
                };
                let reusable = mode == "wallpaper"
                    && fx == "static"
                    && !hud
                    && !b360::meter(wallpaper)
                    && !crate::renderers::desk::owns(wallpaper);
                (fps as f64, rot, br, reusable)
            };
            let target_dur = Duration::from_secs_f64(1. / target_fps);
            if !changed && last_render_t.elapsed() < target_dur {
                // Keep live controls responsive even for modes with external state.
                let remaining = target_dur.saturating_sub(last_render_t.elapsed());
                if static_wallpaper {
                    thread::park_timeout(remaining);
                } else {
                    // On Windows, park_timeout rounds short waits to a coarser tick.
                    // Preserve the high-resolution sleep used for moving content.
                    thread::sleep(remaining.min(Duration::from_millis(50)));
                }
                continue;
            }
            // Keep the same display/stream heartbeat, but render and encode immutable
            // wallpaper pixels only once. Never cache a calibration overlay.
            let reusable =
                static_wallpaper && (role != "vk03" || !self.calibration.lock().unwrap().active());
            if revision != rev || !reusable {
                still = None;
                cached_jpeg = Bytes::new();
            }
            revision = rev;
            last_render_t = loop_t0;
            let fresh;
            let img = if let Some(existing) = still.as_ref() {
                self.static_reuses.fetch_add(1, Ordering::Relaxed);
                existing
            } else {
                fresh = self.render_one(role, self.elapsed_sec());
                self.render_count.fetch_add(1, Ordering::Relaxed);
                if reusable {
                    still.insert(fresh)
                } else {
                    &fresh
                }
            };
            if preview && (changed || last_preview_t.elapsed() >= Duration::from_millis(79)) {
                let jpg = if cached_jpeg.is_empty() {
                    let jpg = encode_jpeg(img, brightness, 84);
                    self.preview_count.fetch_add(1, Ordering::Relaxed);
                    if reusable {
                        cached_jpeg = jpg.clone();
                    }
                    jpg
                } else {
                    cached_jpeg.clone()
                };
                sender.send_replace(jpg);
                last_preview_t = loop_t0;
            }
            if let Some(panel) = panel_opt {
                if panel.is_connected() {
                    match panel.push_image(img, rotate, brightness, 2000, reusable.then_some(rev)) {
                        Ok(_) => {
                            fps_cnt += 1;
                            let win_elapsed = fps_window_t.elapsed().as_secs_f32();
                            if win_elapsed >= 1.0 {
                                let actual = ((fps_cnt as f32 / win_elapsed) * 10.0).round() / 10.0;
                                let panels = self.panels.lock().unwrap();
                                if !panels
                                    .get(role)
                                    .is_some_and(|current| Arc::ptr_eq(current, &panel))
                                {
                                    continue;
                                }
                                let mut st = self.hw_status.lock().unwrap();
                                if role == "vk03" {
                                    st.vk03_fps_actual = actual;
                                } else {
                                    st.b360_fps_actual = actual;
                                }
                                fps_cnt = 0;
                                fps_window_t = Instant::now();
                            }
                        }
                        Err(e) => {
                            panel.close();
                            let mut panels = self.panels.lock().unwrap();
                            if !panels.get(role).is_some_and(|p| Arc::ptr_eq(p, &panel)) {
                                continue;
                            }
                            panels.remove(role);
                            if role == "vk03" {
                                self.calibration.lock().unwrap().cancel();
                                self.touch.stop();
                            }
                            let mut st = self.hw_status.lock().unwrap();
                            st.disconnect(role);
                            st.last_error = format!("{role} 传输中断，正在重连：{e}");
                            drop(st);
                            drop(panels);
                            self.wake_supervisor();
                        }
                    }
                }
            }
        }
    }

    pub fn preview_jpeg(&self, role: &str) -> Bytes {
        let brightness = {
            let cfg = self.config.lock().unwrap();
            if role == "vk03" {
                cfg.vk03_brightness
            } else {
                cfg.b360_brightness
            }
        };
        encode_jpeg(&self.render_one(role, self.elapsed_sec()), brightness, 88)
    }

    pub fn layout_jpeg(&self, role: &str, spec: Layout) -> Bytes {
        if let Some(spectrum) = spec.audio_demand() {
            self.audio.request_audio(spectrum);
        }
        let img = spec.normalize(role).render(
            role,
            &self.wallpaper_renderer,
            &self.telemetry.snapshot(),
            &self.audio.snapshot(),
            &self.clock_renderer.status(),
            self.elapsed_sec(),
        );
        encode_jpeg(&img, 1., 90)
    }

    pub fn subscribe_preview(&self, role: &str) -> watch::Receiver<Bytes> {
        let rx = if role == "vk03" {
            self.preview_vk03_tx.subscribe()
        } else {
            self.preview_b360_tx.subscribe()
        };
        self.wake_screen(role);
        rx
    }

    pub fn list_media_files(&self) -> Vec<MediaFileItem> {
        let dir = &app_paths().media_dir;
        let Ok(rd) = fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut entries: Vec<(SystemTime, std::path::PathBuf, u64, String)> = rd
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                if !p.is_file() {
                    return None;
                }
                let ext = p.extension()?.to_str()?.to_ascii_lowercase();
                if !matches!(
                    ext.as_str(),
                    "mp4"
                        | "mkv"
                        | "webm"
                        | "mov"
                        | "avi"
                        | "gif"
                        | "webp"
                        | "png"
                        | "jpg"
                        | "jpeg"
                        | "bmp"
                ) {
                    return None;
                }
                let md = e.metadata().ok()?;
                let mt = md.modified().unwrap_or(UNIX_EPOCH);
                Some((mt, p, md.len(), ext))
            })
            .collect();
        entries.sort_by(|a, b| b.0.cmp(&a.0));

        let mut out = Vec::with_capacity(entries.len());
        for (_mt, p, sz, ext) in entries {
            let sp = p.to_string_lossy().to_string();
            let meta = {
                let cached = self.media_meta_cache.lock().unwrap().get(&sp).cloned();
                if let Some(m) = cached {
                    m
                } else {
                    let m =
                        if matches!(ext.as_str(), "mp4" | "mkv" | "webm" | "mov" | "avi" | "gif") {
                            probe_media_info(&sp)
                        } else {
                            MediaMeta::default()
                        };
                    self.media_meta_cache
                        .lock()
                        .unwrap()
                        .insert(sp.clone(), m.clone());
                    m
                }
            };
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("media")
                .to_string();
            out.push(MediaFileItem {
                name,
                path: sp,
                size_mb: ((sz as f64 / (1024.0 * 1024.0)) * 100.0).round() / 100.0,
                ext,
                duration: meta.duration,
                width: meta.width,
                height: meta.height,
            });
        }
        out
    }

    pub fn get_full_status(&self, full: bool) -> FullStatus {
        let t_snap: TouchSnapshot = self.touch.snapshot();
        let (last_act, last_t) = self.last_touch_action.lock().unwrap().clone();
        let audio = self.audio.snapshot().public;

        let scene_status = {
            let d = self.director.lock().unwrap();
            json!({"active":d.active,"suspended":d.suspended,"revision":d.revision,"message":d.message,"enabled":d.book.enabled})
        };
        let config = self.config.lock().unwrap().clone();
        let hardware = self.hw_status.lock().unwrap().clone();
        let health = json!({"dependencies":self.dependencies,"save_error":self.save_error.lock().unwrap().clone(),
            "static_reuses":self.static_reuses.load(Ordering::Relaxed),
            "renders":self.render_count.load(Ordering::Relaxed),"previews":self.preview_count.load(Ordering::Relaxed),
            "config_revision":self.config_revision.load(Ordering::Relaxed),
            "subscribers":[self.preview_vk03_tx.receiver_count(),self.preview_b360_tx.receiver_count()]});
        FullStatus {
            version: crate::paths::APP_VERSION,
            isolated: self.isolated,
            scene_status,
            health,
            config,
            hardware,
            touch: TouchApiStatus {
                available: t_snap.available,
                status: t_snap.status,
                last_action: last_act,
                last_time: last_t,
                last_xy: t_snap.last_xy,
                last_raw_x: t_snap.last_raw_x,
                last_raw_y: t_snap.last_raw_y,
                last_raw_hex: t_snap.last_raw_hex,
            },
            video: json!({
                "vk03": self.video_vk03.status(),
                "b360": self.video_b360.status(),
            }),
            desk_revision: self.wallpaper_renderer.papers.revision(),
            pomodoro: self.clock_renderer.status(),
            telemetry: self.telemetry.snapshot(),
            audio,
            media_files: if full {
                self.list_media_files()
            } else {
                vec![]
            },
            wallpapers: if full {
                self.wallpaper_renderer.list_wallpapers()
            } else {
                vec![]
            },
            monitors: if full && !self.isolated {
                list_monitors()
            } else {
                vec![]
            },
            windows: if full && !self.isolated {
                list_visible_windows()
            } else {
                vec![]
            },
            pet_merit: self.pet_renderer.merit_count(),
            dino_high_score: self.dino_renderer.high_score(),
        }
    }
}

fn list_media_paths_in(dir: &Path) -> Vec<String> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut items: Vec<(SystemTime, String)> = rd
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if !p.is_file() {
                return None;
            }
            let ext = p.extension()?.to_str()?.to_ascii_lowercase();
            if !matches!(
                ext.as_str(),
                "mp4"
                    | "mkv"
                    | "webm"
                    | "mov"
                    | "avi"
                    | "gif"
                    | "webp"
                    | "png"
                    | "jpg"
                    | "jpeg"
                    | "bmp"
            ) {
                return None;
            }
            let mt = e.metadata().ok()?.modified().unwrap_or(UNIX_EPOCH);
            Some((mt, p.to_string_lossy().to_string()))
        })
        .collect();
    items.sort_by(|a, b| b.0.cmp(&a.0));
    items.into_iter().map(|(_, p)| p).collect()
}

#[cfg(test)]
mod connection_tests {
    use super::*;
    #[test]
    fn lost_screen_clears_only_its_own_status() {
        let mut st = HardwareStatus {
            mythcool_running: false,
            vk03_connected: true,
            b360_connected: true,
            vk03_fps_actual: 24.,
            b360_fps_actual: 12.,
            vk03_sn: "A".into(),
            b360_sn: "B".into(),
            message: String::new(),
            last_error: String::new(),
        };
        st.disconnect("vk03");
        assert!(!st.vk03_connected && st.vk03_sn.is_empty());
        assert_eq!(st.vk03_fps_actual, 0.);
        assert!(st.b360_connected && st.message.contains("B360 在线"));
        assert_eq!(st.b360_sn, "B");
        assert_eq!(st.b360_fps_actual, 12.);
        st.disconnect("b360");
        assert!(st.b360_sn.is_empty() && st.message.contains("等待屏幕"));
        st.vk03_connected = true;
        st.b360_connected = true;
        st.update_message();
        assert!(st.message.contains("双屏已就绪"));
    }
}
