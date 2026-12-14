//! Low-overhead background hardware telemetry poller (CPU, RAM, Net, integrated GPU).

use super::sensors::{read_extra, ExtraSensors};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use sysinfo::{Networks, ProcessesToUpdate, System};

#[derive(Debug, Clone, Serialize)]
pub struct TelemetrySnapshot {
    pub cpu_pct: f32,
    pub cpu_freq_ghz: f32,
    pub cpu_cores: usize,
    pub ram_pct: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub gpu_name: String,
    pub gpu_available: bool,
    pub gpu_source: String,
    pub gpu_fan: Option<u32>,
    pub warn_temp: i32,
    pub cpu_temp: Option<f32>,
    pub extra: ExtraSensors,
    pub extra_ready: bool,
    pub cpu_name: String,
    pub ram_history: Vec<f32>,
    pub gpu_temp_history: Vec<f32>,
    pub samples: usize,
    pub gpu_temp: i32,
    pub gpu_util: i32,
    pub gpu_mem_used: i32,
    pub gpu_mem_total: i32,
    pub gpu_power: f32,
    pub net_down_kbps: f32,
    pub net_up_kbps: f32,
    pub cpu_history: Vec<f32>,
    pub gpu_history: Vec<f32>,
    pub system_free_gib: Option<f64>,
    pub uptime_seconds: u64,
    pub net_history: Vec<f32>,
}

impl TelemetrySnapshot {
    pub fn temperature(&self) -> String {
        if self.gpu_temp > 0 {
            format!("{}°C", self.gpu_temp)
        } else {
            "—".into()
        }
    }
}
pub struct TelemetryProvider {
    running: Arc<AtomicBool>,
    extra_enabled: AtomicBool,
    state: Arc<Mutex<TelemetrySnapshot>>,
}

impl TelemetryProvider {
    pub fn new(history_len: usize) -> Arc<Self> {
        let mut sys = System::new();
        sys.refresh_memory();
        sys.refresh_cpu_list(sysinfo::CpuRefreshKind::new());
        let cores = sys.cpus().len().max(1);
        let total_gb =
            ((sys.total_memory() as f64) / (1024.0 * 1024.0 * 1024.0) * 10.0).round() / 10.0;

        Arc::new(Self {
            running: Arc::new(AtomicBool::new(false)),
            extra_enabled: AtomicBool::new(false),
            state: Arc::new(Mutex::new(TelemetrySnapshot {
                cpu_pct: 0.0,
                cpu_freq_ghz: 0.0,
                cpu_cores: cores,
                ram_pct: 0.0,
                ram_used_gb: 0.0,
                ram_total_gb: total_gb as f32,
                gpu_name: String::new(),
                gpu_available: false,
                gpu_source: "未连接".into(),
                gpu_fan: None,
                warn_temp: 78,
                cpu_temp: None,
                extra: ExtraSensors::default(),
                extra_ready: false,
                cpu_name: String::new(),
                ram_history: vec![0.; history_len],
                gpu_temp_history: vec![0.; history_len],
                samples: 0,
                gpu_temp: 0,
                gpu_util: 0,
                gpu_mem_used: 0,
                gpu_mem_total: 0,
                gpu_power: 0.0,
                net_down_kbps: 0.0,
                net_up_kbps: 0.0,
                cpu_history: vec![0.0; history_len],
                gpu_history: vec![0.0; history_len],
                system_free_gib: None,
                uptime_seconds: 0,
                net_history: vec![0.0; history_len],
            })),
        })
    }

    pub fn set_options(&self, enabled: bool, warn: i32) {
        self.extra_enabled.store(enabled, Ordering::Relaxed);
        self.state.lock().unwrap().warn_temp = warn.clamp(50, 110);
    }

    pub fn start(self: &Arc<Self>) {
        if self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        let me = Arc::clone(self);
        let _ = thread::Builder::new()
            .name("TelemetryPoller".into())
            .spawn(move || me.poll_loop());
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }

    pub fn snapshot(&self) -> TelemetrySnapshot {
        self.state.lock().unwrap().clone()
    }

    fn poll_loop(&self) {
        let hist_len = self.state.lock().unwrap().cpu_history.len();
        let mut cpu_hist: VecDeque<f32> = VecDeque::from(vec![0.0; hist_len]);
        let mut gpu_hist: VecDeque<f32> = VecDeque::from(vec![0.0; hist_len]);
        let mut net_hist: VecDeque<f32> = VecDeque::from(vec![0.0; hist_len]);

        let mut sys = System::new();
        sys.refresh_cpu_all();
        let counters = crate::igpu::Counters::open();
        let mut counter = 0usize;
        let mut extra = None;
        let mut free = None;
        let mut networks = Networks::new_with_refreshed_list();
        let mut last_t = Instant::now();

        while self.running.load(Ordering::SeqCst) {
            sys.refresh_cpu_all();
            sys.refresh_memory();
            networks.refresh();

            let cpu_pct = (sys.global_cpu_usage() * 10.0).round() / 10.0;
            let cpu_freq_ghz = sys
                .cpus()
                .first()
                .map(|c| ((c.frequency() as f32 / 1000.0) * 100.0).round() / 100.0)
                .unwrap_or(0.0);

            let total_mem = sys.total_memory().max(1) as f64;
            let used_mem = sys.used_memory() as f64;
            let ram_pct = (((used_mem / total_mem) * 100.0) * 10.0).round() / 10.0;
            let ram_used_gb = ((used_mem / (1024.0 * 1024.0 * 1024.0)) * 10.0).round() / 10.0;
            let ram_total_gb = ((total_mem / (1024.0 * 1024.0 * 1024.0)) * 10.0).round() / 10.0;

            let dt = last_t.elapsed().as_secs_f64().max(0.1);
            last_t = Instant::now();
            let mut rx_bytes = 0u64;
            let mut tx_bytes = 0u64;
            for (_name, data) in networks.iter() {
                rx_bytes = rx_bytes.saturating_add(data.received());
                tx_bytes = tx_bytes.saturating_add(data.transmitted());
            }
            let down_kbps = (((rx_bytes as f64 / dt / 1024.0) * 10.0).round() / 10.0) as f32;
            let up_kbps = (((tx_bytes as f64 / dt / 1024.0) * 10.0).round() / 10.0) as f32;

            let started = Instant::now();
            let gpu = counters.as_ref().and_then(|adapter| adapter.read());
            if !self.extra_enabled.load(Ordering::Relaxed) {
                extra = None;
            } else if counter % 2 == 0 {
                extra = read_extra();
            }
            if counter % 30 == 0 {
                free = system_space();
            }
            counter = counter.wrapping_add(1);
            let gpu_util_f = gpu.as_ref().map(|g| g.util as f32).unwrap_or(0.0);

            cpu_hist.pop_front();
            cpu_hist.push_back(cpu_pct);
            gpu_hist.pop_front();
            gpu_hist.push_back(gpu_util_f);
            net_hist.pop_front();
            net_hist.push_back(down_kbps);

            {
                let mut st = self.state.lock().unwrap();
                st.cpu_name = sys
                    .cpus()
                    .first()
                    .map(|v| v.brand().to_string())
                    .unwrap_or_default();
                st.system_free_gib = free;
                st.uptime_seconds = System::uptime();
                st.cpu_pct = cpu_pct;
                st.extra_ready = extra.is_some();
                st.extra = extra.clone().unwrap_or_default();
                st.extra.gpu_hotspot = None;
                st.cpu_temp = st.extra.cpu_temp;
                st.ram_history.rotate_left(1);
                st.ram_history[hist_len - 1] = ram_pct as f32;
                st.gpu_temp_history.rotate_left(1);
                st.gpu_temp_history[hist_len - 1] =
                    gpu.as_ref().map(|g| g.temp as f32).unwrap_or(0.);
                st.samples = (st.samples + 1).min(hist_len);
                st.gpu_available = gpu.is_some();
                st.cpu_freq_ghz = cpu_freq_ghz;
                st.ram_pct = ram_pct as f32;
                st.ram_used_gb = ram_used_gb as f32;
                st.ram_total_gb = ram_total_gb as f32;
                st.net_down_kbps = down_kbps;
                st.net_up_kbps = up_kbps;
                st.cpu_history = cpu_hist.iter().copied().collect();
                st.gpu_history = gpu_hist.iter().copied().collect();
                st.net_history = net_hist.iter().copied().collect();
                if let Some(g) = gpu {
                    st.gpu_source = "核显 · WDDM".into();
                    st.gpu_fan = g.fan;
                    st.gpu_name = g.name;
                    st.gpu_temp = g.temp;
                    st.gpu_util = g.util;
                    st.gpu_mem_used = g.mem_used;
                    st.gpu_mem_total = g.mem_total;
                    st.gpu_power = g.power;
                } else {
                    st.gpu_source = "未连接".into();
                    st.gpu_name.clear();
                    st.gpu_fan = None;
                    st.gpu_temp = 0;
                    st.gpu_util = 0;
                    st.gpu_mem_used = 0;
                    st.gpu_mem_total = 0;
                    st.gpu_power = 0.;
                }
            }

            thread::sleep(Duration::from_secs(1).saturating_sub(started.elapsed()));
        }
    }
}

#[derive(Clone)]
pub(crate) struct GpuReading {
    pub fan: Option<u32>,
    pub name: String,
    pub temp: i32,
    pub util: i32,
    pub mem_used: i32,
    pub mem_total: i32,
    pub power: f32,
}

/// Detect whether official `MythCool.exe` is currently running.
pub fn is_mythcool_running() -> bool {
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        false,
        sysinfo::ProcessRefreshKind::new(),
    );
    sys.processes().values().any(|p| {
        p.name()
            .to_string_lossy()
            .to_ascii_lowercase()
            .eq("mythcool.exe")
    })
}

// Ask Windows for the available space on the OS volume only. Don't wake other drives.
fn system_space() -> Option<f64> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(
            directory: *const u16,
            available: *mut u64,
            total: *mut u64,
            free: *mut u64,
        ) -> i32;
    }
    let drive = std::env::var("SystemDrive").ok()?;
    let root: Vec<_> = format!("{drive}\\").encode_utf16().chain([0]).collect();
    let mut available = 0u64;
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            root.as_ptr(),
            &mut available,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(available as f64 / 1073741824.)
}
