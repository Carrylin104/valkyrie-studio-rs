//! FFmpeg universal media player with blurpad/cover/stretch fit, speed, playlist auto-next, and ffprobe.

use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use image::{imageops, Rgb, RgbImage};
use serde::Serialize;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn unix_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn find_in_path(exe: &str) -> Option<PathBuf> {
    if let Ok(bin) = std::env::current_exe() {
        if let Some(folder) = bin.parent() {
            let p = folder.join("tools").join(exe);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let cand = dir.join(exe);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

pub fn dependencies() -> serde_json::Value {
    serde_json::json!({"ffmpeg":find_ffmpeg().is_some(),"ffprobe":find_ffprobe().is_some(),"ytdlp":find_in_path("yt-dlp.exe").is_some()})
}
fn is_photo(source: &str) -> bool {
    !source.contains("://")
        && matches!(
            Path::new(source)
                .extension()
                .and_then(|v| v.to_str())
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str(),
            "jpg" | "jpeg" | "bmp" | "png" | "webp"
        )
}
fn scan_winget_ffmpeg() -> Option<PathBuf> {
    let local_app = std::env::var_os("LOCALAPPDATA")?;
    let base = PathBuf::from(local_app)
        .join("Microsoft")
        .join("WinGet")
        .join("Packages");
    let entries = std::fs::read_dir(&base).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("Gyan.FFmpeg") {
            if let Ok(sub) = std::fs::read_dir(entry.path()) {
                for s in sub.flatten() {
                    let cand = s.path().join("bin").join("ffmpeg.exe");
                    if cand.is_file() {
                        return Some(cand);
                    }
                }
            }
        }
    }
    None
}

pub fn find_ffmpeg() -> Option<PathBuf> {
    if let Some(p) = find_in_path("ffmpeg.exe") {
        return Some(p);
    }
    if let Some(p) = scan_winget_ffmpeg() {
        return Some(p);
    }
    None
}

pub fn find_ffprobe() -> Option<PathBuf> {
    if let Some(p) = find_in_path("ffprobe.exe") {
        return Some(p);
    }
    let ff = find_ffmpeg()?;
    let cand = ff.with_file_name("ffprobe.exe");
    if cand.is_file() {
        return Some(cand);
    }
    None
}

#[derive(Debug, Clone, Default)]
pub struct MediaMeta {
    pub duration: f64,
    pub width: u32,
    pub height: u32,
}

pub fn probe_media_info(path: &str) -> MediaMeta {
    let Some(fp) = find_ffprobe() else {
        return MediaMeta::default();
    };
    if !Path::new(path).is_file() {
        return MediaMeta::default();
    }
    let out = Command::new(fp)
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height:format=duration",
            "-of",
            "json",
            path,
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let Ok(out) = out else {
        return MediaMeta::default();
    };
    if !out.status.success() {
        return MediaMeta::default();
    }
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else {
        return MediaMeta::default();
    };
    let width = v["streams"][0]["width"].as_u64().unwrap_or(0) as u32;
    let height = v["streams"][0]["height"].as_u64().unwrap_or(0) as u32;
    let duration = v["format"]["duration"]
        .as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .or_else(|| v["format"]["duration"].as_f64())
        .map(|d| (d * 10.0).round() / 10.0)
        .unwrap_or(0.0);
    MediaMeta {
        duration,
        width,
        height,
    }
}

fn resolve_stream_url(url: &str) -> String {
    let Some(ytdlp) = find_in_path("yt-dlp.exe") else {
        return url.to_string();
    };
    let out = Command::new(ytdlp)
        .args(["-g", "-f", "best[height<=720]/best", "--no-playlist", url])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    if let Ok(out) = out {
        if out.status.success() {
            if let Some(first) = String::from_utf8_lossy(&out.stdout).lines().next() {
                let s = first.trim();
                if !s.is_empty() {
                    return s.to_string();
                }
            }
        }
    }
    url.to_string()
}

#[derive(Debug, Clone, Serialize)]
pub struct VideoStatus {
    pub source: String,
    pub name: String,
    pub fit_mode: String,
    pub loop_mode: String,
    pub speed: f32,
    pub fps: f32,
    pub paused: bool,
    pub playing: bool,
    pub frames: u64,
    pub duration: f64,
    pub elapsed: f64,
    pub error: String,
    pub ffmpeg_ready: bool,
}

type PlaylistProvider = Arc<dyn Fn() -> Vec<String> + Send + Sync>;

struct PlayerState {
    source: String,
    display_name: String,
    fit_mode: String,
    loop_mode: String,
    speed: f32,
    fps: f32,
    paused: bool,
    running: bool,
    error: String,
    frame_count: u64,
    duration: f64,
    started_at: f64,
    latest: Option<Arc<RgbImage>>,
    generation: u64,
    child: Option<Child>,
}

pub struct FFmpegVideoSource {
    pub width: u32,
    pub height: u32,
    ffmpeg: Option<PathBuf>,
    demand: AtomicBool,
    playlist_provider: Option<PlaylistProvider>,
    state: Arc<Mutex<PlayerState>>,
}

impl FFmpegVideoSource {
    pub fn new(width: u32, height: u32, playlist_provider: Option<PlaylistProvider>) -> Arc<Self> {
        Arc::new(Self {
            width,
            height,
            ffmpeg: find_ffmpeg(),
            demand: AtomicBool::new(false),
            playlist_provider,
            state: Arc::new(Mutex::new(PlayerState {
                source: String::new(),
                display_name: String::new(),
                fit_mode: "blurpad".into(),
                loop_mode: "one".into(),
                speed: 1.0,
                fps: 20.0,
                paused: false,
                running: false,
                error: String::new(),
                frame_count: 0,
                duration: 0.0,
                started_at: 0.0,
                latest: None,
                generation: 0,
                child: None,
            })),
        })
    }

    pub fn set_demand(&self, needed: bool) {
        self.demand.store(needed, Ordering::Relaxed);
    }
    pub fn is_still(&self) -> bool {
        let s = self.state.lock().unwrap();
        !s.running || s.paused || (s.latest.is_some() && is_photo(&s.source))
    }

    pub fn status(&self) -> VideoStatus {
        let s = self.state.lock().unwrap();
        let elapsed = if s.running && s.started_at > 0.0 {
            let raw = s.frame_count as f64 / s.fps.max(1.) as f64 * s.speed as f64;
            let e = if s.duration > 0.5 {
                raw % s.duration
            } else {
                raw
            };
            (e * 10.0).round() / 10.0
        } else {
            0.0
        };
        VideoStatus {
            source: s.source.clone(),
            name: s.display_name.clone(),
            fit_mode: s.fit_mode.clone(),
            loop_mode: s.loop_mode.clone(),
            speed: s.speed,
            fps: s.fps,
            paused: s.paused,
            playing: s.running && !s.paused && !s.source.is_empty(),
            frames: s.frame_count,
            duration: s.duration,
            elapsed,
            error: s.error.clone(),
            ffmpeg_ready: self.ffmpeg.is_some(),
        }
    }

    pub fn toggle_pause(&self) -> bool {
        let mut s = self.state.lock().unwrap();
        if !s.running {
            return false;
        }
        s.paused = !s.paused;
        s.paused
    }

    pub fn get_frame(&self) -> Option<Arc<RgbImage>> {
        self.state.lock().unwrap().latest.clone()
    }

    pub fn stop(&self) {
        let child = {
            let mut s = self.state.lock().unwrap();
            s.running = false;
            s.paused = false;
            s.latest = None;
            s.frame_count = 0;
            s.source.clear();
            s.display_name.clear();
            s.error.clear();
            s.duration = 0.;
            s.generation = s.generation.wrapping_add(1);
            s.child.take()
        };
        if let Some(mut c) = child {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    pub fn play(
        self: &Arc<Self>,
        source: &str,
        fit_mode: &str,
        fps: f32,
        display_name: &str,
        speed: f32,
        loop_mode: &str,
    ) {
        self.stop();
        if self.ffmpeg.is_none() && !is_photo(source) {
            self.state.lock().unwrap().error = "未找到 ffmpeg.exe".into();
            return;
        }
        let spd = speed.clamp(0.5, 2.0);
        let target_fps = fps.clamp(5.0, 30.0);
        if !source.contains("://") && !Path::new(source).is_file() {
            self.state.lock().unwrap().error = "源文件已移动或删除，请重新选择".into();
            return;
        }
        let gen = {
            let mut s = self.state.lock().unwrap();
            s.source = source.to_string();
            s.display_name = if !display_name.is_empty() {
                display_name.to_string()
            } else {
                Path::new(source)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(source)
                    .to_string()
            };
            s.fit_mode = fit_mode.to_string();
            s.loop_mode = loop_mode.to_string();
            s.speed = spd;
            s.fps = target_fps;
            s.paused = false;
            s.running = true;
            s.error.clear();
            s.frame_count = 0;
            s.duration = 0.;
            s.started_at = unix_now();
            s.generation = s.generation.wrapping_add(1);
            s.generation
        };

        let me = Arc::clone(self);
        let src_owned = source.to_string();
        let fit_owned = fit_mode.to_string();
        let loop_owned = loop_mode.to_string();
        let _ = thread::Builder::new()
            .name(format!("FFmpeg-{}x{}", self.width, self.height))
            .spawn(move || me.decode_loop(gen, src_owned, fit_owned, target_fps, spd, loop_owned));
    }

    fn build_filter(&self, fit_mode: &str, speed: f32) -> (&'static str, String) {
        let (w, h) = (self.width, self.height);
        let pts = if (speed - 1.0).abs() > 0.02 {
            format!("setpts=PTS/{speed:.3},")
        } else {
            String::new()
        };
        match fit_mode {
            "cover" => (
                "-vf",
                format!("{pts}scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h}"),
            ),
            "stretch" => ("-vf", format!("{pts}scale={w}:{h}")),
            _ => {
                let pre = if pts.is_empty() {
                    "split[bg][fg];".to_string()
                } else {
                    format!("[0:v]{pts}split[bg][fg];")
                };
                (
                    "-filter_complex",
                    format!(
                        "{pre}[bg]scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h},boxblur=16:2,eq=brightness=-0.12[b];[fg]scale={w}:{h}:force_original_aspect_ratio=decrease[f];[b][f]overlay=(W-w)/2:(H-h)/2"
                    ),
                )
            }
        }
    }

    fn pick_next_source(&self, current: &str) -> String {
        let Some(ref prov) = self.playlist_provider else {
            return current.to_string();
        };
        let items = prov();
        if items.len() <= 1 {
            return current.to_string();
        }
        match items.iter().position(|x| x == current) {
            Some(idx) => items[(idx + 1) % items.len()].clone(),
            None => items[0].clone(),
        }
    }

    fn fit_static_image(&self, img: &RgbImage, fit_mode: &str) -> RgbImage {
        let (tw, th) = (self.width, self.height);
        if fit_mode == "stretch" {
            return imageops::resize(img, tw, th, imageops::FilterType::CatmullRom);
        }
        if fit_mode == "cover" {
            return resize_cover(img, tw, th);
        }
        // blurpad
        let mut bg = resize_cover(img, tw, th);
        bg = imageops::blur(&bg, 10.0);
        for p in bg.pixels_mut() {
            p[0] = ((p[0] as u32 * 72) / 100) as u8;
            p[1] = ((p[1] as u32 * 72) / 100) as u8;
            p[2] = ((p[2] as u32 * 72) / 100) as u8;
        }
        let fg = resize_contain(img, tw, th);
        let ox = ((tw - fg.width()) / 2) as i64;
        let oy = ((th - fg.height()) / 2) as i64;
        imageops::overlay(&mut bg, &fg, ox, oy);
        bg
    }

    fn decode_loop(
        &self,
        gen: u64,
        initial_source: String,
        fit_mode: String,
        fps: f32,
        speed: f32,
        loop_mode: String,
    ) {
        let frame_bytes = (self.width as usize) * (self.height as usize) * 3;
        let (filter_flag, filter_expr) = self.build_filter(&fit_mode, speed);
        let filter_expr = format!("{filter_expr},fps={fps:.2}");
        let mut current_src = initial_source;

        loop {
            {
                let mut s = self.state.lock().unwrap();
                if !s.running || s.generation != gen {
                    return;
                }
                if !self.demand.load(Ordering::Relaxed) || s.paused {
                    drop(s);
                    thread::sleep(Duration::from_millis(80));
                    continue;
                }
                s.source = current_src.clone();
                s.frame_count = 0;
                s.duration = 0.;
                s.display_name = if current_src.starts_with("http") {
                    current_src.chars().take(40).collect()
                } else {
                    Path::new(&current_src)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(&current_src)
                        .to_string()
                };
                s.started_at = unix_now();
            }

            let is_url = current_src.starts_with("http://")
                || current_src.starts_with("https://")
                || current_src.starts_with("rtsp://")
                || current_src.starts_with("rtmp://");
            let ext = Path::new(&current_src)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let is_static =
                !is_url && matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "bmp" | "webp");

            if is_static {
                match image::open(&current_src) {
                    Ok(dyn_img) => {
                        let fitted = self.fit_static_image(&dyn_img.to_rgb8(), &fit_mode);
                        {
                            let mut s = self.state.lock().unwrap();
                            if s.generation == gen {
                                s.latest = Some(Arc::new(fitted));
                                s.frame_count += 1;
                            }
                        }
                        if loop_mode == "playlist" {
                            let mut remaining = 80;
                            while remaining > 0 {
                                let s = self.state.lock().unwrap();
                                if !s.running || s.generation != gen {
                                    return;
                                }
                                if !s.paused && self.demand.load(Ordering::Relaxed) {
                                    remaining -= 1;
                                }
                                drop(s);
                                thread::sleep(Duration::from_millis(100));
                            }
                            current_src = self.pick_next_source(&current_src);
                            continue;
                        }
                        return;
                    }
                    Err(e) => {
                        let mut s = self.state.lock().unwrap();
                        if s.generation == gen {
                            s.running = false;
                            s.latest = None;
                            s.error = format!("图片加载失败: {e}");
                        }
                        return;
                    }
                }
            }

            let Some(ref ffmpeg_bin) = self.ffmpeg else {
                let mut s = self.state.lock().unwrap();
                if s.generation == gen {
                    s.running = false;
                    s.latest = None;
                    s.error = "未找到 ffmpeg.exe".into();
                }
                return;
            };
            let actual_source = if current_src.starts_with("http")
                && !current_src.ends_with(".mp4")
                && !current_src.ends_with(".m3u8")
                && !current_src.ends_with(".flv")
            {
                resolve_stream_url(&current_src)
            } else {
                current_src.clone()
            };

            if !is_url {
                let meta = probe_media_info(&current_src);
                let mut s = self.state.lock().unwrap();
                if s.generation != gen {
                    return;
                }
                s.duration = meta.duration;
            }

            let mut cmd = Command::new(ffmpeg_bin);
            cmd.args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-nostdin",
                "-threads",
                "2",
                "-filter_threads",
                "2",
                "-filter_complex_threads",
                "2",
            ]);
            if !is_url && loop_mode == "one" {
                cmd.args(["-stream_loop", "-1"]);
            } else if actual_source.starts_with("http") {
                cmd.args([
                    "-reconnect",
                    "1",
                    "-reconnect_streamed",
                    "1",
                    "-reconnect_delay_max",
                    "3",
                ]);
            }
            cmd.args([
                "-hwaccel",
                "none",
                "-i",
                &actual_source,
                "-an",
                filter_flag,
                &filter_expr,
                "-r",
                &format!("{fps:.2}"),
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgb24",
                "pipe:1",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW);

            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    let mut s = self.state.lock().unwrap();
                    if s.generation == gen {
                        s.running = false;
                        s.latest = None;
                        s.error = format!("启动 FFmpeg 失败: {e}");
                    }
                    return;
                }
            };

            let mut stdout = match child.stdout.take() {
                Some(o) => o,
                None => {
                    let _ = child.kill();
                    return;
                }
            };
            let stderr = child.stderr.take().map(|mut stderr| {
                thread::spawn(move || {
                    let mut chunk = [0u8; 4096];
                    let mut msg = Vec::new();
                    while let Ok(n) = stderr.read(&mut chunk) {
                        if n == 0 {
                            break;
                        }
                        if msg.len() < 4096 {
                            msg.extend_from_slice(&chunk[..n]);
                        }
                    }
                    String::from_utf8_lossy(&msg).into_owned()
                })
            });

            {
                let mut s = self.state.lock().unwrap();
                if s.generation != gen {
                    let _ = child.kill();
                    return;
                }
                s.child = Some(child);
            }

            let mut frames_this_clip = 0u64;
            let mut deadline = std::time::Instant::now();
            let frame_delay = Duration::from_secs_f64(1. / fps as f64);
            let mut raw = vec![0u8; frame_bytes];
            loop {
                let (keep, paused) = {
                    let s = self.state.lock().unwrap();
                    (s.running && s.generation == gen, s.paused)
                };
                if !keep {
                    break;
                }
                if paused || !self.demand.load(Ordering::Relaxed) {
                    deadline = std::time::Instant::now();
                    thread::sleep(Duration::from_millis(50));
                    continue;
                }

                if stdout.read_exact(&mut raw).is_err() {
                    break;
                }
                thread::sleep(deadline.saturating_duration_since(std::time::Instant::now()));
                deadline = deadline.max(std::time::Instant::now()) + frame_delay;
                if let Some(img) = RgbImage::from_raw(self.width, self.height, raw.clone()) {
                    frames_this_clip += 1;
                    let mut s = self.state.lock().unwrap();
                    if s.generation == gen {
                        s.latest = Some(Arc::new(img));
                        s.frame_count += 1;
                    }
                }
            }

            // Cleanup child
            let child_opt = {
                let mut s = self.state.lock().unwrap();
                if s.generation != gen {
                    return;
                }
                s.child.take()
            };
            if let Some(mut c) = child_opt {
                let _ = c.kill();
                let _ = c.wait();
            }

            let err_txt = stderr.and_then(|t| t.join().ok()).unwrap_or_default();
            {
                let mut s = self.state.lock().unwrap();
                if !s.running || s.generation != gen {
                    return;
                }
                if frames_this_clip == 0 {
                    s.running = false;
                    s.latest = None;
                    s.error = if err_txt.trim().is_empty() {
                        "没有可播放的画面，请检查素材或解码器".into()
                    } else {
                        err_txt.trim().chars().take(180).collect()
                    };
                    return;
                }
            }

            if loop_mode == "playlist" {
                current_src = self.pick_next_source(&current_src);
            } else {
                thread::sleep(Duration::from_millis(300));
            }
        }
    }
}

pub fn resize_cover(img: &RgbImage, tw: u32, th: u32) -> RgbImage {
    let (sw, sh) = (img.width().max(1), img.height().max(1));
    // Crop before scaling so ultra-wide sources cannot create huge temporary images.
    let aspect = (tw as f64 / th as f64).max(0.001);
    let cw = (sh as f64 * aspect).round().clamp(1., sw as f64) as u32;
    let ch = (sw as f64 / aspect).round().clamp(1., sh as f64) as u32;
    let crop = imageops::crop_imm(img, (sw - cw) / 2, (sh - ch) / 2, cw, ch);
    imageops::resize(&*crop, tw, th, imageops::FilterType::Triangle)
}

pub fn resize_contain(img: &RgbImage, tw: u32, th: u32) -> RgbImage {
    let (sw, sh) = (img.width().max(1), img.height().max(1));
    let scale = (tw as f64 / sw as f64).min(th as f64 / sh as f64);
    let nw = ((sw as f64 * scale).round() as u32).clamp(1, tw);
    let nh = ((sh as f64 * scale).round() as u32).clamp(1, th);
    imageops::resize(img, nw, nh, imageops::FilterType::Triangle)
}

#[allow(dead_code)]
pub fn blank_frame(w: u32, h: u32, col: [u8; 3]) -> RgbImage {
    RgbImage::from_pixel(w, h, Rgb(col))
}
