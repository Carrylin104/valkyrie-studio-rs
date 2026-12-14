//! Runtime directories, portable data storage, and embedded asset extraction.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const MYTHCOOL_EXE: &str = r"C:\Program Files (x86)\Myth.Cool\MythCool.exe";

/// Embedded flagship web UI HTML (served at `/`).
pub const INDEX_HTML: &str = include_str!("../assets/index.html");

/// Embedded multi-res app icon (used for window icon & Windows system tray).
pub const APP_ICON_ICO: &[u8] = include_bytes!("../assets/valkyrie_studio.ico");

/// Embedded 64-bit libusb0.dll fallback (in case System32 doesn't have it).
pub const EMBEDDED_LIBUSB0_DLL: &[u8] = include_bytes!("../libs/libusb0.dll");

/// Embedded wallpaper catalog, paired JPEGs and the panoramic illustration.
pub const BUILTIN_WALLPAPERS: &[(&str, &[u8])] = &[
    (
        "rain_study.png",
        include_bytes!("../wallpapers/rain_study.png"),
    ),
    (
        "jade_peaks.png",
        include_bytes!("../wallpapers/jade_peaks.png"),
    ),
    (
        "blue_line.png",
        include_bytes!("../wallpapers/blue_line.png"),
    ),
    (
        "summit_glow.png",
        include_bytes!("../wallpapers/summit_glow.png"),
    ),
    ("catalog.json", include_bytes!("../wallpapers/catalog.json")),
    (
        "cloud_whale.png",
        include_bytes!("../wallpapers/cloud_whale.png"),
    ),
    (
        "cyber_neon_vk03.jpg",
        include_bytes!("../wallpapers/cyber_neon_vk03.jpg"),
    ),
    (
        "cyber_neon_b360.jpg",
        include_bytes!("../wallpapers/cyber_neon_b360.jpg"),
    ),
    (
        "edgerunners_night_vk03.jpg",
        include_bytes!("../wallpapers/edgerunners_night_vk03.jpg"),
    ),
    (
        "edgerunners_night_b360.jpg",
        include_bytes!("../wallpapers/edgerunners_night_b360.jpg"),
    ),
    (
        "biolum_shore_vk03.jpg",
        include_bytes!("../wallpapers/biolum_shore_vk03.jpg"),
    ),
    (
        "biolum_shore_b360.jpg",
        include_bytes!("../wallpapers/biolum_shore_b360.jpg"),
    ),
    (
        "twilight_harbor_vk03.jpg",
        include_bytes!("../wallpapers/twilight_harbor_vk03.jpg"),
    ),
    (
        "twilight_harbor_b360.jpg",
        include_bytes!("../wallpapers/twilight_harbor_b360.jpg"),
    ),
    (
        "aurora_camp_vk03.jpg",
        include_bytes!("../wallpapers/aurora_camp_vk03.jpg"),
    ),
    (
        "aurora_camp_b360.jpg",
        include_bytes!("../wallpapers/aurora_camp_b360.jpg"),
    ),
    (
        "crimson_torii_vk03.jpg",
        include_bytes!("../wallpapers/crimson_torii_vk03.jpg"),
    ),
    (
        "crimson_torii_b360.jpg",
        include_bytes!("../wallpapers/crimson_torii_b360.jpg"),
    ),
    (
        "sakura_shrine_vk03.jpg",
        include_bytes!("../wallpapers/sakura_shrine_vk03.jpg"),
    ),
    (
        "sakura_shrine_b360.jpg",
        include_bytes!("../wallpapers/sakura_shrine_b360.jpg"),
    ),
    (
        "wormhole_cosmos_vk03.jpg",
        include_bytes!("../wallpapers/wormhole_cosmos_vk03.jpg"),
    ),
    (
        "wormhole_cosmos_b360.jpg",
        include_bytes!("../wallpapers/wormhole_cosmos_b360.jpg"),
    ),
    (
        "synthwave_road_vk03.jpg",
        include_bytes!("../wallpapers/synthwave_road_vk03.jpg"),
    ),
    (
        "synthwave_road_b360.jpg",
        include_bytes!("../wallpapers/synthwave_road_b360.jpg"),
    ),
    (
        "cyber_alley_vk03.jpg",
        include_bytes!("../wallpapers/cyber_alley_vk03.jpg"),
    ),
    (
        "cyber_alley_b360.jpg",
        include_bytes!("../wallpapers/cyber_alley_b360.jpg"),
    ),
    (
        "pixel_cybercity_vk03.jpg",
        include_bytes!("../wallpapers/pixel_cybercity_vk03.jpg"),
    ),
    (
        "pixel_cybercity_b360.jpg",
        include_bytes!("../wallpapers/pixel_cybercity_b360.jpg"),
    ),
    (
        "autumn_camp_vk03.jpg",
        include_bytes!("../wallpapers/autumn_camp_vk03.jpg"),
    ),
    (
        "autumn_camp_b360.jpg",
        include_bytes!("../wallpapers/autumn_camp_b360.jpg"),
    ),
];

/// Embedded built-in demo MP4 clips.
pub const BUILTIN_DEMOS: &[(&str, &[u8])] = &[
    (
        "cyber_wave_demo.mp4",
        include_bytes!("../media/cyber_wave_demo.mp4"),
    ),
    (
        "b360_reactor_demo.mp4",
        include_bytes!("../media/b360_reactor_demo.mp4"),
    ),
];

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub data_root: PathBuf,
    pub config_path: PathBuf,
    pub media_dir: PathBuf,
    pub wallpapers_dir: PathBuf,
    pub custom_wallpapers_dir: PathBuf,
    pub libs_dir: PathBuf,
}

static APP_PATHS: OnceLock<AppPaths> = OnceLock::new();

pub fn app_paths() -> &'static AppPaths {
    APP_PATHS.get_or_init(|| {
        // Use %LOCALAPPDATA%\ValkyrieDualStudio for writable config/media/custom wallpapers
        // so the standalone .exe works cleanly from any folder (even Program Files / Downloads).
        let data_root = std::env::var_os("VALKYRIE_DATA_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| {
                std::env::var_os("LOCALAPPDATA")
                    .map(|v| PathBuf::from(v).join("ValkyrieDualStudio"))
                    .unwrap_or_else(|| {
                        std::env::current_exe()
                            .ok()
                            .and_then(|p| p.parent().map(|d| d.join("data")))
                            .unwrap_or_else(|| PathBuf::from("data"))
                    })
            });

        let config_dir = data_root.join("config");
        let media_dir = data_root.join("media");
        let wallpapers_dir = data_root.join("wallpapers");
        let custom_wallpapers_dir = wallpapers_dir.join("custom");
        let libs_dir = data_root.join("libs");

        let _ = fs::create_dir_all(&config_dir);
        let _ = fs::create_dir_all(&media_dir);
        let _ = fs::create_dir_all(&custom_wallpapers_dir);
        let _ = fs::create_dir_all(&libs_dir);

        let paths = AppPaths {
            data_root,
            config_path: config_dir.join("studio_v44.json"),
            media_dir,
            wallpapers_dir,
            custom_wallpapers_dir,
            libs_dir,
        };
        ensure_extracted_assets(&paths);
        paths
    })
}

fn ensure_extracted_assets(paths: &AppPaths) {
    // Extract libusb0.dll fallback into data_root/libs/
    let dll_dest = paths.libs_dir.join("libusb0.dll");
    if !dll_dest.exists() {
        let _ = fs::write(&dll_dest, EMBEDDED_LIBUSB0_DLL);
    }

    // Extract built-in demo videos on first run if media_dir is empty
    let has_any_media = fs::read_dir(&paths.media_dir)
        .ok()
        .map(|mut rd| rd.any(|e| e.ok().map(|x| x.path().is_file()).unwrap_or(false)))
        .unwrap_or(false);
    let marker = paths.media_dir.join(".demo_initialized");
    if !has_any_media && !marker.exists() {
        for (name, bytes) in BUILTIN_DEMOS {
            let dest = paths.media_dir.join(name);
            if !dest.exists() {
                let _ = fs::write(&dest, bytes);
            }
        }
    }

    if !marker.exists() {
        let _ = fs::write(marker, b"1");
    }

    // The renderer reads its embedded catalog. Preserve any on-disk v3 copies.
    for (name, bytes) in BUILTIN_WALLPAPERS {
        let dest = paths.wallpapers_dir.join(name);
        if !dest.exists() {
            let _ = fs::write(&dest, bytes);
        }
    }
}

pub fn find_libusb0_dll() -> Option<PathBuf> {
    let paths = app_paths();
    let mut candidates = vec![
        PathBuf::from(r"C:\Windows\System32\libusb0.dll"),
        paths.libs_dir.join("libusb0.dll"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("libusb0.dll"));
            candidates.push(dir.join("libs").join("libusb0.dll"));
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

pub fn sanitize_filename(name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("upload.bin");
    base.chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            _ => c,
        })
        .collect()
}

/// Write next to the original so the rename is atomic, including on Windows.
pub fn save_json(path: &Path, value: &impl serde::Serialize) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    let tmp = path.with_extension(format!("tmp-{:016x}", rand::random::<u64>()));
    let write = || -> std::io::Result<()> {
        use std::io::Write;
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&tmp)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)
    };
    write().map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!(
            "无法保存 {}，请检查目录写入权限或磁盘空间。{e}",
            path.display()
        )
    })
}

/// Reserve a distinct name for each upload. Old files are never overwritten.
pub fn unique_upload(
    dir: &Path,
    name: &str,
    same_stem: bool,
) -> Result<(PathBuf, fs::File), String> {
    let safe = sanitize_filename(name);
    let stem = Path::new(&safe)
        .file_stem()
        .and_then(|x| x.to_str())
        .unwrap_or("素材");
    let ext = Path::new(&safe)
        .extension()
        .and_then(|x| x.to_str())
        .ok_or("请选择带扩展名的文件")?;
    if stem.trim().is_empty() || stem.chars().count() > 150 {
        return Err("文件名过长或为空".into());
    }
    for i in 0..1000 {
        let label = if i == 0 {
            stem.to_string()
        } else {
            format!("{stem} ({i})")
        };
        if same_stem
            && ["jpg", "jpeg", "png", "bmp", "webp", "gif"]
                .iter()
                .any(|x| dir.join(format!("{label}.{x}")).exists())
        {
            continue;
        }
        let path = dir.join(format!("{label}.{ext}"));
        match fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)
        {
            Ok(f) => return Ok((path, f)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("重名文件过多，请更换文件名".into())
}
