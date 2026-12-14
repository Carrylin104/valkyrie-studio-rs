//! MacroSilicon MS9132 USB display protocol definitions for Valkyrie VK03 & B360 screens.
//!
//! Verified against local Myth.Cool MSDisplayAddon logs and real hardware probes:
//! - B360 AIO Pump LCD: 320x240 @ 60 Hz, VIC = 148 (0x94), header `FF 00 00 00 00 14 00 F0`
//! - VK03 Case Screen:  360x960 @ 60 Hz, VIC = 160 (0xA0), header `FF 00 00 00 00 16 83 C0`

pub const VID: u16 = 0x345F;
pub const PID: u16 = 0x9132;
#[allow(dead_code)]
pub const INTERFACE_HID: i32 = 0; // MI_00: HID Feature reports (EP0)
pub const INTERFACE_BULK: i32 = 3; // MI_03: Bulk OUT pixel stream (libusb0.sys)
pub const EP_OUT: i32 = 0x04;

/// VK03 Capacitive Touchscreen HID (VID_374A&PID_A401)
pub const TOUCH_VID: u16 = 0x374A;
pub const TOUCH_PID: u16 = 0xA401;

pub const FRAME_HEADER_LEN: usize = 8;
pub const FRAME_FOOTER_LEN: usize = 8;
pub const FRAME_FOOTER: [u8; 8] = [0xFF, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];

/// Periodic HID keepalive/commit cadence
pub const COMMIT_EVERY: u64 = 30;

/// Pixel format byte in A6 01 command (UYVY 4:2:2, 2 bytes/pixel)
pub const PIXFMT_YUV422: u8 = 0x22;

#[derive(Debug, Clone, Copy)]
pub struct HidCmd {
    pub payload: [u8; 8],
    pub need_read: bool,
}

pub const fn pack_cmd(bytes: &[u8]) -> [u8; 8] {
    let mut out = [0u8; 8];
    let mut i = 0;
    while i < bytes.len() && i < 8 {
        out[i] = bytes[i];
        i += 1;
    }
    out
}

pub const fn vic_for(width: u32, height: u32) -> Option<u8> {
    match (width, height) {
        (480, 480) => Some(143),
        (240, 320) => Some(147),
        (320, 240) => Some(148),
        (240, 240) => Some(156),
        (480, 272) => Some(159),
        (360, 960) => Some(160),
        _ => None,
    }
}

/// Build 8-byte MS912x/MS9132 frame update header.
///
/// Layout: `FF 00` + BE24(`12-bit x | 12-bit y`) + BE24(`12-bit width | 12-bit height`).
/// - 320x240 -> `FF 00 00 00 00 14 00 F0`
/// - 360x960 -> `FF 00 00 00 00 16 83 C0`
pub const fn frame_header(width: u32, height: u32, x: u32, y: u32) -> [u8; 8] {
    let pos = ((x & 0xFFF) << 12) | (y & 0xFFF);
    let dim = ((width & 0xFFF) << 12) | (height & 0xFFF);
    [
        0xFF,
        0x00,
        ((pos >> 16) & 0xFF) as u8,
        ((pos >> 8) & 0xFF) as u8,
        (pos & 0xFF) as u8,
        ((dim >> 16) & 0xFF) as u8,
        ((dim >> 8) & 0xFF) as u8,
        (dim & 0xFF) as u8,
    ]
}

/// Total bulk transfer bytes per frame (UYVY 2 Bpp + 8B header + 8B footer).
pub const fn frame_size(width: u32, height: u32) -> usize {
    FRAME_HEADER_LEN + (width as usize) * (height as usize) * 2 + FRAME_FOOTER_LEN
}

/// Early wake commands needed before reading SPI flash reliably.
pub const WAKE_SEQUENCE: [HidCmd; 9] = [
    HidCmd {
        payload: pack_cmd(&[0xA6, 0x03, 0x03]),
        need_read: false,
    },
    HidCmd {
        payload: pack_cmd(&[0xB5, 0xC5, 0x58]),
        need_read: true,
    },
    HidCmd {
        payload: pack_cmd(&[0xB6, 0xDE, 0xEE, 0x01]),
        need_read: false,
    },
    HidCmd {
        payload: pack_cmd(&[0xA6, 0x07, 0x01, 0x02]),
        need_read: false,
    },
    HidCmd {
        payload: pack_cmd(&[0xB5, 0xC4, 0x54]),
        need_read: true,
    },
    HidCmd {
        payload: pack_cmd(&[0xA6, 0x05, 0x00]),
        need_read: false,
    },
    HidCmd {
        payload: pack_cmd(&[0xB5, 0xC5, 0x55]),
        need_read: true,
    },
    HidCmd {
        payload: pack_cmd(&[0xB5, 0xF0, 0x04]),
        need_read: true,
    },
    HidCmd {
        payload: pack_cmd(&[0xB6, 0xF0, 0x04, 0x6D]),
        need_read: false,
    },
];

/// SPI Flash SN read commands (4 x 8-byte blocks at 0x001FE0..0x001FFF).
pub const FLASH_SN_COMMANDS: [[u8; 8]; 4] = [
    pack_cmd(&[0xF5, 0x00, 0x1F, 0xE0]),
    pack_cmd(&[0xF5, 0x00, 0x1F, 0xE8]),
    pack_cmd(&[0xF5, 0x00, 0x1F, 0xF0]),
    pack_cmd(&[0xF5, 0x00, 0x1F, 0xF8]),
];

/// Must be issued right after the first bulk frame to release mem freeze.
pub const POST_FRAME_SEQUENCE: [HidCmd; 4] = [
    HidCmd {
        payload: pack_cmd(&[0xB5, 0xF5, 0x07]),
        need_read: true,
    },
    HidCmd {
        payload: pack_cmd(&[0xB6, 0xF5, 0x07, 0x00]),
        need_read: false,
    },
    HidCmd {
        payload: pack_cmd(&[0xA6, 0x05, 0x01, 0x00]),
        need_read: false,
    },
    HidCmd {
        payload: pack_cmd(&[0xB5, 0xC5, 0x55]),
        need_read: true,
    },
];

pub const COMMIT_CMD: [u8; 8] = pack_cmd(&[0xB5, 0x00, 0x32]);

/// Extract `(role, width, height)` from Valkyrie Flash SN string.
///
/// Hardware format examples with synthetic serial numbers:
/// - `MCVKC030360*0960S000000001` -> `("vk03", 360, 960)`
/// - `MCVKA080320*0240S000000002` -> `("b360", 320, 240)`
pub fn parse_sn_geometry(sn: &str) -> Option<(String, u32, u32)> {
    let bytes = sn.as_bytes();
    let star_pos = bytes.iter().position(|&b| b == b'*')?;

    // Collect 3..=4 digits immediately before '*'
    let mut left_start = star_pos;
    while left_start > 0 && bytes[left_start - 1].is_ascii_digit() && (star_pos - left_start) < 4 {
        left_start -= 1;
    }
    let left_len = star_pos - left_start;
    if left_len < 3 {
        return None;
    }
    let w: u32 = sn[left_start..star_pos].parse().ok()?;

    // Collect 3..=4 digits immediately after '*'
    let mut right_end = star_pos + 1;
    while right_end < bytes.len()
        && bytes[right_end].is_ascii_digit()
        && (right_end - (star_pos + 1)) < 4
    {
        right_end += 1;
    }
    let right_len = right_end - (star_pos + 1);
    if right_len < 3 {
        return None;
    }
    let h: u32 = sn[(star_pos + 1)..right_end].parse().ok()?;

    let upper = sn.to_ascii_uppercase();
    let role = if upper.contains("VKC03") || (w, h) == (360, 960) {
        "vk03".to_string()
    } else if (w, h) == (320, 240) {
        "b360".to_string()
    } else {
        format!("screen_{w}x{h}")
    };
    Some((role, w, h))
}

/// Build full 77-command cold-start HID feature-report sequence for MS9132.
pub fn build_init_sequence(
    width: u32,
    height: u32,
    vic: Option<u8>,
    mode: u8,
) -> Result<Vec<HidCmd>, String> {
    let vic = vic
        .or_else(|| vic_for(width, height))
        .ok_or_else(|| format!("Unsupported resolution {width}x{height}"))?;

    let mut seq = Vec::with_capacity(80);
    seq.extend_from_slice(&WAKE_SEQUENCE);

    let mut push = |need_read: bool, heads: &[u8]| {
        seq.push(HidCmd {
            payload: pack_cmd(heads),
            need_read,
        });
    };

    for fcmd in FLASH_SN_COMMANDS {
        push(true, &fcmd);
    }
    push(true, &[0xB5, 0xC4, 0x24]);
    push(true, &[0xB5, 0xC6, 0x50]);
    push(true, &[0xB5, 0xC3, 0x0F]);
    push(true, &[0xB5, 0xFF, 0x00]);
    push(true, &[0xB5, 0xF0, 0x00]);
    push(true, &[0xB5, 0x00, 0x31]);
    push(true, &[0xB5, 0x00, 0x30]);
    push(true, &[0xB5, 0x00, 0x32]);
    push(true, &[0xB5, 0x00, 0x32]);

    // Gamma ramp (0x00..=0x7C step 4 -> 32 commands)
    let mut val = 0x00u8;
    while val <= 0x7C {
        push(true, &[0xB5, 0xC0, val]);
        val += 0x04;
    }
    for fcmd in FLASH_SN_COMMANDS {
        push(true, &fcmd);
    }
    push(true, &[0xB5, 0x00, 0x32]);

    // Geometry & VIC selection
    push(false, &[0xA6, 0x05, 0x00]);
    push(true, &[0xB5, 0xC5, 0x55]);
    push(true, &[0xB5, 0xF5, 0x07]);
    push(false, &[0xB6, 0xF5, 0x07, 0x02]); // mem freeze ON
    push(false, &[0xA6, 0x04, 0x00]);
    push(true, &[0xB5, 0xC5, 0x55]);
    push(true, &[0xB5, 0x00, 0x32]);
    push(false, &[0xA6, 0x03, 0x03]);
    push(true, &[0xB5, 0xC5, 0x58]);

    // A6 01: input geometry + pixel format
    push(
        false,
        &[
            0xA6,
            0x01,
            ((width >> 8) & 0xFF) as u8,
            (width & 0xFF) as u8,
            ((height >> 8) & 0xFF) as u8,
            (height & 0xFF) as u8,
            mode,
            0x00,
        ],
    );
    push(true, &[0xB5, 0xC5, 0x55]);

    // A6 02: output VIC + geometry
    push(
        true,
        &[
            0xA6,
            0x02,
            vic,
            0x00,
            ((width >> 8) & 0xFF) as u8,
            (width & 0xFF) as u8,
            ((height >> 8) & 0xFF) as u8,
            (height & 0xFF) as u8,
        ],
    );
    push(true, &[0xB5, 0xC5, 0x57]);

    // Enable video output
    push(false, &[0xA6, 0x04, 0x01, 0x00]);
    push(true, &[0xB5, 0xC5, 0x55]);
    push(false, &[0xB6, 0xF2, 0x4E, 0x00]);
    push(true, &[0xB5, 0x00, 0x32]);
    push(true, &[0xB5, 0xF2, 0x42, 0x00]);

    Ok(seq)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_headers_and_sizes() {
        assert_eq!(
            frame_header(320, 240, 0, 0),
            [0xFF, 0x00, 0x00, 0x00, 0x00, 0x14, 0x00, 0xF0]
        );
        assert_eq!(
            frame_header(360, 960, 0, 0),
            [0xFF, 0x00, 0x00, 0x00, 0x00, 0x16, 0x83, 0xC0]
        );
        assert_eq!(frame_size(320, 240), 153_616);
        assert_eq!(frame_size(360, 960), 691_216);
    }

    #[test]
    fn verify_sn_parsing() {
        assert_eq!(
            parse_sn_geometry("MCVKC030360*0960S000000001"),
            Some(("vk03".into(), 360, 960))
        );
        assert_eq!(
            parse_sn_geometry("MCVKA080320*0240S000000002"),
            Some(("b360".into(), 320, 240))
        );
    }

    #[test]
    fn verify_init_sequence_len() {
        let vk = build_init_sequence(360, 960, None, PIXFMT_YUV422).unwrap();
        let b = build_init_sequence(320, 240, None, PIXFMT_YUV422).unwrap();
        assert_eq!(vk.len(), 77);
        assert_eq!(b.len(), 77);
    }
}
