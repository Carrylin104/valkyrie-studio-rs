//! Windows integrated-only graphics policy. The adapter LUID changes across boots.
//! Use the installed Ryzen iGPU PCI ID or the WDDM HybridIntegrated bit, never
//! ordinal zero. No vendor runtime or discrete management API is loaded.
use crate::sources::telemetry::GpuReading;
use std::{collections::HashMap, ffi::c_void, mem::size_of, sync::OnceLock};
#[derive(Clone, Copy, Default)]
#[repr(C)]
struct Adapter {
    handle: u32,
    low: u32,
    high: i32,
    sources: u32,
    preferred: i32,
}
#[repr(C)]
struct List {
    length: u32,
    adapters: *mut Adapter,
}
#[repr(C)]
struct Query {
    handle: u32,
    kind: i32,
    ptr: *mut c_void,
    bytes: u32,
}
#[repr(C)]
#[derive(Default)]
struct Perf {
    index: u32,
    frequencies: [u64; 5],
    fan_rpm: u32,
    power_percent: u32,
    temperature: u32,
    override_state: u8,
}
#[link(name = "gdi32")]
extern "system" {
    fn D3DKMTEnumAdapters2(request: *mut List) -> i32;
    fn D3DKMTQueryAdapterInfo(request: *mut Query) -> i32;
    fn D3DKMTCloseAdapter(handle: *const u32) -> i32;
}
fn info<T: Default>(adapter: Adapter, kind: i32) -> Option<T> {
    let mut data = T::default();
    let mut q = Query {
        handle: adapter.handle,
        kind,
        ptr: std::ptr::addr_of_mut!(data).cast(),
        bytes: size_of::<T>() as u32,
    };
    (unsafe { D3DKMTQueryAdapterInfo(&mut q) } >= 0).then_some(data)
}
struct Integrated {
    adapter: Adapter,
    name: &'static str,
}
fn integrated() -> Option<&'static Integrated> {
    static FOUND: OnceLock<Option<Integrated>> = OnceLock::new();
    FOUND
        .get_or_init(|| {
            let mut adapters = [Adapter::default(); 32];
            let mut list = List {
                length: 32,
                adapters: adapters.as_mut_ptr(),
            };
            if unsafe { D3DKMTEnumAdapters2(&mut list) } < 0 {
                return None;
            }
            let mut found = None;
            for adapter in adapters.iter().copied().take(list.length as usize) {
                let ids = info::<[u32; 7]>(adapter, 31).unwrap_or_default();
                let flags = info::<u32>(adapter, 15).unwrap_or_default();
                let ryzen = ids[1] == 0x1002 && ids[2] == 0x13c0;
                let hybrid =
                    flags & 0x20 != 0 && flags & 0x0c == 0 && matches!(ids[1], 0x1002 | 0x8086);
                if found.is_none() && (ryzen || hybrid) {
                    found = Some(Integrated {
                        adapter,
                        name: if ryzen {
                            "AMD Radeon(TM) Graphics"
                        } else if ids[1] == 0x8086 {
                            "Intel 核显"
                        } else {
                            "AMD 核显"
                        },
                    });
                } else {
                    unsafe {
                        D3DKMTCloseAdapter(&adapter.handle);
                    }
                }
            }
            found
        })
        .as_ref()
}
pub fn browser_args() -> String {
    if let Some(gpu) = integrated() {
        format!("--use-angle=d3d11 --use-adapter-luid={},{} --force-low-power-gpu --disable-accelerated-video-decode",gpu.adapter.high,gpu.adapter.low)
    } else {
        "--disable-gpu --disable-gpu-compositing".into()
    }
}
#[repr(C)]
struct Item {
    name: *const u16,
    status: u32,
    value: f64,
}
type Handle = *mut c_void;
#[link(name = "pdh")]
extern "system" {
    fn PdhOpenQueryW(source: *const u16, user: usize, q: *mut Handle) -> u32;
    fn PdhAddEnglishCounterW(q: Handle, name: *const u16, user: usize, counter: *mut Handle)
        -> u32;
    fn PdhCollectQueryData(q: Handle) -> u32;
    fn PdhGetFormattedCounterArrayW(
        c: Handle,
        format: u32,
        bytes: *mut u32,
        count: *mut u32,
        data: *mut Item,
    ) -> u32;
    fn PdhCloseQuery(q: Handle) -> u32;
}
pub struct Counters {
    q: Handle,
    engine: Handle,
    mem: Handle,
    token: String,
    capacity: i32,
}
impl Drop for Counters {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.q);
        }
    }
}
impl Counters {
    pub fn open() -> Option<Self> {
        let a = integrated()?.adapter;
        let mut q = std::ptr::null_mut();
        if unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut q) } != 0 {
            return None;
        }
        let add = |path: &str| {
            let wide: Vec<_> = path.encode_utf16().chain([0]).collect();
            let mut c = std::ptr::null_mut();
            unsafe {
                PdhAddEnglishCounterW(q, wide.as_ptr(), 0, &mut c);
            }
            c
        };
        let engine = add(r"\GPU Engine(*)\Utilization Percentage");
        let mem = add(r"\GPU Adapter Memory(*)\Dedicated Usage");
        let token = format!("luid_0x{:08x}_0x{:08x}_", a.high, a.low);
        let capacity = (info::<[u64; 3]>(a, 3).unwrap_or_default()[0] >> 20) as i32;
        unsafe {
            PdhCollectQueryData(q);
        }
        Some(Self {
            q,
            engine,
            mem,
            token,
            capacity,
        })
    }
    fn values(&self, counter: Handle) -> Vec<(String, f64)> {
        let mut results = vec![];
        if counter.is_null() {
            return results;
        }
        let (mut bytes, mut count) = (0u32, 0u32);
        unsafe {
            PdhGetFormattedCounterArrayW(
                counter,
                0x200,
                &mut bytes,
                &mut count,
                std::ptr::null_mut(),
            );
            if bytes == 0 || bytes > 32 * 1024 * 1024 {
                return results;
            }
            let mut buf = vec![0u64; (bytes as usize).div_ceil(8)];
            let p = buf.as_mut_ptr().cast::<Item>();
            if PdhGetFormattedCounterArrayW(counter, 0x200, &mut bytes, &mut count, p) != 0 {
                return results;
            }
            let end = buf.as_ptr() as usize + buf.len() * 8;
            for ix in 0..(count as usize).min(buf.len() * 8 / size_of::<Item>()) {
                let it = &*p.add(ix);
                let addr = it.name as usize;
                if it.status > 1 || addr < buf.as_ptr() as usize || addr >= end || addr % 2 != 0 {
                    continue;
                }
                let wide = std::slice::from_raw_parts(it.name, ((end - addr) / 2).min(1024));
                let len = wide.iter().position(|&x| x == 0).unwrap_or(wide.len());
                let name = String::from_utf16_lossy(&wide[..len]).to_ascii_lowercase();
                if let Some((_, key)) = name.split_once(&self.token) {
                    results.push((key.into(), it.value))
                }
            }
        }
        results
    }
    pub fn read(&self) -> Option<GpuReading> {
        let gpu = integrated()?;
        let mut engines = HashMap::<String, f64>::new();
        let mut used = 0;
        if unsafe { PdhCollectQueryData(self.q) } == 0 {
            for (key, amount) in self.values(self.engine) {
                *engines.entry(key).or_default() += amount;
            }
            used = (self.values(self.mem).iter().map(|(_, n)| n).sum::<f64>() / 1048576.).round()
                as i32;
        }
        let util = engines
            .into_values()
            .fold(0., f64::max)
            .round()
            .clamp(0., 100.) as i32;
        let raw = info::<Perf>(gpu.adapter, 62)
            .unwrap_or_default()
            .temperature;
        let temp = if (1..=1300).contains(&raw) {
            ((raw + 5) / 10) as i32
        } else {
            0
        };
        Some(GpuReading {
            fan: None,
            name: gpu.name.into(),
            temp,
            util,
            mem_used: used,
            mem_total: self.capacity,
            power: 0.0,
        })
    }
}
