//! Dual-screen MacroSilicon MS9132 panel driver with deterministic USB Composite Parent pairing.
//!
//! SAFETY RULE: NEVER call USB bus reset on MS9132.

use std::collections::HashSet;
use std::sync::Mutex;
use std::time::Instant;

use image::RgbImage;

use super::color::encode_frame_into;
use super::hid_io::{enumerate_hid_devices, HidCandidate, HidDevice};
use super::libusb0::{enumerate_bulk_devices, BulkDeviceDesc, LibUsb0Handle};
use super::protocol::{
    build_init_sequence, frame_header, frame_size, parse_sn_geometry, vic_for, COMMIT_CMD,
    COMMIT_EVERY, EP_OUT, INTERFACE_BULK, PID, PIXFMT_YUV422, POST_FRAME_SEQUENCE, VID,
};

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct PanelInfo {
    pub role: String, // "vk03" or "b360"
    pub display_name: String,
    pub width: u32,
    pub height: u32,
    pub vic: u8,
    pub flash_sn: String,
    pub usb_serial: String,
    pub hid_path: String,
    pub instance_token: String,
    pub composite_parent: String,
    pub bulk_filename: String,
    pub bulk_bus: u32,
    pub bulk_address: u8,
    pub default_rotation: i32,
    pub has_touch: bool,
}

struct HidRec {
    cand: HidCandidate,
    flash_sn: String,
    parent: String,
}

/// Discover all connected Valkyrie MS9132 panels and pair each HID (MI_00) with its Bulk (MI_03)
/// device using Windows USB Composite Parent Instance IDs (`cfgmgr32` + `libusb0\Enum`).
pub fn discover_panels(
    active: &[PanelInfo],
    swap_fallback: bool,
) -> Result<Vec<PanelInfo>, String> {
    let hid_cands = enumerate_hid_devices(VID, PID);
    // Leave the live panel alone when looking for a missing companion.
    let hid_cands: Vec<_> = hid_cands
        .into_iter()
        .filter(|h| {
            !active.iter().any(|p| {
                p.hid_path.eq_ignore_ascii_case(&h.path)
                    || (!p.composite_parent.is_empty()
                        && p.composite_parent.eq_ignore_ascii_case(&h.composite_parent))
            })
        })
        .collect();
    if hid_cands.is_empty() {
        return Ok(Vec::new());
    }
    let bulk_devs: Vec<_> = enumerate_bulk_devices(VID, PID)?
        .into_iter()
        .filter(|b| {
            !active.iter().any(|p| {
                p.bulk_filename == b.filename
                    || (!p.composite_parent.is_empty()
                        && p.composite_parent.eq_ignore_ascii_case(&b.composite_parent))
            })
        })
        .collect();
    if bulk_devs.is_empty() {
        return Ok(Vec::new());
    }

    let mut hid_records = Vec::with_capacity(hid_cands.len());
    for hc in hid_cands {
        let mut flash_sn = String::new();
        if let Ok(hdev) = HidDevice::open_path(&hc.path) {
            let (sn, _raw) = hdev.read_flash_sn(true);
            flash_sn = sn;
        }
        let parent = hc.composite_parent.clone();
        hid_records.push(HidRec {
            cand: hc,
            flash_sn,
            parent,
        });
    }

    let mut paired: Vec<(usize, usize)> = Vec::new();
    let mut used_hids = HashSet::new();
    let mut used_bulks = HashSet::new();

    // Pass 1: EXACT USB Composite Parent InstanceId match (100% deterministic!)
    for (hi, hrec) in hid_records.iter().enumerate() {
        if hrec.parent.is_empty() {
            continue;
        }
        let matches: Vec<usize> = bulk_devs
            .iter()
            .enumerate()
            .filter(|(bi, brec)| !used_bulks.contains(bi) && brec.composite_parent == hrec.parent)
            .map(|(bi, _)| bi)
            .collect();
        if matches.len() == 1 {
            let bi = matches[0];
            paired.push((hi, bi));
            used_hids.insert(hi);
            used_bulks.insert(bi);
        }
    }

    // Pass 2: Fallback order match for any remaining unpaired devices
    let rem_hids: Vec<usize> = (0..hid_records.len())
        .filter(|i| !used_hids.contains(i))
        .collect();
    let rem_bulks: Vec<usize> = (0..bulk_devs.len())
        .filter(|i| !used_bulks.contains(i))
        .collect();
    for (hi, bi) in rem_hids.into_iter().zip(rem_bulks.into_iter()) {
        paired.push((hi, bi));
    }

    // Sort deterministically by bulk devnum & parent
    paired.sort_by(|&(hi1, bi1), &(hi2, bi2)| {
        let b1 = &bulk_devs[bi1];
        let b2 = &bulk_devs[bi2];
        b1.devnum
            .cmp(&b2.devnum)
            .then_with(|| hid_records[hi1].parent.cmp(&hid_records[hi2].parent))
    });

    let mut results = Vec::new();
    let mut used_roles: HashSet<_> = active.iter().map(|p| p.role.clone()).collect();

    for (idx, (hi, bi)) in paired.into_iter().enumerate() {
        let hrec = &hid_records[hi];
        let brec: &BulkDeviceDesc = &bulk_devs[bi];
        let hc = &hrec.cand;

        let (role, w, h) = if let Some(geom) = parse_sn_geometry(&hrec.flash_sn) {
            geom
        } else {
            let assign_b360_first = !swap_fallback;
            let is_first = idx == 0;
            if (is_first && assign_b360_first) || (!is_first && !assign_b360_first) {
                if !used_roles.contains("b360") {
                    ("b360".to_string(), 320, 240)
                } else {
                    ("vk03".to_string(), 360, 960)
                }
            } else if !used_roles.contains("vk03") {
                ("vk03".to_string(), 360, 960)
            } else {
                ("b360".to_string(), 320, 240)
            }
        };

        let final_role = if !used_roles.contains(&role) {
            role
        } else {
            format!("{role}_{idx}")
        };
        used_roles.insert(final_role.clone());

        let vic = vic_for(w, h).unwrap_or(if (w, h) == (360, 960) { 160 } else { 148 });
        let is_vk03 = (w, h) == (360, 960) || final_role.starts_with("vk03");

        results.push(PanelInfo {
            role: final_role,
            display_name: if is_vk03 {
                "瓦尔基里 VK03 机箱触控屏".into()
            } else {
                "瓦尔基里 B360 水冷屏".into()
            },
            width: w,
            height: h,
            vic,
            flash_sn: hrec.flash_sn.clone(),
            usb_serial: if !hc.usb_serial.is_empty() {
                hc.usb_serial.clone()
            } else {
                brec.usb_serial.clone()
            },
            hid_path: hc.path.clone(),
            instance_token: hc.instance_token.clone(),
            composite_parent: if !hrec.parent.is_empty() {
                hrec.parent.clone()
            } else {
                brec.composite_parent.clone()
            },
            bulk_filename: brec.filename.clone(),
            bulk_bus: brec.bus_location,
            bulk_address: brec.devnum,
            default_rotation: if is_vk03 { 270 } else { 0 },
            has_touch: is_vk03,
        });
    }

    Ok(results)
}

struct PanelInner {
    hid: Option<HidDevice>,
    bulk: Option<LibUsb0Handle>,
    connected: bool,
    first_frame_done: bool,
    frame_index: u64,
    wire_buf: Vec<u8>,
    static_revision: Option<u64>,
}

/// Thread-safe controller for one MS9132 panel (VK03 360x960 or B360 320x240).
pub struct ValkyriePanel {
    pub info: PanelInfo,
    header: [u8; 8],
    frame_len: usize,
    inner: Mutex<PanelInner>,
}

impl ValkyriePanel {
    pub fn new(info: PanelInfo) -> Self {
        let header = frame_header(info.width, info.height, 0, 0);
        let frame_len = frame_size(info.width, info.height);
        Self {
            info,
            header,
            frame_len,
            inner: Mutex::new(PanelInner {
                hid: None,
                bulk: None,
                connected: false,
                first_frame_done: false,
                frame_index: 0,
                wire_buf: Vec::with_capacity(frame_len),
                static_revision: None,
            }),
        }
    }

    pub fn is_connected(&self) -> bool {
        self.inner.lock().unwrap().connected
    }

    pub fn connect(&self) -> Result<(), String> {
        let mut g = self.inner.lock().unwrap();
        if g.connected {
            return Ok(());
        }
        let hid = HidDevice::open_path(&self.info.hid_path)?;
        let seq = build_init_sequence(
            self.info.width,
            self.info.height,
            Some(self.info.vic),
            PIXFMT_YUV422,
        )?;
        for cmd in &seq {
            if hid.set_feature(&cmd.payload).is_ok() && cmd.need_read {
                let _ = hid.get_feature();
            }
        }

        let bulk = LibUsb0Handle::open_by_filename(
            &self.info.bulk_filename,
            VID,
            PID,
            INTERFACE_BULK,
            EP_OUT,
        )?;

        g.hid = Some(hid);
        g.bulk = Some(bulk);
        g.connected = true;
        g.first_frame_done = false;
        g.frame_index = 0;
        g.static_revision = None;
        Ok(())
    }

    pub fn push_image(
        &self,
        image: &RgbImage,
        rotate: i32,
        brightness: f32,
        timeout_ms: i32,
        static_revision: Option<u64>,
    ) -> Result<f64, String> {
        let t0 = Instant::now();
        let mut g = self.inner.lock().unwrap();
        if !g.connected {
            return Err(format!("[{}] Panel not connected", self.info.role));
        }

        // Each panel owns its last encoded wire buffer. Keep USB cadence unchanged.
        if static_revision.is_none() || g.static_revision != static_revision {
            encode_frame_into(
                image,
                self.info.width,
                self.info.height,
                rotate,
                brightness,
                &self.header,
                &mut g.wire_buf,
            );

            g.static_revision = static_revision;
        }
        let expected = self.frame_len;
        let written = {
            let bulk = g
                .bulk
                .as_ref()
                .ok_or_else(|| format!("[{}] Bulk handle missing", self.info.role))?;
            bulk.bulk_write(EP_OUT, &g.wire_buf, timeout_ms)?
        };
        if written != expected {
            return Err(format!(
                "[{}] Short USB write {written}/{expected}",
                self.info.role
            ));
        }

        if !g.first_frame_done {
            if let Some(hid) = g.hid.as_ref() {
                for cmd in POST_FRAME_SEQUENCE {
                    if hid.set_feature(&cmd.payload).is_ok() && cmd.need_read {
                        let _ = hid.get_feature();
                    }
                }
            }
            g.first_frame_done = true;
        } else if g.frame_index % COMMIT_EVERY == 0 {
            if let Some(hid) = g.hid.as_ref() {
                if hid.set_feature(&COMMIT_CMD).is_ok() {
                    let _ = hid.get_feature();
                }
            }
        }

        g.frame_index += 1;
        Ok(t0.elapsed().as_secs_f64())
    }

    pub fn close(&self) {
        let mut g = self.inner.lock().unwrap();
        g.connected = false;
        g.bulk = None;
        g.hid = None;
    }
}
