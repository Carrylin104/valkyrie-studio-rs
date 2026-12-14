//! Ultra-fast fixed-point BT.601 studio-swing RGB -> UYVY (YUV 4:2:2) encoder
//! with zero-allocation frame packing, rotation, and nighttime brightness dimming.

use image::{imageops, RgbImage};

use super::protocol::{FRAME_FOOTER, FRAME_HEADER_LEN};

/// Rotate an `RgbImage` counter-clockwise to match PIL's `ROTATE_90` / `ROTATE_180` / `ROTATE_270`:
/// - `rotate == 90`:  90 deg CCW (`imageops::rotate270`)
/// - `rotate == 180`: 180 deg    (`imageops::rotate180`)
/// - `rotate == 270`: 270 deg CCW == 90 deg CW (`imageops::rotate90`)
pub fn rotate_pil_compatible(img: &RgbImage, rotate: i32) -> RgbImage {
    match rotate {
        90 => imageops::rotate270(img),
        180 => imageops::rotate180(img),
        270 => imageops::rotate90(img),
        _ => img.clone(),
    }
}

/// Encode `rgb` into a complete MS9132 wire frame `[8B header | UYVY | 8B footer]` in `out`.
///
/// Reuses `out` buffer to avoid per-frame heap allocations.
pub fn encode_frame_into(
    img: &RgbImage,
    target_w: u32,
    target_h: u32,
    rotate: i32,
    brightness: f32,
    header: &[u8; 8],
    out: &mut Vec<u8>,
) {
    let rotated;
    let src_ref: &RgbImage = if rotate == 90 || rotate == 180 || rotate == 270 {
        rotated = rotate_pil_compatible(img, rotate);
        &rotated
    } else {
        img
    };

    let resized;
    let ready: &RgbImage = if src_ref.width() == target_w && src_ref.height() == target_h {
        src_ref
    } else {
        resized = imageops::resize(src_ref, target_w, target_h, imageops::FilterType::Triangle);
        &resized
    };

    let w = target_w as usize;
    let h = target_h as usize;
    debug_assert_eq!(w % 2, 0, "UYVY width must be even");

    let uyvy_len = w * h * 2;
    let total_len = FRAME_HEADER_LEN + uyvy_len + FRAME_FOOTER.len();
    out.resize(total_len, 0);
    out[0..8].copy_from_slice(header);

    let br = brightness.clamp(0.05, 1.0);
    let dim = br < 0.995;
    let scale = (br * 256.0) as i32;

    let raw = ready.as_raw();
    let dst = &mut out[8..8 + uyvy_len];

    // Process 2 RGB pixels (6 bytes) -> 1 UYVY macropixel (4 bytes)
    let pairs = (w * h) / 2;
    for i in 0..pairs {
        let s = i * 6;
        let d = i * 4;

        let mut r0 = raw[s] as i32;
        let mut g0 = raw[s + 1] as i32;
        let mut b0 = raw[s + 2] as i32;
        let mut r1 = raw[s + 3] as i32;
        let mut g1 = raw[s + 4] as i32;
        let mut b1 = raw[s + 5] as i32;

        if dim {
            r0 = (r0 * scale) >> 8;
            g0 = (g0 * scale) >> 8;
            b0 = (b0 * scale) >> 8;
            r1 = (r1 * scale) >> 8;
            g1 = (g1 * scale) >> 8;
            b1 = (b1 * scale) >> 8;
        }

        let y0 = (((66 * r0 + 129 * g0 + 25 * b0 + 128) >> 8) + 16).clamp(0, 255) as u8;
        let y1 = (((66 * r1 + 129 * g1 + 25 * b1 + 128) >> 8) + 16).clamp(0, 255) as u8;

        let ra = (r0 + r1) >> 1;
        let ga = (g0 + g1) >> 1;
        let ba = (b0 + b1) >> 1;

        let u = (((-38 * ra - 74 * ga + 112 * ba + 128) >> 8) + 128).clamp(0, 255) as u8;
        let v = (((112 * ra - 94 * ga - 18 * ba + 128) >> 8) + 128).clamp(0, 255) as u8;

        dst[d] = u;
        dst[d + 1] = y0;
        dst[d + 2] = v;
        dst[d + 3] = y1;
    }

    out[8 + uyvy_len..total_len].copy_from_slice(&FRAME_FOOTER);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::driver::protocol::{frame_header, frame_size};

    #[test]
    fn uyvy_encoding_size_and_speed() {
        let img = RgbImage::from_pixel(960, 360, image::Rgb([32, 180, 240]));
        let hdr = frame_header(360, 960, 0, 0);
        let mut buf = Vec::new();
        let t0 = std::time::Instant::now();
        encode_frame_into(&img, 360, 960, 270, 1.0, &hdr, &mut buf);
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(buf.len(), frame_size(360, 960));
        assert_eq!(&buf[0..8], &hdr);
        assert_eq!(&buf[buf.len() - 8..], &FRAME_FOOTER);
        assert!(
            elapsed_ms < 50.0,
            "UYVY encode unexpectedly slow: {elapsed_ms:.2}ms"
        );
    }
}
