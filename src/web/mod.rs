//! Local Axum HTTP + MJPEG API backend serving the embedded Obsidian Precision Studio UI.

use std::convert::Infallible;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use async_stream::stream;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Multipart, Path as AxumPath, Query, Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use bytes::Bytes;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::engine::DualScreenEngine;
use crate::paths::{app_paths, INDEX_HTML};

#[derive(Clone)]
pub struct AppState {
    pub engine: Arc<DualScreenEngine>,
    pub quit_callback: Arc<dyn Fn() + Send + Sync>,
}

#[derive(Deserialize)]
struct PlayRequest {
    #[serde(default = "default_vk03")]
    target: String,
    source: String,
    fit_mode: Option<String>,
    speed: Option<f32>,
    loop_mode: Option<String>,
    #[serde(default)]
    display_name: String,
}

fn default_vk03() -> String {
    "vk03".into()
}

#[derive(Deserialize)]
struct TouchRequest {
    x: f32,
    y: f32,
}

#[derive(Deserialize)]
struct WallpaperApplyRequest {
    #[serde(default = "default_both")]
    target: String,
    id: String,
    fx: Option<String>,
    hud: Option<bool>,
}

fn default_both() -> String {
    "both".into()
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/", get(index_handler))
        .route(
            "/studio.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                    include_str!("../../assets/studio.css"),
                )
            }),
        )
        .route(
            "/studio.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../../assets/studio.js"),
                )
            }),
        )
        .route(
            "/layout.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../../assets/layout.js"),
                )
            }),
        )
        .route(
            "/showcase.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                    include_str!("../../assets/showcase.css"),
                )
            }),
        )
        .route(
            "/showcase.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../../assets/showcase.js"),
                )
            }),
        )
        .route(
            "/api/showcase",
            get(|| async { Json(json!({"items":crate::showcase::collection()})) }),
        )
        .route("/api/paper-tools", post(paper_tools))
        .route("/api/desk", post(desk_content))
        .route("/api/artwork/:id", get(get_artwork))
        .route("/api/status", get(get_status))
        .route(
            "/api/library",
            get(get_library)
                .post(post_library)
                .layer(DefaultBodyLimit::max(14 * 1024 * 1024)),
        )
        .route("/api/media", get(get_media))
        .route("/api/desktop", get(get_desktop))
        .route("/api/layout/:role", post(layout_preview))
        .route("/api/theme/:theme", get(theme_thumbnail))
        .route("/api/gesture/:kind", post(post_gesture))
        .route(
            "/api/lyrics",
            post(import_lyrics).layer(DefaultBodyLimit::max(2 * 1024 * 1024)),
        )
        .route("/api/native/data", post(open_data))
        .route("/api/native/export", post(export_shared))
        .route("/api/native/pick_app", post(pick_app))
        .route("/api/calibration/:command", post(calibrate))
        .route("/api/config", post(post_config))
        .route("/api/preset/:name", post(post_preset))
        .route("/api/play", post(post_play))
        .route(
            "/api/upload",
            post(post_upload).layer(DefaultBodyLimit::max(512 * 1024 * 1024)),
        )
        .route("/api/media/:filename", delete(delete_media))
        .route("/api/wallpapers", get(get_wallpapers))
        .route("/api/wallpapers/:wp_id/thumb", get(get_wallpaper_thumb))
        .route("/api/wallpapers/apply", post(post_wallpaper_apply))
        .route(
            "/api/wallpapers/upload",
            post(post_wallpaper_upload).layer(DefaultBodyLimit::max(33 * 1024 * 1024)),
        )
        .route("/api/video/:role/pause", post(post_video_pause))
        .route("/api/pomodoro/:action", post(post_pomodoro))
        .route("/api/touch", post(post_touch))
        .route("/api/media_key/:action", post(post_media_key))
        .route("/api/hardware/dim_toggle", post(post_dim_toggle))
        .route("/api/hardware/close_mythcool", post(post_close_mythcool))
        .route("/api/hardware/switch_mythcool", post(post_switch_mythcool))
        .route("/api/hardware/resume", post(post_resume_hardware))
        .route("/api/native/pick_media", post(post_native_pick_media))
        .route("/api/native/quit", post(post_native_quit))
        .route("/api/snapshot/:role", get(get_snapshot))
        .route("/api/stream/:role", get(stream_mjpeg))
        .layer(middleware::from_fn(local_only))
        .with_state(state)
}

async fn index_handler() -> Html<&'static str> {
    Html(INDEX_HTML)
}

async fn get_status(
    State(st): State<AppState>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Json<Value> {
    let full = !q.contains_key("light");
    if q.contains_key("audio") {
        st.engine.audio.request_audio(true);
    }
    let eng = Arc::clone(&st.engine);
    let status = tokio::task::spawn_blocking(move || eng.get_full_status(full))
        .await
        .ok();
    match status {
        Some(s) => Json(serde_json::to_value(s).unwrap_or_else(|_| json!({}))),
        None => Json(json!({})),
    }
}

async fn post_config(State(st): State<AppState>, Json(payload): Json<Value>) -> Json<Value> {
    let cfg = st.engine.update_config_patch(&payload);
    Json(json!({"ok": true, "config": cfg}))
}

async fn post_preset(State(st): State<AppState>, AxumPath(name): AxumPath<String>) -> Json<Value> {
    let cfg = st.engine.apply_preset(&name);
    Json(json!({"ok": true, "preset": name, "config": cfg}))
}

async fn post_play(
    State(st): State<AppState>,
    Json(req): Json<PlayRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let src = req.source.trim().trim_matches('"').to_string();
    if src.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({"detail": "媒体路径或网址不能为空"})),
        ));
    }
    let is_url = src.starts_with("http://")
        || src.starts_with("https://")
        || src.starts_with("rtsp://")
        || src.starts_with("rtmp://");
    if !matches!(req.target.as_str(), "vk03" | "b360" | "both") || (is_url && st.engine.isolated) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({"detail":"请选择有效的本地文件与目标屏幕"})),
        ));
    }
    if !is_url && !Path::new(&src).is_file() {
        return Err((
            StatusCode::NOT_FOUND,
            Json(json!({"detail": format!("找不到文件: {src}")})),
        ));
    }
    let res = st.engine.play_media(
        &req.target,
        &src,
        req.fit_mode.as_deref(),
        &req.display_name,
        req.speed,
        req.loop_mode.as_deref(),
    );
    Ok(Json(res))
}

/// Receive a large video once, in bounded chunks. Unfinished writes are removed on disconnect.
struct IncompleteFile {
    path: std::path::PathBuf,
    committed: bool,
}
impl Drop for IncompleteFile {
    fn drop(&mut self) {
        if !self.committed {
            let _ = fs::remove_file(&self.path);
        }
    }
}
type UploadFailure = (StatusCode, Json<Value>);
fn invalid(reason: &str) -> UploadFailure {
    (StatusCode::BAD_REQUEST, Json(json!({"detail":reason})))
}
fn disk_error(error: impl std::fmt::Display) -> UploadFailure {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({"detail":format!("保存文件失败，{error}")})),
    )
}
async fn post_upload(
    State(st): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<Value>, UploadFailure> {
    use std::io::{BufWriter, Write};
    let mut target = "vk03".to_string();
    let mut fit_mode = "blurpad".to_string();
    let mut speed = 1.0f32;
    let mut loop_mode = "one".to_string();
    let mut autoplay = true;
    let mut temp = None;
    let mut size = 0u64;
    let mut name = String::new();
    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|_| invalid("上传中断或文件超过 512 MB"))?
    {
        if field.name() == Some("file") {
            if temp.is_some() {
                return Err(invalid("每次仅接收一个文件"));
            }
            name = field
                .file_name()
                .ok_or_else(|| invalid("缺少文件名"))?
                .to_string();
            let ext = Path::new(&name)
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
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
                return Err(invalid("媒体格式不支持"));
            }
            let path = app_paths()
                .media_dir
                .join(format!("{:016x}.partial", rand::random::<u64>()));
            let file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .map_err(disk_error)?;
            temp = Some(IncompleteFile {
                path,
                committed: false,
            });
            let mut writer = BufWriter::with_capacity(256 * 1024, file);
            while let Some(chunk) = field
                .chunk()
                .await
                .map_err(|_| invalid("文件未完整传输，请检查大小后重试"))?
            {
                size += chunk.len() as u64;
                writer.write_all(&chunk).map_err(disk_error)?;
            }
            writer.flush().map_err(disk_error)?;
        } else {
            let key = field.name().unwrap_or_default().to_owned();
            let val = field.text().await.map_err(|_| invalid("表单数据损坏"))?;
            match key.as_str() {
                "target" => target = val,
                "fit_mode" => fit_mode = val,
                "loop_mode" => loop_mode = val,
                "speed" => {
                    speed = val
                        .parse::<f32>()
                        .ok()
                        .filter(|s| s.is_finite())
                        .unwrap_or(1.)
                }
                "autoplay" => autoplay = val != "false" && val != "0",
                _ => {}
            }
        }
    }
    let Some(mut tmp) = temp else {
        return Err(invalid("未收到文件"));
    };
    if size == 0 || !matches!(target.as_str(), "vk03" | "b360" | "both") {
        return Err(invalid("上传内容为空或目标错误"));
    }
    let (dest, file) =
        crate::paths::unique_upload(&app_paths().media_dir, &name, false).map_err(disk_error)?;
    drop(file);
    if let Err(e) = fs::rename(&tmp.path, &dest) {
        let _ = fs::remove_file(&dest);
        return Err(disk_error(e));
    }
    tmp.committed = true;
    let safe = dest.file_name().unwrap().to_string_lossy().to_string();
    let size_mb = (size as f64 / 1048576. * 100.).round() / 100.;
    let dest_str = dest.to_string_lossy().to_string();
    let mut res = json!({"ok":true,"name":safe,"path":dest_str,"size_mb":size_mb});
    if autoplay {
        res["playback"] = st.engine.play_media(
            &target,
            &dest_str,
            Some(&fit_mode),
            &safe,
            Some(speed),
            Some(&loop_mode),
        );
    }
    Ok(Json(res))
}

async fn delete_media(
    State(st): State<AppState>,
    AxumPath(filename): AxumPath<String>,
) -> Json<Value> {
    Json(st.engine.delete_media_file(&filename))
}

async fn paper_tools(State(st): State<AppState>, Json(body): Json<Value>) -> Json<Value> {
    match st.engine.wallpaper_renderer.papers.tools().action(&body) {
        Ok(data) => Json(json!({"ok":true,"info":data})),
        Err(msg) => Json(json!({"ok":false,"detail":msg})),
    }
}
async fn desk_content(State(st): State<AppState>, Json(body): Json<Value>) -> Json<Value> {
    let desk = &st.engine.wallpaper_renderer.papers;
    match body.get("value") {
        None => Json(json!({"ok":true,"value":desk.get()})),
        Some(data) => match serde_json::from_value(data.clone())
            .map_err(|_| "壁纸内容无效".to_string())
            .and_then(|d| desk.update(d))
        {
            Ok(d) => Json(json!({"ok":true,"value":d})),
            Err(e) => Json(json!({"ok":false,"detail":e})),
        },
    }
}

async fn get_wallpapers(State(st): State<AppState>) -> Json<Value> {
    Json(json!({"items": st.engine.wallpaper_renderer.list_wallpapers()}))
}

/// Only bundled image bytes are available here. User files stay in the wallpaper renderer.
async fn get_artwork(State(st): State<AppState>, AxumPath(id): AxumPath<String>) -> Response {
    if crate::renderers::desk::owns(&id) || crate::renderers::b360::owns(&id) {
        return get_wallpaper_thumb(State(st), AxumPath(id)).await;
    }
    let Some(entry) = st
        .engine
        .wallpaper_renderer
        .get_entry(&id)
        .filter(|w| w.builtin && w.id == id)
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(bytes) = crate::renderers::wallpaper::find_embedded_bytes(&entry.vk03_file) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mime = if entry.vk03_file.ends_with(".png") {
        "image/png"
    } else {
        "image/jpeg"
    };
    (
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "private, max-age=3600"),
        ],
        bytes,
    )
        .into_response()
}

async fn get_wallpaper_thumb(
    State(st): State<AppState>,
    AxumPath(wp_id): AxumPath<String>,
) -> Response {
    if crate::renderers::b360::owns(&wp_id) {
        let data = tokio::task::spawn_blocking(move || {
            let image = if crate::renderers::b360::meter(&wp_id) {
                crate::renderers::b360::render(&wp_id, &st.engine.telemetry.snapshot())
            } else {
                st.engine
                    .wallpaper_renderer
                    .render("b360", &wp_id, "static", false, None, None, 0.)
            };
            let mut out = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92)
                .encode_image(&image)
                .ok()?;
            Some(out)
        })
        .await
        .ok()
        .flatten();
        return match data {
            Some(bytes) => (
                [
                    (header::CONTENT_TYPE, "image/jpeg"),
                    (header::CACHE_CONTROL, "no-store"),
                ],
                bytes,
            )
                .into_response(),
            None => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };
    }
    if crate::renderers::desk::owns(&wp_id) {
        let data =
            tokio::task::spawn_blocking(move || st.engine.wallpaper_renderer.papers.jpeg(&wp_id))
                .await
                .ok()
                .flatten();
        return match data {
            Some(bytes) => (
                [
                    (header::CONTENT_TYPE, "image/jpeg"),
                    (header::CACHE_CONTROL, "no-store"),
                ],
                bytes,
            )
                .into_response(),
            None => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };
    }
    match st.engine.wallpaper_renderer.get_thumb_bytes(&wp_id) {
        Some(bytes) => (
            [(
                header::CONTENT_TYPE,
                if bytes.starts_with(b"\x89PNG") {
                    "image/png"
                } else {
                    "image/jpeg"
                },
            )],
            bytes,
        )
            .into_response(),
        None => (StatusCode::NOT_FOUND, "Wallpaper not found").into_response(),
    }
}

async fn post_wallpaper_apply(
    State(st): State<AppState>,
    Json(req): Json<WallpaperApplyRequest>,
) -> Json<Value> {
    if !st
        .engine
        .wallpaper_renderer
        .get_entry(&req.id)
        .is_some_and(|e| e.id == req.id)
    {
        return Json(json!({"ok":false,"detail":"未找到这张壁纸，请重新选择"}));
    }
    Json(
        st.engine
            .apply_wallpaper(&req.target, &req.id, req.fx.as_deref(), req.hud),
    )
}

async fn post_wallpaper_upload(
    State(st): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let mut file_name = "wallpaper.jpg".to_string();
    let mut file_bytes: Option<Bytes> = None;
    let mut target = "both".to_string();

    while let Ok(Some(field)) = multipart.next_field().await {
        let name = field.name().unwrap_or("").to_string();
        if name == "file" {
            if let Some(fnm) = field.file_name() {
                file_name = fnm.to_string();
            }
            if let Ok(b) = field.bytes().await {
                file_bytes = Some(b);
            }
        } else if name == "target" {
            if let Ok(t) = field.text().await {
                target = t;
            }
        }
    }

    let Some(bytes) = file_bytes else {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({"detail": "未收到壁纸文件"})),
        ));
    };
    let result = tokio::task::spawn_blocking(move || {
        st.engine.add_custom_wallpaper(&file_name, &bytes, &target)
    })
    .await
    .map_err(disk_error)?;
    Ok(Json(result))
}

async fn post_video_pause(
    State(st): State<AppState>,
    AxumPath(role): AxumPath<String>,
) -> Result<Json<Value>, StatusCode> {
    let paused = match role.as_str() {
        "vk03" => st.engine.video_vk03.toggle_pause(),
        "b360" => st.engine.video_b360.toggle_pause(),
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    Ok(Json(json!({"ok": true, "role": role, "paused": paused})))
}

async fn post_pomodoro(
    State(st): State<AppState>,
    AxumPath(action): AxumPath<String>,
) -> Result<Json<Value>, StatusCode> {
    let now = st.engine.elapsed_sec();
    let msg = match action.as_str() {
        "toggle" => st.engine.clock_renderer.toggle(now),
        "reset" => st.engine.clock_renderer.reset(),
        "duration" => st.engine.clock_renderer.cycle_duration(),
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    Ok(Json(json!({"ok": true, "result": msg})))
}

async fn post_touch(State(st): State<AppState>, Json(req): Json<TouchRequest>) -> Json<Value> {
    st.engine.touch.inject_tap(req.x, req.y);
    Json(json!({"ok": true, "last_action": st.engine.last_touch_action_str()}))
}

async fn post_media_key(
    State(st): State<AppState>,
    AxumPath(action): AxumPath<String>,
) -> Json<Value> {
    if st.engine.isolated {
        return Json(json!({"ok":false,"detail":"独立预览模式不发送系统按键"}));
    }
    st.engine.audio.media_action(&action);
    Json(json!({"ok": true, "action": action}))
}

async fn post_dim_toggle(State(st): State<AppState>) -> Json<Value> {
    Json(st.engine.toggle_night_dim())
}

async fn post_close_mythcool(State(st): State<AppState>) -> Json<Value> {
    Json(st.engine.request_close_mythcool_uac())
}

async fn post_switch_mythcool(State(st): State<AppState>) -> Json<Value> {
    Json(st.engine.switch_to_mythcool())
}

async fn post_resume_hardware(State(st): State<AppState>) -> Json<Value> {
    Json(st.engine.resume_studio_hardware())
}

async fn post_native_pick_media() -> Json<Value> {
    let picked = tokio::task::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("选择要投屏的视频 / 动图 / 图片")
            .add_filter(
                "视频与图片",
                &[
                    "mp4", "mkv", "webm", "mov", "avi", "gif", "webp", "png", "jpg", "jpeg",
                ],
            )
            .pick_file()
            .map(|p| p.to_string_lossy().to_string())
    })
    .await
    .ok()
    .flatten();
    Json(json!({"ok": true, "path": picked.unwrap_or_default()}))
}

async fn post_native_quit(State(st): State<AppState>) -> Json<Value> {
    let cb = Arc::clone(&st.quit_callback);
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(120)).await;
        cb();
    });
    Json(json!({"ok": true}))
}

async fn get_snapshot(State(st): State<AppState>, AxumPath(role): AxumPath<String>) -> Response {
    if role != "vk03" && role != "b360" {
        return (StatusCode::NOT_FOUND, "Unknown screen role").into_response();
    }
    let mut rx = st.engine.subscribe_preview(&role);
    let player = if role == "vk03" {
        &st.engine.video_vk03
    } else {
        &st.engine.video_b360
    };
    let end = tokio::time::Instant::now() + Duration::from_millis(2000);
    while player.status().playing && player.get_frame().is_none() {
        if !matches!(tokio::time::timeout_at(end, rx.changed()).await, Ok(Ok(()))) {
            break;
        }
    }
    let jpg = tokio::task::spawn_blocking(move || st.engine.preview_jpeg(&role))
        .await
        .unwrap_or_default();
    if jpg.is_empty() {
        return (StatusCode::SERVICE_UNAVAILABLE, "Frame not ready yet").into_response();
    }
    ([(header::CONTENT_TYPE, "image/jpeg")], jpg).into_response()
}

async fn stream_mjpeg(State(st): State<AppState>, AxumPath(role): AxumPath<String>) -> Response {
    if role != "vk03" && role != "b360" {
        return (StatusCode::NOT_FOUND, "Unknown screen role").into_response();
    }
    let mut rx = st.engine.subscribe_preview(&role);
    let body_stream = stream! {
        // Send initial frame immediately if available
        let initial = rx.borrow_and_update().clone();
        if !initial.is_empty() {
            let chunk = format!(
                "--frame\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
                initial.len()
            );
            let mut full = Vec::with_capacity(chunk.len() + initial.len() + 2);
            full.extend_from_slice(chunk.as_bytes());
            full.extend_from_slice(&initial);
            full.extend_from_slice(b"\r\n");
            yield Ok::<Bytes, Infallible>(Bytes::from(full));
        }

        loop {
            match tokio::time::timeout(Duration::from_secs(2), rx.changed()).await {
                Ok(Ok(())) => {
                    let jpg = rx.borrow_and_update().clone();
                    if !jpg.is_empty() {
                        let chunk = format!(
                            "--frame\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
                            jpg.len()
                        );
                        let mut full = Vec::with_capacity(chunk.len() + jpg.len() + 2);
                        full.extend_from_slice(chunk.as_bytes());
                        full.extend_from_slice(&jpg);
                        full.extend_from_slice(b"\r\n");
                        yield Ok::<Bytes, Infallible>(Bytes::from(full));
                    }
                    tokio::time::sleep(Duration::from_millis(35)).await;
                }
                Ok(Err(_)) => break,
                Err(_) => continue,
            }
        }
    };

    Response::builder()
        .status(StatusCode::OK)
        .header(
            header::CONTENT_TYPE,
            "multipart/x-mixed-replace; boundary=frame",
        )
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from_stream(body_stream))
        .unwrap()
}

async fn local_only(req: Request, next: Next) -> Response {
    let h = req.headers();
    let host = h
        .get(header::HOST)
        .and_then(|s| s.to_str().ok())
        .unwrap_or("");
    let hostname = host.split(':').next().unwrap_or("");
    let origin = h.get(header::ORIGIN).and_then(|s| s.to_str().ok());
    let state_change = !matches!(req.method().as_str(), "GET" | "HEAD");
    if !matches!(hostname, "127.0.0.1" | "localhost")
        || origin.is_some_and(|s| s != format!("http://{host}"))
        || h.get("sec-fetch-site").is_some_and(|v| v == "cross-site")
        || (state_change && h.get("x-studio").is_none_or(|s| s != "4"))
    {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({"detail":"请在本机控制台操作"})),
        )
            .into_response();
    }
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    h.insert("x-frame-options", header::HeaderValue::from_static("DENY"));
    h.insert(
        "x-content-type-options",
        header::HeaderValue::from_static("nosniff"),
    );
    h.insert(
        "cross-origin-resource-policy",
        header::HeaderValue::from_static("same-origin"),
    );
    h.insert(header::CONTENT_SECURITY_POLICY,header::HeaderValue::from_static("default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' blob: data:; object-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"));
    if !h.contains_key(header::CACHE_CONTROL) {
        h.insert(
            header::CACHE_CONTROL,
            header::HeaderValue::from_static("no-store"),
        );
    }
    res
}
async fn get_library(State(st): State<AppState>) -> Json<Value> {
    let d = st.engine.director.lock().unwrap();
    Json(json!({"book":d.book,"revision":d.revision}))
}
async fn post_library(State(st): State<AppState>, Json(p): Json<Value>) -> Json<Value> {
    Json(
        tokio::task::spawn_blocking(move || {
            st.engine
                .edit_scenes(&p)
                .unwrap_or_else(|e| json!({"ok":false,"detail":e}))
        })
        .await
        .unwrap_or_else(|_| json!({"ok":false,"detail":"场景处理失败"})),
    )
}
async fn get_media(State(st): State<AppState>) -> Json<Value> {
    let files = tokio::task::spawn_blocking(move || st.engine.list_media_files())
        .await
        .unwrap_or_default();
    Json(json!({"items":files}))
}
async fn get_desktop(State(st): State<AppState>) -> Json<Value> {
    if st.engine.isolated {
        return Json(json!({"monitors":[],"windows":[]}));
    }
    use crate::sources::screen_mirror::{list_monitors, list_visible_windows};
    Json(json!({"monitors":list_monitors(),"windows":list_visible_windows()}))
}
async fn layout_preview(
    State(st): State<AppState>,
    AxumPath(role): AxumPath<String>,
    Json(spec): Json<crate::renderers::layout::Layout>,
) -> Response {
    if !matches!(role.as_str(), "vk03" | "b360") {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let bytes = tokio::task::spawn_blocking(move || st.engine.layout_jpeg(&role, spec))
        .await
        .unwrap_or_default();
    ([(header::CONTENT_TYPE, "image/jpeg")], bytes).into_response()
}
async fn theme_thumbnail(
    State(st): State<AppState>,
    AxumPath(theme): AxumPath<String>,
) -> Response {
    let jpg = tokio::task::spawn_blocking(move || {
        let engine = st.engine;
        let t = engine.telemetry.snapshot();
        let img = match theme.as_str() {
            "ocean" | "orbit" => {
                crate::renderers::panorama::render_canvas("vk03", &theme, 3.5).to_rgb()
            }
            "clock" => {
                crate::renderers::flip_clock::FlipClockPomodoroRenderer::new().render_vk03(&t, 0.)
            }
            "matrix" => {
                crate::renderers::retro_arcade::MatrixRainRenderer::new().render_vk03(&t, 1.)
            }
            "dino" => crate::renderers::retro_arcade::CyberDinoGameRenderer::new().render_vk03(1.),
            "deck" => engine.deck_renderer.render_vk03(&t, engine.elapsed_sec()),
            "music" => engine.music_renderer.render_vk03(
                &engine.audio.snapshot(),
                engine.elapsed_sec(),
                "bars",
            ),
            "pet" => crate::renderers::pixel_pet::PixelPetRenderer::new().render_vk03(&t, 0.),
            "testcard" => crate::renderers::testcard::render_vk03_testcard(0., 0., ""),
            "layout" => crate::renderers::layout::Layout::initial("vk03").render(
                "vk03",
                &engine.wallpaper_renderer,
                &t,
                &engine.audio.snapshot(),
                &engine.clock_renderer.status(),
                0.,
            ),
            _ => return None,
        };
        let img = image::imageops::resize(&img, 480, 180, image::imageops::FilterType::Triangle);
        let mut data = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut data, 87)
            .encode_image(&img)
            .ok()?;
        Some(data)
    })
    .await
    .ok()
    .flatten();
    if let Some(bytes) = jpg {
        (
            [
                (header::CONTENT_TYPE, "image/jpeg"),
                (header::CACHE_CONTROL, "private, max-age=45"),
            ],
            bytes,
        )
            .into_response()
    } else {
        StatusCode::NOT_FOUND.into_response()
    }
}
async fn post_gesture(State(st): State<AppState>, AxumPath(kind): AxumPath<String>) -> Json<Value> {
    Json(json!({"ok":true,"last_action":st.engine.gesture_action(&kind)}))
}
async fn open_data(State(st): State<AppState>) -> Json<Value> {
    if st.engine.isolated {
        return Json(json!({"ok":false,"detail":"独立预览模式不打开文件夹"}));
    }
    let ok = crate::sources::macros::shell_open(
        "open",
        &app_paths().data_root.to_string_lossy(),
        None,
        false,
    );
    Json(json!({"ok":ok,"detail":"无法打开文件夹"}))
}

async fn calibrate(State(st): State<AppState>, AxumPath(command): AxumPath<String>) -> Json<Value> {
    Json(st.engine.calibration(&command))
}
async fn export_shared(State(st): State<AppState>, Json(req): Json<Value>) -> Json<Value> {
    let value = tokio::task::spawn_blocking(move || {
        let theme = match st
            .engine
            .edit_scenes(&json!({"op":"export","id":req["id"],"include_art":req["include_art"]}))
        {
            Ok(v) => v,
            Err(e) => return json!({"ok":false,"detail":e}),
        };
        let filename = crate::paths::sanitize_filename(&format!(
            "{}.vds.json",
            theme["name"].as_str().unwrap_or("Valkyrie")
        ));
        let Some(dest) = rfd::FileDialog::new()
            .set_title("导出双屏主题")
            .set_file_name(&filename)
            .add_filter("Valkyrie 主题", &["json"])
            .save_file()
        else {
            return json!({"ok":true,"saved":false});
        };
        match crate::paths::save_json(&dest, &theme) {
            Ok(()) => json!({"ok":true,"saved":true}),
            Err(e) => json!({"ok":false,"detail":e}),
        }
    })
    .await
    .unwrap_or_else(|_| json!({"ok":false,"detail":"无法打开保存对话框"}));
    Json(value)
}
async fn pick_app() -> Json<Value> {
    let path = tokio::task::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("选择应用程序")
            .add_filter("应用程序", &["exe"])
            .pick_file()
            .map(|p| p.to_string_lossy().to_string())
    })
    .await
    .ok()
    .flatten()
    .unwrap_or_default();
    Json(json!({"ok":true,"path":path}))
}

async fn import_lyrics(State(st): State<AppState>, Json(req): Json<Value>) -> Json<Value> {
    match st.engine.audio.import_lyrics(
        req["title"].as_str().unwrap_or(""),
        req["artist"].as_str().unwrap_or(""),
        req["text"].as_str().unwrap_or(""),
    ) {
        Ok(()) => Json(json!({"ok":true})),
        Err(e) => Json(json!({"ok":false,"detail":e})),
    }
}
