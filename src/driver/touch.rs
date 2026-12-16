//! VK03 Capacitive Touchscreen HID listener (`VID=374A PID=A401`) + Web synthetic tap injector.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};

use super::hid_io::{enumerate_hid_devices, to_wide_null};
use super::protocol::{TOUCH_PID, TOUCH_VID};

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct TouchEvent {
    pub kind: String, // "tap" | "down" | "move" | "up"
    pub x: f32,
    pub y: f32,
    pub raw_x: u16,
    pub raw_y: u16,
    pub timestamp: f64,
}

#[derive(Debug, Clone)]
pub struct TouchCalibration {
    pub swap_xy: bool,
    pub invert_x: bool,
    pub invert_y: bool,
}

#[derive(Debug, Clone)]
pub struct TouchSnapshot {
    pub available: bool,
    pub status: String,
    pub last_xy: [f32; 2],
    pub last_raw_x: u16,
    pub last_raw_y: u16,
    pub last_raw_hex: String,
}

type TouchCallback = Arc<dyn Fn(TouchEvent) + Send + Sync>;

struct TouchState {
    cal: TouchCalibration,
    logical_max_x: u16,
    logical_max_y: u16,
    available: bool,
    status: String,
    last_event: Option<TouchEvent>,
    last_raw_hex: String,
    was_down: bool,
    last_tap_t: f64,
    active_handle: Option<isize>,
    callback: Option<TouchCallback>,
}

pub struct Vk03TouchListener {
    running: Arc<AtomicBool>,
    state: Arc<Mutex<TouchState>>,
    generation: AtomicU64,
}

fn unix_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

impl Vk03TouchListener {
    pub fn new(swap_xy: bool, invert_x: bool, invert_y: bool) -> Arc<Self> {
        Arc::new(Self {
            running: Arc::new(AtomicBool::new(false)),
            generation: AtomicU64::new(0),
            state: Arc::new(Mutex::new(TouchState {
                cal: TouchCalibration {
                    swap_xy,
                    invert_x,
                    invert_y,
                },
                logical_max_x: 360,
                logical_max_y: 960,
                available: false,
                status: "未启动".into(),
                last_event: None,
                last_raw_hex: String::new(),
                was_down: false,
                last_tap_t: 0.0,
                active_handle: None,
                callback: None,
            })),
        })
    }

    pub fn set_callback(&self, cb: TouchCallback) {
        self.state.lock().unwrap().callback = Some(cb);
    }

    pub fn set_calibration(&self, swap_xy: bool, invert_x: bool, invert_y: bool) {
        let mut s = self.state.lock().unwrap();
        s.cal = TouchCalibration {
            swap_xy,
            invert_x,
            invert_y,
        };
    }

    pub fn snapshot(&self) -> TouchSnapshot {
        let s = self.state.lock().unwrap();
        let (xy, rx, ry) = match &s.last_event {
            Some(ev) => (
                [
                    (ev.x * 1000.0).round() / 1000.0,
                    (ev.y * 1000.0).round() / 1000.0,
                ],
                ev.raw_x,
                ev.raw_y,
            ),
            None => ([0.5, 0.5], 0, 0),
        };
        TouchSnapshot {
            available: s.available,
            status: s.status.clone(),
            last_xy: xy,
            last_raw_x: rx,
            last_raw_y: ry,
            last_raw_hex: s.last_raw_hex.clone(),
        }
    }

    pub fn inject_tap(&self, nx: f32, ny: f32) {
        let ev = TouchEvent {
            kind: "synthetic".into(),
            x: nx.clamp(0.0, 1.0),
            y: ny.clamp(0.0, 1.0),
            raw_x: 0,
            raw_y: 0,
            timestamp: unix_now(),
        };
        let cb = {
            let mut s = self.state.lock().unwrap();
            s.last_event = Some(ev.clone());
            s.callback.clone()
        };
        if let Some(cb) = cb {
            cb(ev);
        }
    }

    pub fn start(self: &Arc<Self>) {
        if self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let me = Arc::clone(self);
        let _ = thread::Builder::new()
            .name("VK03Touch".into())
            .spawn(move || me.read_loop(generation));
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        self.generation.fetch_add(1, Ordering::SeqCst);
        let mut st = self.state.lock().unwrap();
        st.available = false;
        st.was_down = false;
        st.status = "触控通道未启用".into();
        if let Some(raw) = st.active_handle.take() {
            unsafe {
                let _ = windows::Win32::System::IO::CancelIoEx(HANDLE(raw as *mut _), None);
            }
        }
        // The reader owns the handle and closes it exactly once.
    }
    fn parse_hid_report(&self, data: &[u8]) {
        if data.len() < 6 {
            return;
        }
        let hex: String = data
            .iter()
            .take(12)
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .join(" ");

        let tip = (data[1] & 0x01) != 0;
        let (rx, ry) = if data.len() >= 7 {
            (
                u16::from_le_bytes([data[3], data[4]]),
                u16::from_le_bytes([data[5], data[6]]),
            )
        } else {
            (
                u16::from_le_bytes([data[2], data[3]]),
                u16::from_le_bytes([data[4], data[5]]),
            )
        };

        let mut events = Vec::new();
        let cb = {
            let mut s = self.state.lock().unwrap();
            s.last_raw_hex = hex;

            if rx > s.logical_max_x {
                s.logical_max_x = if rx <= 4095 {
                    4095
                } else if rx <= 16383 {
                    16383
                } else {
                    32767
                };
            }
            if ry > s.logical_max_y {
                s.logical_max_y = if ry <= 4095 {
                    4095
                } else if ry <= 16383 {
                    16383
                } else {
                    32767
                };
            }

            let mut nx = (rx as f32 / s.logical_max_x.max(1) as f32).clamp(0.0, 1.0);
            let mut ny = (ry as f32 / s.logical_max_y.max(1) as f32).clamp(0.0, 1.0);
            if s.cal.swap_xy {
                std::mem::swap(&mut nx, &mut ny);
            }
            if s.cal.invert_x {
                nx = 1.0 - nx;
            }
            if s.cal.invert_y {
                ny = 1.0 - ny;
            }

            let now = unix_now();
            if tip && !s.was_down {
                s.was_down = true;
                let ev_down = TouchEvent {
                    kind: "down".into(),
                    x: nx,
                    y: ny,
                    raw_x: rx,
                    raw_y: ry,
                    timestamp: now,
                };
                s.last_event = Some(ev_down.clone());
                events.push(ev_down);
                if now - s.last_tap_t > 0.22 {
                    s.last_tap_t = now;
                    let ev_tap = TouchEvent {
                        kind: "tap".into(),
                        x: nx,
                        y: ny,
                        raw_x: rx,
                        raw_y: ry,
                        timestamp: now,
                    };
                    s.last_event = Some(ev_tap.clone());
                    events.push(ev_tap);
                }
            } else if tip && s.was_down {
                let ev = TouchEvent {
                    kind: "move".into(),
                    x: nx,
                    y: ny,
                    raw_x: rx,
                    raw_y: ry,
                    timestamp: now,
                };
                s.last_event = Some(ev.clone());
                events.push(ev);
            } else if !tip && s.was_down {
                s.was_down = false;
                let ev = TouchEvent {
                    kind: "up".into(),
                    x: nx,
                    y: ny,
                    raw_x: rx,
                    raw_y: ry,
                    timestamp: now,
                };
                s.last_event = Some(ev.clone());
                events.push(ev);
            }
            s.callback.clone()
        };

        if let Some(cb) = cb {
            for ev in events {
                cb(ev);
            }
        }
    }

    fn read_loop(&self, generation: u64) {
        while self.running.load(Ordering::SeqCst)
            && self.generation.load(Ordering::SeqCst) == generation
        {
            let mut cands = enumerate_hid_devices(TOUCH_VID, TOUCH_PID);
            cands.sort_by_key(|c| {
                (
                    if c.usage_page == 0x0D && c.usage == 0x04 {
                        0
                    } else {
                        1
                    },
                    std::cmp::Reverse(c.input_len),
                )
            });

            if cands.is_empty() {
                {
                    let mut s = self.state.lock().unwrap();
                    if self.generation.load(Ordering::SeqCst) != generation {
                        return;
                    }
                    s.available = false;
                    s.status = "未检测到 VK03 触控设备 (374A:A401)".into();
                }
                thread::sleep(Duration::from_secs(3));
                continue;
            }

            let mut opened = false;
            for cand in cands {
                if cand.input_len == 0 {
                    continue;
                }
                let wide = to_wide_null(&cand.path);
                let handle = unsafe {
                    CreateFileW(
                        PCWSTR(wide.as_ptr()),
                        GENERIC_READ.0,
                        FILE_SHARE_READ | FILE_SHARE_WRITE,
                        None,
                        OPEN_EXISTING,
                        FILE_FLAGS_AND_ATTRIBUTES(0),
                        None,
                    )
                };
                let Ok(handle) = handle else { continue };
                if handle == INVALID_HANDLE_VALUE || handle.is_invalid() {
                    continue;
                }

                opened = true;
                {
                    let mut s = self.state.lock().unwrap();
                    if self.generation.load(Ordering::SeqCst) != generation {
                        unsafe {
                            let _ = CloseHandle(handle);
                        }
                        return;
                    }
                    s.active_handle = Some(handle.0 as isize);
                    s.available = true;
                    s.status = format!(
                        "已连接触控 (Usage=0x{:02X}:0x{:02X}, in={}B)",
                        cand.usage_page, cand.usage, cand.input_len
                    );
                }

                let mut buf = vec![0u8; cand.input_len.max(64)];
                while self.running.load(Ordering::SeqCst)
                    && self.generation.load(Ordering::SeqCst) == generation
                {
                    let mut nread = 0u32;
                    let ok = unsafe {
                        ReadFile(
                            handle,
                            Some(&mut buf[..cand.input_len]),
                            Some(&mut nread),
                            None,
                        )
                    };
                    if ok.is_err() {
                        break;
                    }
                    if nread > 0 && self.generation.load(Ordering::SeqCst) == generation {
                        self.parse_hid_report(&buf[..nread as usize]);
                    }
                }

                {
                    let mut s = self.state.lock().unwrap();
                    if s.active_handle == Some(handle.0 as isize) {
                        s.active_handle = None;
                        if self.generation.load(Ordering::SeqCst) == generation {
                            s.available = false;
                            s.was_down = false;
                            s.status = "触控连接已断开，正在重连".into();
                        }
                    }
                }
                unsafe {
                    let _ = CloseHandle(handle);
                }
                break;
            }

            if !opened {
                {
                    let mut s = self.state.lock().unwrap();
                    if self.generation.load(Ordering::SeqCst) != generation {
                        return;
                    }
                    s.available = false;
                    s.status = "已发现触控设备 (Web 画布点击可用；物理直读受系统独占保护)".into();
                }
                thread::sleep(Duration::from_secs(5));
            } else {
                thread::sleep(Duration::from_secs(1));
            }
        }
    }
}
