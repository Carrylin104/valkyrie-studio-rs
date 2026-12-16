#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod calibration;
mod driver;
mod engine;
mod paths;
mod renderers;
mod scenes;
mod showcase;
mod sources;
mod themes;
mod web;

use std::net::SocketAddr;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::windows::WindowExtWindows;
use tao::window::{Icon as TaoIcon, WindowBuilder};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{
    Icon as TrayIconImg, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent,
};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK};
mod igpu;
use wry::WebViewBuilderExtWindows;
use wry::{WebContext, WebViewBuilder};

use crate::driver::hid_io::to_wide_null;
use crate::engine::DualScreenEngine;
use crate::paths::{APP_ICON_ICO, APP_VERSION};
use crate::web::{build_router, AppState};

#[derive(Debug)]
enum UserEvent {
    ShowWindow,
    QuitApp,
}

fn load_rgba_icon() -> Option<(Vec<u8>, u32, u32)> {
    let img = image::load_from_memory(APP_ICON_ICO).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some((img.into_raw(), w, h))
}

fn acquire_single_instance_mutex(preview: bool) -> bool {
    let name = to_wide_null(if preview {
        "Local\\ValkyrieDualStudio_v44_Preview"
    } else {
        "Local\\ValkyrieDualStudio_Rust_v3_Mutex"
    });
    unsafe {
        let h = CreateMutexW(None, false, PCWSTR(name.as_ptr()));
        if h.is_err() {
            return true;
        }
        GetLastError() != ERROR_ALREADY_EXISTS
    }
}

fn set_light_titlebar(hwnd_raw: isize) {
    let dark: i32 = 0;
    unsafe {
        let _ = DwmSetWindowAttribute(
            HWND(hwnd_raw as *mut _),
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const i32 as *const _,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

fn parse_cli_args() -> (bool, u16) {
    let args: Vec<String> = std::env::args().collect();
    let mut headless = false;
    let mut port = 8765u16;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--headless" => headless = true,
            "--port" if i + 1 < args.len() => {
                if let Ok(p) = args[i + 1].parse::<u16>() {
                    port = p;
                }
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    (headless, port)
}

fn bind_available_port(preferred: u16) -> (std::net::TcpListener, u16) {
    for p in preferred..preferred.saturating_add(40) {
        if let Ok(l) = std::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], p))) {
            let _ = l.set_nonblocking(true);
            let actual = l.local_addr().map(|v| v.port()).unwrap_or(p);
            return (l, actual);
        }
    }
    let l = std::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
        .expect("bind local loopback port");
    let _ = l.set_nonblocking(true);
    let p = l.local_addr().unwrap().port();
    (l, p)
}

fn report_window_error() {
    let msg = to_wide_null(
        "无法载入控制台，请检查 WebView2 运行时。为保留核显设置，软件不会自动切换到外部浏览器。",
    );
    let title = to_wide_null("Valkyrie Studio");
    unsafe {
        MessageBoxW(
            HWND::default(),
            PCWSTR(msg.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

fn main() {
    let (headless, preferred_port) = parse_cli_args();
    let check_ui = std::env::args().any(|a| a == "--check-ui");
    let isolated = check_ui || std::env::args().any(|a| a == "--preview-only");
    let default_preview = isolated && std::env::var_os("VALKYRIE_DATA_DIR").is_none();
    if default_preview {
        if let Some(root) = std::env::var_os("LOCALAPPDATA") {
            std::env::set_var(
                "VALKYRIE_DATA_DIR",
                std::path::PathBuf::from(root)
                    .join("ValkyrieDualStudio")
                    .join("Preview-4.4"),
            );
        }
    }

    if (!isolated || default_preview) && !acquire_single_instance_mutex(isolated) {
        if headless {
            eprintln!("Another instance is running.");
            return;
        }
        let msg = to_wide_null(
            "Valkyrie Dual Studio 已在后台运行！\n请点击右下角系统托盘图标打开控制窗口。",
        );
        let title = to_wide_null("Valkyrie Dual Studio");
        unsafe {
            MessageBoxW(
                HWND::default(),
                PCWSTR(msg.as_ptr()),
                PCWSTR(title.as_ptr()),
                MB_OK | MB_ICONINFORMATION,
            );
        }
        return;
    }

    let engine = DualScreenEngine::new(isolated);
    engine.start();

    let (std_listener, port) = bind_available_port(preferred_port);

    if headless {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("tokio runtime");
        let eng_shutdown = Arc::clone(&engine);
        let state = AppState {
            engine: Arc::clone(&engine),
            quit_callback: Arc::new(move || {
                eng_shutdown.stop();
                std::process::exit(0);
            }),
        };
        let router = build_router(state);
        rt.block_on(async move {
            let listener = tokio::net::TcpListener::from_std(std_listener).expect("tokio listener");
            eprintln!("Valkyrie Dual Studio {APP_VERSION} headless on http://127.0.0.1:{port}");
            let _ = axum::serve(listener, router).await;
        });
        engine.stop();
        return;
    }

    // State 0: WebView under construction, 1: event loop ready, 2: timed out.
    let boot = Arc::new(AtomicU8::new(0));
    let quit_boot = Arc::clone(&boot);
    let quit_engine = Arc::clone(&engine);
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy_quit = event_loop.create_proxy();

    // Start Axum HTTP/MJPEG server on background tokio runtime
    let eng_srv = Arc::clone(&engine);
    thread::Builder::new()
        .name("AxumServer".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("tokio runtime");
            let state = AppState {
                engine: eng_srv,
                quit_callback: Arc::new(move || {
                    if quit_boot.load(Ordering::Acquire) == 2 {
                        quit_engine.stop();
                        std::process::exit(0);
                    }
                    let _ = proxy_quit.send_event(UserEvent::QuitApp);
                }),
            };
            let router = build_router(state);
            rt.block_on(async move {
                let listener =
                    tokio::net::TcpListener::from_std(std_listener).expect("tokio listener");
                let _ = axum::serve(listener, router).await;
            });
        })
        .expect("spawn http server");

    let icon_rgba = load_rgba_icon();
    let win_icon = icon_rgba
        .as_ref()
        .and_then(|(rgba, w, h)| TaoIcon::from_rgba(rgba.clone(), *w, *h).ok());

    // Size in logical pixels so the bottom actions are reachable on scaled laptop displays.
    let available = event_loop
        .primary_monitor()
        .map(|monitor| monitor.size().to_logical::<f64>(monitor.scale_factor()))
        .unwrap_or(LogicalSize::new(1440.0, 980.0));
    let initial = LogicalSize::new(
        (available.width - 56.).clamp(760., 1360.),
        (available.height - 100.).clamp(480., 880.),
    );
    let minimum = LogicalSize::new(initial.width.min(980.), initial.height.min(660.));
    let window = WindowBuilder::new()
        .with_title(if isolated {
            "Valkyrie Studio 4.4.3 · 独立预览"
        } else {
            "Valkyrie Studio · 瓦尔基里双屏控制中心 4.4.3"
        })
        .with_visible(!check_ui)
        .with_inner_size(initial)
        .with_min_inner_size(minimum)
        .with_window_icon(win_icon)
        .build(&event_loop)
        .expect("create desktop window");

    set_light_titlebar(window.hwnd());

    let url = format!("http://127.0.0.1:{port}/");
    let mut context = WebContext::new(Some(crate::paths::app_paths().data_root.join("WebView44")));
    let check_proxy = event_loop.create_proxy();
    if check_ui {
        let _ = std::fs::write(
            crate::paths::app_paths().data_root.join("ui-test.txt"),
            "Creating WebView2",
        );
        thread::spawn(|| {
            thread::sleep(Duration::from_secs(24));
            std::process::exit(24);
        });
    }
    if !check_ui {
        let watch = Arc::clone(&boot);
        let shutdown = Arc::clone(&engine);
        thread::spawn(move || {
            thread::sleep(Duration::from_secs(15));
            if watch
                .compare_exchange(0, 2, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                report_window_error();
                shutdown.stop();
                std::process::exit(23);
            }
        });
    }
    let webview = {
        let webview_result = WebViewBuilder::with_web_context(&mut context)
            .with_additional_browser_args(crate::igpu::browser_args())
            .with_initialization_script(if check_ui {
                "window.__CHECK_GRAPHICS__ = true;"
            } else {
                "void 0;"
            })
            .with_ipc_handler(move |message| {
                if check_ui {
                    if let Some(info) = message.body().strip_prefix("renderer=") {
                        let _ = std::fs::write(
                            crate::paths::app_paths().data_root.join("renderer.txt"),
                            info,
                        );
                    }
                }
                if check_ui && message.body() == "studio-ready" {
                    let _ = std::fs::write(
                        crate::paths::app_paths().data_root.join("ui-test.txt"),
                        "OK",
                    );
                    let _ = check_proxy.send_event(UserEvent::QuitApp);
                }
            })
            .with_url(&url)
            .with_initialization_script(
                "window.__VALKYRIE_DESKTOP__ = true; window.__VALKYRIE_RUNTIME__ = 'Rust v4.4.3';",
            )
            .build(&window);
        let had_timeout = boot.swap(1, Ordering::AcqRel) == 2;
        match webview_result {
            Ok(v) if !had_timeout => Some(v),
            Err(e) if check_ui => {
                let _ = std::fs::write(
                    crate::paths::app_paths().data_root.join("ui-test.txt"),
                    format!("WebView2 error: {e}"),
                );
                std::process::exit(22);
            }
            _ => {
                window.set_visible(false);
                if !had_timeout {
                    report_window_error();
                }
                engine.stop();
                return;
            }
        }
    };
    boot.store(1, Ordering::Release);

    // Native Windows System Tray
    let item_show = MenuItem::new("显示主控台", true, None);
    let item_dim = MenuItem::new("夜间调暗 / 恢复原亮度", true, None);
    let item_mc = MenuItem::new("切回官方 Myth.Cool", !isolated, None);
    let item_quit = MenuItem::new("退出程序并释放双屏", true, None);

    let id_show = item_show.id().clone();
    let id_dim = item_dim.id().clone();
    let id_mc = item_mc.id().clone();
    let id_quit = item_quit.id().clone();

    let tray_menu = Menu::new();
    let _ = tray_menu.append(&item_show);
    let _ = tray_menu.append(&PredefinedMenuItem::separator());
    let _ = tray_menu.append(&item_dim);
    let _ = tray_menu.append(&item_mc);
    let _ = tray_menu.append(&PredefinedMenuItem::separator());
    let _ = tray_menu.append(&item_quit);

    let tray_icon_img = icon_rgba
        .as_ref()
        .and_then(|(rgba, w, h)| TrayIconImg::from_rgba(rgba.clone(), *w, *h).ok());

    let _tray = tray_icon_img.filter(|_| !check_ui).and_then(|img| {
        TrayIconBuilder::new()
            .with_tooltip("Valkyrie Dual Studio (Rust) — VK03 + B360 双屏控制")
            .with_icon(img)
            .with_menu(Box::new(tray_menu))
            .build()
            .ok()
    });

    // Forward tray menu & double-click events cleanly
    let proxy_tray = event_loop.create_proxy();
    let eng_tray = Arc::clone(&engine);
    MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
        if ev.id == id_show {
            let _ = proxy_tray.send_event(UserEvent::ShowWindow);
        } else if ev.id == id_dim {
            let _ = eng_tray.toggle_night_dim();
        } else if ev.id == id_mc {
            let _ = eng_tray.switch_to_mythcool();
        } else if ev.id == id_quit {
            let _ = proxy_tray.send_event(UserEvent::QuitApp);
        }
    }));

    let proxy_click = event_loop.create_proxy();
    TrayIconEvent::set_event_handler(Some(move |ev: TrayIconEvent| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = ev
        {
            let _ = proxy_click.send_event(UserEvent::ShowWindow);
        }
    }));

    let eng_loop = Arc::clone(&engine);
    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                // Hide to system tray so dual screens keep streaming silently
                if _tray.is_some() {
                    if let Some(view) = &webview {
                        let _ = view.evaluate_script("window.setNativeHidden?.(true)");
                    }
                    window.set_visible(false);
                } else {
                    eng_loop.stop();
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(size),
                ..
            } => {
                let hidden = size.width == 0 || size.height == 0 || window.is_minimized();
                if let Some(view) = &webview {
                    let _ = view.evaluate_script(&format!("window.setNativeHidden?.({hidden})"));
                }
            }
            Event::UserEvent(UserEvent::ShowWindow) => {
                if let Some(view) = &webview {
                    window.set_visible(true);
                    let _ = view.evaluate_script("window.setNativeHidden?.(false)");
                    window.set_minimized(false);
                    window.set_focus();
                }
            }
            Event::UserEvent(UserEvent::QuitApp) => {
                eng_loop.stop();
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}
