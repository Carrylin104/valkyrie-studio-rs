//! Multi-device Windows HID channel (`hid.dll` / `setupapi.dll` / `cfgmgr32.dll`)
//! for MacroSilicon MS9132 control interface (MI_00) and VK03 touchscreen (374A:A401).

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;

use windows::core::{GUID, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_Device_IDW, CM_Get_Parent, CM_Locate_DevNodeW, SetupDiDestroyDeviceInfoList,
    SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
    CM_LOCATE_DEVNODE_NORMAL, CR_SUCCESS, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
    SP_DEVICE_INTERFACE_DATA,
};
use windows::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetFeature, HidD_GetPreparsedData,
    HidD_GetProductString, HidD_GetSerialNumberString, HidD_SetFeature, HidP_GetCaps,
    HIDD_ATTRIBUTES, HIDP_CAPS, PHIDP_PREPARSED_DATA,
};
use windows::Win32::Foundation::{
    CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};

use super::protocol::{FLASH_SN_COMMANDS, WAKE_SEQUENCE};

/// GUID_DEVINTERFACE_HID = {4D1E55B2-F16F-11CF-88CB-001111000030}
const GUID_DEVINTERFACE_HID: GUID = GUID::from_values(
    0x4D1E55B2,
    0xF16F,
    0x11CF,
    [0x88, 0xCB, 0x00, 0x11, 0x11, 0x00, 0x00, 0x30],
);

pub fn to_wide_null(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub fn wide_buf_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// Enumerate all present Windows HID device interface paths.
pub fn iter_hid_paths() -> Vec<String> {
    let mut paths = Vec::new();
    unsafe {
        let info_set = match SetupDiGetClassDevsW(
            Some(&GUID_DEVINTERFACE_HID),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        ) {
            Ok(h) if !h.is_invalid() => h,
            _ => return paths,
        };

        let mut index = 0u32;
        loop {
            let mut did: SP_DEVICE_INTERFACE_DATA = zeroed();
            did.cbSize = size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
            if SetupDiEnumDeviceInterfaces(info_set, None, &GUID_DEVINTERFACE_HID, index, &mut did)
                .is_err()
            {
                break;
            }
            index += 1;

            let mut required = 0u32;
            let _ = SetupDiGetDeviceInterfaceDetailW(
                info_set,
                &did,
                None,
                0,
                Some(&mut required),
                None,
            );
            if required < 8 {
                continue;
            }

            let mut buf = vec![0u8; required as usize];
            // On 64-bit Windows SP_DEVICE_INTERFACE_DETAIL_DATA_W.cbSize is 8 bytes
            let cb_size: u32 = if size_of::<usize>() == 8 { 8 } else { 6 };
            buf[0..4].copy_from_slice(&cb_size.to_ne_bytes());

            let detail_ptr = buf.as_mut_ptr() as *mut _;
            if SetupDiGetDeviceInterfaceDetailW(
                info_set,
                &did,
                Some(detail_ptr),
                required,
                Some(&mut required),
                None,
            )
            .is_ok()
            {
                let u16_slice = std::slice::from_raw_parts(
                    buf.as_ptr().add(4) as *const u16,
                    (buf.len().saturating_sub(4)) / 2,
                );
                let path = wide_buf_to_string(u16_slice);
                if !path.is_empty() {
                    paths.push(path);
                }
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(info_set);
    }
    paths
}

/// Convert Windows interface path `\\?\hid#vid_...#inst#{guid}` -> `HID\VID_...\INST`.
pub fn device_path_to_instance_id(path: &str) -> String {
    let mut p = path;
    if let Some(rest) = p.strip_prefix(r"\\?\") {
        p = rest;
    }
    if let Some(idx) = p.find("#{") {
        p = &p[..idx];
    }
    p.replace('#', "\\").to_ascii_uppercase()
}

/// Extract middle USB composite instance segment (e.g. `9&3801043a&0`) from a device path.
pub fn extract_instance_token(path: &str) -> String {
    for seg in path.split('#') {
        let parts: Vec<&str> = seg.split('&').collect();
        if parts.len() >= 3
            && parts[0..3]
                .iter()
                .all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_hexdigit()))
        {
            return format!("{}&{}&{}", parts[0], parts[1], parts[2]).to_ascii_lowercase();
        }
    }
    String::new()
}

/// Walk up cfgmgr32 devnode parents until reaching the USB composite device
/// (`USB\VID_XXXX&PID_YYYY\...` without `&MI_`).
pub fn get_usb_composite_parent(instance_id: &str) -> String {
    unsafe {
        let wide = to_wide_null(instance_id);
        let mut devinst: u32 = 0;
        if CM_Locate_DevNodeW(
            &mut devinst,
            PCWSTR(wide.as_ptr()),
            CM_LOCATE_DEVNODE_NORMAL,
        ) != CR_SUCCESS
        {
            return String::new();
        }
        let mut cur = devinst;
        for _ in 0..6 {
            let mut parent: u32 = 0;
            if CM_Get_Parent(&mut parent, cur, 0) != CR_SUCCESS {
                break;
            }
            cur = parent;
            let mut buf = [0u16; 512];
            if CM_Get_Device_IDW(cur, &mut buf, 0) != CR_SUCCESS {
                break;
            }
            let pid_str = wide_buf_to_string(&buf).to_ascii_uppercase();
            if pid_str.starts_with("USB\\VID_") && !pid_str.contains("&MI_") {
                return pid_str;
            }
        }
    }
    String::new()
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct HidCandidate {
    pub path: String,
    pub vid: u16,
    pub pid: u16,
    pub usb_serial: String,
    pub product: String,
    pub feature_len: usize,
    pub input_len: usize,
    pub usage_page: u16,
    pub usage: u16,
    pub instance_token: String,
    pub composite_parent: String,
}

fn open_hid_handle(path: &str, access: u32) -> Option<HANDLE> {
    let wide = to_wide_null(path);
    unsafe {
        match CreateFileW(
            PCWSTR(wide.as_ptr()),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        ) {
            Ok(h) if h != INVALID_HANDLE_VALUE && !h.is_invalid() => Some(h),
            _ => None,
        }
    }
}

/// List all matching HID devices (supports multiple identical VID:PID screens).
pub fn enumerate_hid_devices(vid: u16, pid: u16) -> Vec<HidCandidate> {
    let mut results = Vec::new();
    for path in iter_hid_paths() {
        let handle = open_hid_handle(&path, GENERIC_READ.0 | GENERIC_WRITE.0)
            .or_else(|| open_hid_handle(&path, 0));
        let Some(handle) = handle else { continue };

        unsafe {
            let mut attrs: HIDD_ATTRIBUTES = zeroed();
            attrs.Size = size_of::<HIDD_ATTRIBUTES>() as u32;
            let ok_attr = HidD_GetAttributes(handle, &mut attrs).as_bool();
            if !ok_attr || attrs.VendorID != vid || attrs.ProductID != pid {
                let _ = CloseHandle(handle);
                continue;
            }

            let mut sbuf = [0u16; 256];
            let usb_serial = if HidD_GetSerialNumberString(
                handle,
                sbuf.as_mut_ptr() as *mut c_void,
                (sbuf.len() * 2) as u32,
            )
            .as_bool()
            {
                wide_buf_to_string(&sbuf).trim().to_string()
            } else {
                String::new()
            };

            let mut pbuf = [0u16; 256];
            let product = if HidD_GetProductString(
                handle,
                pbuf.as_mut_ptr() as *mut c_void,
                (pbuf.len() * 2) as u32,
            )
            .as_bool()
            {
                wide_buf_to_string(&pbuf).trim().to_string()
            } else {
                String::new()
            };

            let mut feature_len = 9usize;
            let mut input_len = 0usize;
            let mut usage_page = 0u16;
            let mut usage = 0u16;

            let mut preparsed = PHIDP_PREPARSED_DATA(0);
            if HidD_GetPreparsedData(handle, &mut preparsed).as_bool() && preparsed.0 != 0 {
                let mut caps: HIDP_CAPS = zeroed();
                if HidP_GetCaps(preparsed, &mut caps).is_ok() {
                    if caps.FeatureReportByteLength > 0 {
                        feature_len = caps.FeatureReportByteLength as usize;
                    }
                    input_len = caps.InputReportByteLength as usize;
                    usage_page = caps.UsagePage;
                    usage = caps.Usage;
                }
                let _ = HidD_FreePreparsedData(preparsed);
            }

            let _ = CloseHandle(handle);

            let inst_id = device_path_to_instance_id(&path);
            let composite_parent = get_usb_composite_parent(&inst_id);
            results.push(HidCandidate {
                instance_token: extract_instance_token(&path),
                path,
                vid: attrs.VendorID,
                pid: attrs.ProductID,
                usb_serial,
                product,
                feature_len,
                input_len,
                usage_page,
                usage,
                composite_parent,
            });
        }
    }
    results
}

/// Open handle to a specific MS9132 HID control interface (MI_00).
#[allow(dead_code)]
pub struct HidDevice {
    handle: HANDLE,
    pub path: String,
    pub feature_len: usize,
    pub usb_serial: String,
}

// HANDLE is an OS kernel handle safely moved between threads behind Mutex.
unsafe impl Send for HidDevice {}

impl HidDevice {
    pub fn open_path(path: &str) -> Result<Self, String> {
        let handle = open_hid_handle(path, GENERIC_READ.0 | GENERIC_WRITE.0)
            .ok_or_else(|| format!("CreateFileW failed for HID {path}"))?;

        let mut feature_len = 9usize;
        let mut usb_serial = String::new();
        unsafe {
            let mut sbuf = [0u16; 256];
            if HidD_GetSerialNumberString(
                handle,
                sbuf.as_mut_ptr() as *mut c_void,
                (sbuf.len() * 2) as u32,
            )
            .as_bool()
            {
                usb_serial = wide_buf_to_string(&sbuf).trim().to_string();
            }

            let mut preparsed = PHIDP_PREPARSED_DATA(0);
            if HidD_GetPreparsedData(handle, &mut preparsed).as_bool() && preparsed.0 != 0 {
                let mut caps: HIDP_CAPS = zeroed();
                if HidP_GetCaps(preparsed, &mut caps).is_ok() && caps.FeatureReportByteLength > 0 {
                    feature_len = caps.FeatureReportByteLength as usize;
                }
                let _ = HidD_FreePreparsedData(preparsed);
            }
        }

        Ok(Self {
            handle,
            path: path.to_string(),
            feature_len,
            usb_serial,
        })
    }

    pub fn set_feature(&self, payload8: &[u8; 8]) -> Result<(), String> {
        let size = self.feature_len.max(9);
        let mut buf = vec![0u8; size];
        buf[0] = 0x00; // Report ID 0
        buf[1..9].copy_from_slice(payload8);
        unsafe {
            if HidD_SetFeature(self.handle, buf.as_ptr() as *const c_void, size as u32).as_bool() {
                Ok(())
            } else {
                Err(format!(
                    "HidD_SetFeature {:02X} {:02X} {:02X} {:02X} failed",
                    payload8[0], payload8[1], payload8[2], payload8[3]
                ))
            }
        }
    }

    pub fn get_feature(&self) -> Result<Vec<u8>, String> {
        let size = self.feature_len.max(9);
        let mut buf = vec![0u8; size];
        unsafe {
            if HidD_GetFeature(self.handle, buf.as_mut_ptr() as *mut c_void, size as u32).as_bool()
            {
                Ok(buf)
            } else {
                Err("HidD_GetFeature failed".into())
            }
        }
    }

    /// Read 32-byte Valkyrie SN block from MS9132 SPI flash (`0x001FE0..0x001FFF`).
    pub fn read_flash_sn(&self, send_wake: bool) -> (String, [u8; 32]) {
        if send_wake {
            for cmd in WAKE_SEQUENCE {
                if self.set_feature(&cmd.payload).is_ok() && cmd.need_read {
                    let _ = self.get_feature();
                }
            }
        }

        let mut raw = [0u8; 32];
        for (i, fcmd) in FLASH_SN_COMMANDS.iter().enumerate() {
            if self.set_feature(fcmd).is_ok() {
                if let Ok(reply) = self.get_feature() {
                    if reply.len() >= 9 {
                        raw[i * 8..(i + 1) * 8].copy_from_slice(&reply[1..9]);
                    }
                }
            }
        }

        let ascii: String = raw
            .iter()
            .map(|&b| {
                if (32..127).contains(&b) {
                    b as char
                } else {
                    ' '
                }
            })
            .collect();
        let mut sn = String::new();
        for tok in ascii.split_whitespace() {
            if tok.len() >= 8 && (tok.to_ascii_uppercase().contains("MCVK") || tok.contains('*')) {
                sn = tok.to_string();
                break;
            }
        }
        if sn.is_empty() {
            sn = ascii.trim().to_string();
        }
        (sn, raw)
    }
}

impl Drop for HidDevice {
    fn drop(&mut self) {
        if !self.handle.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.handle);
            }
            self.handle = INVALID_HANDLE_VALUE;
        }
    }
}
