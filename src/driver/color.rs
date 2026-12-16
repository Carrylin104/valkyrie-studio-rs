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

#[inline(always)]
fn pack_pair(a: &[u8], b: &[u8], dim: bool, scale: i32) -> [u8; 4] {
    let (mut r0, mut g0, mut b0) = (a[0] as i32, a[1] as i32, a[2] as i32);
    let (mut r1, mut g1, mut b1) = (b[0] as i32, b[1] as i32, b[2] as i32);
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

    [u, y0, v, y1]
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

    let dst = &mut out[8..8 + uyvy_len];
    if matches!(rotate, 90 | 270) && img.dimensions() == (target_h, target_w) && w % 2 == 0 && h > 0
    {
        // VK03: each pair of source rows becomes a column of UYVY pairs.
        // Fuse rotation and packing to avoid a full temporary RGB frame.
        let stride = h * 3;
        for (row, rows) in img.as_raw().chunks_exact(stride * 2).enumerate() {
            let (top, bottom) = rows.split_at(stride);
            let (left, right, col) = if rotate == 270 {
                (bottom, top, w / 2 - 1 - row)
            } else {
                (top, bottom, row)
            };
            for (x, (a, b)) in left.chunks_exact(3).zip(right.chunks_exact(3)).enumerate() {
                let y = if rotate == 270 { x } else { h - 1 - x };
                let d = y * w * 2 + col * 4;
                dst[d..d + 4].copy_from_slice(&pack_pair(a, b, dim, scale));
            }
        }
    } else {
        let rotated;
        let src = if matches!(rotate, 90 | 180 | 270) {
            rotated = rotate_pil_compatible(img, rotate);
            &rotated
        } else {
            img
        };
        let resized;
        let ready = if src.dimensions() == (target_w, target_h) {
            src
        } else {
            resized = imageops::resize(src, target_w, target_h, imageops::FilterType::Triangle);
            &resized
        };
        for (pair, d) in ready.as_raw().chunks_exact(6).zip(dst.chunks_exact_mut(4)) {
            d.copy_from_slice(&pack_pair(pair, &pair[3..], dim, scale));
        }
    }

    out[8 + uyvy_len..total_len].copy_from_slice(&FRAME_FOOTER);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::driver::protocol::{frame_header, frame_size};

    #[test]
    fn fused_rotation_matches_reference() {
        for (w, h) in [(2, 3), (8, 6), (360, 960)] {
            let img = RgbImage::from_fn(h, w, |x, y| {
                image::Rgb([x as u8, y as u8, (17 * x + 53 * y) as u8])
            });
            let hdr = frame_header(w, h, 0, 0);
            let (mut want, mut got) = (Vec::new(), Vec::new());
            for rotate in [90, 270] {
                let rotated = rotate_pil_compatible(&img, rotate);
                for brightness in [0.05, 0.38, 0.995, 1.0] {
                    encode_frame_into(&rotated, w, h, 0, brightness, &hdr, &mut want);
                    encode_frame_into(&img, w, h, rotate, brightness, &hdr, &mut got);
                    assert!(got == want, "rotation {rotate} at brightness {brightness}");
                }
            }
        }
    }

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
