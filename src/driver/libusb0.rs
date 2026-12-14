//! Dynamic FFI binding to Windows 64-bit `libusb0.dll` (libusb-win32) for MS9132 Bulk OUT.
//!
//! CRITICAL HARDWARE SAFETY REDLINE:
//!   NEVER expose or call `usb_reset` on MS9132 (VID_345F:PID_9132)!
//!   USB bus reset locks MS9132 firmware into VID_0000&PID_0005.
//!
//! Struct packing verified directly against `libusb-win32` (`_PATH_MAX = 511`, `pack(1)` on win32).

use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_uint, c_void, CStr};
use std::sync::{Mutex, OnceLock};

use libloading::Library;
use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_DWORD,
    REG_SZ, REG_VALUE_TYPE,
};

use super::hid_io::{get_usb_composite_parent, to_wide_null, wide_buf_to_string};
use crate::paths::find_libusb0_dll;

const PATH_MAX_PLUS_1: usize = 512; // _PATH_MAX (511) + 1 on win32

#[repr(C, packed(1))]
pub struct UsbDeviceDescriptor {
    pub b_length: u8,
    pub b_descriptor_type: u8,
    pub bcd_usb: u16,
    pub b_device_class: u8,
    pub b_device_sub_class: u8,
    pub b_device_protocol: u8,
    pub b_max_packet_size0: u8,
    pub id_vendor: u16,
    pub id_product: u16,
    pub bcd_device: u16,
    pub i_manufacturer: u8,
    pub i_product: u8,
    pub i_serial_number: u8,
    pub b_num_configurations: u8,
}

#[repr(C, packed(1))]
pub struct UsbDevice {
    pub next: *mut UsbDevice,
    pub prev: *mut UsbDevice,
    pub filename: [c_char; PATH_MAX_PLUS_1],
    pub bus: *mut UsbBus,
    pub descriptor: UsbDeviceDescriptor,
    pub config: *mut c_void,
    pub dev: *mut c_void,
    pub devnum: u8,
    pub num_children: u8,
    pub children: *mut *mut UsbDevice,
}

#[repr(C, packed(1))]
pub struct UsbBus {
    pub next: *mut UsbBus,
    pub prev: *mut UsbBus,
    pub dirname: [c_char; PATH_MAX_PLUS_1],
    pub devices: *mut UsbDevice,
    pub location: u32,
    pub root_dev: *mut UsbDevice,
}

type UsbDevHandle = *mut c_void;

type FnUsbInit = unsafe extern "C" fn();
type FnUsbFindBusses = unsafe extern "C" fn() -> c_int;
type FnUsbFindDevices = unsafe extern "C" fn() -> c_int;
type FnUsbGetBusses = unsafe extern "C" fn() -> *mut UsbBus;
type FnUsbOpen = unsafe extern "C" fn(*mut UsbDevice) -> UsbDevHandle;
type FnUsbClose = unsafe extern "C" fn(UsbDevHandle) -> c_int;
type FnUsbSetConfiguration = unsafe extern "C" fn(UsbDevHandle, c_int) -> c_int;
type FnUsbClaimInterface = unsafe extern "C" fn(UsbDevHandle, c_int) -> c_int;
type FnUsbReleaseInterface = unsafe extern "C" fn(UsbDevHandle, c_int) -> c_int;
type FnUsbSetAltinterface = unsafe extern "C" fn(UsbDevHandle, c_int) -> c_int;
type FnUsbClearHalt = unsafe extern "C" fn(UsbDevHandle, c_uint) -> c_int;
type FnUsbBulkWrite =
    unsafe extern "C" fn(UsbDevHandle, c_int, *const c_char, c_int, c_int) -> c_int;
type FnUsbGetStringSimple = unsafe extern "C" fn(UsbDevHandle, c_int, *mut c_char, usize) -> c_int;
type FnUsbStrerror = unsafe extern "C" fn() -> *const c_char;

#[allow(dead_code)]
struct LibUsb0Api {
    _lib: Library,
    usb_init: FnUsbInit,
    usb_find_busses: FnUsbFindBusses,
    usb_find_devices: FnUsbFindDevices,
    usb_get_busses: FnUsbGetBusses,
    usb_open: FnUsbOpen,
    usb_close: FnUsbClose,
    usb_set_configuration: FnUsbSetConfiguration,
    usb_claim_interface: FnUsbClaimInterface,
    usb_release_interface: FnUsbReleaseInterface,
    usb_set_altinterface: FnUsbSetAltinterface,
    usb_clear_halt: FnUsbClearHalt,
    usb_bulk_write: FnUsbBulkWrite,
    usb_get_string_simple: FnUsbGetStringSimple,
    usb_strerror: FnUsbStrerror,
}

unsafe impl Send for LibUsb0Api {}
unsafe impl Sync for LibUsb0Api {}

static LIBUSB0: OnceLock<Result<LibUsb0Api, String>> = OnceLock::new();
static ENUM_MUTEX: Mutex<()> = Mutex::new(());

fn api() -> Result<&'static LibUsb0Api, String> {
    LIBUSB0
        .get_or_init(|| {
            let dll_path = find_libusb0_dll()
                .ok_or_else(|| "libusb0.dll not found (System32 or bundled libs/)".to_string())?;
            unsafe {
                let lib = Library::new(&dll_path)
                    .map_err(|e| format!("Failed loading {}: {e}", dll_path.display()))?;

                let usb_init: FnUsbInit = *lib.get(b"usb_init\0").map_err(|e| e.to_string())?;
                let usb_find_busses: FnUsbFindBusses =
                    *lib.get(b"usb_find_busses\0").map_err(|e| e.to_string())?;
                let usb_find_devices: FnUsbFindDevices =
                    *lib.get(b"usb_find_devices\0").map_err(|e| e.to_string())?;
                let usb_get_busses: FnUsbGetBusses =
                    *lib.get(b"usb_get_busses\0").map_err(|e| e.to_string())?;
                let usb_open: FnUsbOpen = *lib.get(b"usb_open\0").map_err(|e| e.to_string())?;
                let usb_close: FnUsbClose = *lib.get(b"usb_close\0").map_err(|e| e.to_string())?;
                let usb_set_configuration: FnUsbSetConfiguration = *lib
                    .get(b"usb_set_configuration\0")
                    .map_err(|e| e.to_string())?;
                let usb_claim_interface: FnUsbClaimInterface = *lib
                    .get(b"usb_claim_interface\0")
                    .map_err(|e| e.to_string())?;
                let usb_release_interface: FnUsbReleaseInterface = *lib
                    .get(b"usb_release_interface\0")
                    .map_err(|e| e.to_string())?;
                let usb_set_altinterface: FnUsbSetAltinterface = *lib
                    .get(b"usb_set_altinterface\0")
                    .map_err(|e| e.to_string())?;
                let usb_clear_halt: FnUsbClearHalt =
                    *lib.get(b"usb_clear_halt\0").map_err(|e| e.to_string())?;
                let usb_bulk_write: FnUsbBulkWrite =
                    *lib.get(b"usb_bulk_write\0").map_err(|e| e.to_string())?;
                let usb_get_string_simple: FnUsbGetStringSimple = *lib
                    .get(b"usb_get_string_simple\0")
                    .map_err(|e| e.to_string())?;
                let usb_strerror: FnUsbStrerror =
                    *lib.get(b"usb_strerror\0").map_err(|e| e.to_string())?;

                usb_init();

                Ok(LibUsb0Api {
                    _lib: lib,
                    usb_init,
                    usb_find_busses,
                    usb_find_devices,
                    usb_get_busses,
                    usb_open,
                    usb_close,
                    usb_set_configuration,
                    usb_claim_interface,
                    usb_release_interface,
                    usb_set_altinterface,
                    usb_clear_halt,
                    usb_bulk_write,
                    usb_get_string_simple,
                    usb_strerror,
                })
            }
        })
        .as_ref()
        .map_err(|e| e.clone())
}

#[derive(Debug, Clone)]
pub struct BulkDeviceDesc {
    pub filename: String,
    pub bus_location: u32,
    pub devnum: u8,
    pub usb_serial: String,
    pub composite_parent: String,
}

/// Map 1-based libusb0 device index (`libusb0-0001` -> 1) to USB composite parent InstanceId.
pub fn read_libusb0_enum_map() -> HashMap<u32, String> {
    let mut map = HashMap::new();
    unsafe {
        let subkey = to_wide_null(r"SYSTEM\CurrentControlSet\Services\libusb0\Enum");
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return map;
        }

        let count_name = to_wide_null("Count");
        let mut reg_type = REG_VALUE_TYPE(0);
        let mut count_val: u32 = 0;
        let mut count_sz: u32 = 4;
        let ok = RegQueryValueExW(
            hkey,
            PCWSTR(count_name.as_ptr()),
            None,
            Some(&mut reg_type),
            Some(&mut count_val as *mut u32 as *mut u8),
            Some(&mut count_sz),
        )
        .is_ok();

        if ok && reg_type == REG_DWORD {
            for idx in 0..count_val.min(64) {
                let val_name = to_wide_null(&idx.to_string());
                let mut vtype = REG_VALUE_TYPE(0);
                let mut buf = [0u16; 512];
                let mut byte_len = (buf.len() * 2) as u32;
                if RegQueryValueExW(
                    hkey,
                    PCWSTR(val_name.as_ptr()),
                    None,
                    Some(&mut vtype),
                    Some(buf.as_mut_ptr() as *mut u8),
                    Some(&mut byte_len),
                )
                .is_ok()
                    && vtype == REG_SZ
                {
                    let inst_id = wide_buf_to_string(&buf).trim().to_string();
                    let parent = get_usb_composite_parent(&inst_id);
                    map.insert(
                        idx + 1,
                        if parent.is_empty() {
                            inst_id.to_ascii_uppercase()
                        } else {
                            parent
                        },
                    );
                }
            }
        }
        let _ = RegCloseKey(hkey);
    }
    map
}

fn parse_libusb0_index(filename: &str) -> Option<u32> {
    let lower = filename.to_ascii_lowercase();
    let pos = lower.find("libusb0-")?;
    let digits: String = lower[pos + 8..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse::<u32>().ok()
}

/// Enumerate all connected libusb0 devices matching `vid:pid` with USB composite parent mapping.
pub fn enumerate_bulk_devices(vid: u16, pid: u16) -> Result<Vec<BulkDeviceDesc>, String> {
    let api = api()?;
    let _guard = ENUM_MUTEX.lock().unwrap();
    let enum_parents = read_libusb0_enum_map();
    let mut out = Vec::new();

    unsafe {
        (api.usb_find_busses)();
        (api.usb_find_devices)();
        let mut bus = (api.usb_get_busses)();
        while !bus.is_null() {
            let bus_loc = (*bus).location;
            let mut dev = (*bus).devices;
            while !dev.is_null() {
                let id_v = (*dev).descriptor.id_vendor;
                let id_p = (*dev).descriptor.id_product;
                if id_v == vid && id_p == pid {
                    let fname = CStr::from_ptr((*dev).filename.as_ptr())
                        .to_string_lossy()
                        .to_string();
                    let devnum = (*dev).devnum;
                    let i_serial = (*dev).descriptor.i_serial_number;

                    let mut usb_serial = String::new();
                    if i_serial > 0 {
                        let h = (api.usb_open)(dev);
                        if !h.is_null() {
                            let mut sbuf = [0i8; 256];
                            let n = (api.usb_get_string_simple)(
                                h,
                                i_serial as c_int,
                                sbuf.as_mut_ptr(),
                                sbuf.len(),
                            );
                            if n > 0 {
                                usb_serial = CStr::from_ptr(sbuf.as_ptr())
                                    .to_string_lossy()
                                    .trim()
                                    .to_string();
                            }
                            let _ = (api.usb_close)(h);
                        }
                    }

                    let parent = parse_libusb0_index(&fname)
                        .and_then(|idx| enum_parents.get(&idx).cloned())
                        .unwrap_or_default();

                    out.push(BulkDeviceDesc {
                        filename: fname,
                        bus_location: bus_loc,
                        devnum,
                        usb_serial,
                        composite_parent: parent,
                    });
                }
                dev = (*dev).next;
            }
            bus = (*bus).next;
        }
    }
    Ok(out)
}

pub struct LibUsb0Handle {
    handle: UsbDevHandle,
    claimed_iface: Option<i32>,
}

unsafe impl Send for LibUsb0Handle {}

impl LibUsb0Handle {
    /// Open a specific libusb0 device by its unique `filename` (e.g. `\\.\libusb0-0001--0x345f-0x9132`).
    /// Configures interface `iface` and clears endpoint halt WITHOUT ever calling `usb_reset`!
    pub fn open_by_filename(
        filename: &str,
        vid: u16,
        pid: u16,
        iface: i32,
        ep_out: i32,
    ) -> Result<Self, String> {
        let api = api()?;
        let _guard = ENUM_MUTEX.lock().unwrap();

        unsafe {
            (api.usb_find_busses)();
            (api.usb_find_devices)();
            let mut bus = (api.usb_get_busses)();
            let mut target: *mut UsbDevice = std::ptr::null_mut();

            'outer: while !bus.is_null() {
                let mut dev = (*bus).devices;
                while !dev.is_null() {
                    let id_v = (*dev).descriptor.id_vendor;
                    let id_p = (*dev).descriptor.id_product;
                    if id_v == vid && id_p == pid {
                        let fname = CStr::from_ptr((*dev).filename.as_ptr()).to_string_lossy();
                        if fname == filename {
                            target = dev;
                            break 'outer;
                        }
                    }
                    dev = (*dev).next;
                }
                bus = (*bus).next;
            }

            if target.is_null() {
                return Err(format!("libusb0 device not found: {filename}"));
            }

            let h = (api.usb_open)(target);
            if h.is_null() {
                return Err(format!("usb_open failed for {filename}"));
            }

            // NOTE: NEVER call usb_reset() on MS9132!
            let _ = (api.usb_set_configuration)(h, 1);
            let rc = (api.usb_claim_interface)(h, iface);
            if rc < 0 {
                let err = CStr::from_ptr((api.usb_strerror)())
                    .to_string_lossy()
                    .to_string();
                let _ = (api.usb_close)(h);
                return Err(format!("usb_claim_interface({iface}) failed ({rc}): {err}"));
            }
            let _ = (api.usb_clear_halt)(h, ep_out as c_uint);
            let _ = (api.usb_set_altinterface)(h, 0);

            Ok(Self {
                handle: h,
                claimed_iface: Some(iface),
            })
        }
    }

    pub fn bulk_write(&self, ep: i32, data: &[u8], timeout_ms: i32) -> Result<usize, String> {
        let api = api()?;
        unsafe {
            let n = (api.usb_bulk_write)(
                self.handle,
                ep,
                data.as_ptr() as *const c_char,
                data.len() as c_int,
                timeout_ms,
            );
            if n < 0 {
                let err = CStr::from_ptr((api.usb_strerror)())
                    .to_string_lossy()
                    .to_string();
                return Err(format!("usb_bulk_write err {n}: {err}"));
            }
            Ok(n as usize)
        }
    }
}

impl Drop for LibUsb0Handle {
    fn drop(&mut self) {
        if let Ok(api) = api() {
            unsafe {
                if let Some(iface) = self.claimed_iface.take() {
                    let _ = (api.usb_release_interface)(self.handle, iface);
                }
                if !self.handle.is_null() {
                    let _ = (api.usb_close)(self.handle);
                    self.handle = std::ptr::null_mut();
                }
            }
        }
    }
}
