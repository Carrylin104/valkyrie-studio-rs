//! A single 1440x360 virtual strip. The B360 shows its last 480 units at 2/3 scale.
use super::canvas::Canvas;
use std::f32::consts::TAU;

fn noise(i: usize) -> f32 {
    let mut v = (i as u32).wrapping_mul(0x9e3779b9);
    v ^= v >> 16;
    v = v.wrapping_mul(0x7feb352d);
    v ^= v >> 15;
    (v & 0xffff) as f32 / 65535.
}
fn blended(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 4] {
    let f = |i: usize| ((1. - t) * a[i] as f32 + t * b[i] as f32) as u8;
    [f(0), f(1), f(2), 255]
}
fn sky(c: &mut Canvas, top: [u8; 3], bottom: [u8; 3]) {
    let height = c.height as f32;
    for (i, row) in c
        .pixmap
        .data_mut()
        .chunks_exact_mut(c.width as usize * 4)
        .enumerate()
    {
        let color = blended(top, bottom, i as f32 / height);
        for p in row.chunks_exact_mut(4) {
            p.copy_from_slice(&color);
        }
    }
}
fn glow(c: &mut Canvas, x: f32, y: f32, r: f32, tint: [u8; 3], alpha: u8) {
    for n in (1..=10).rev() {
        let k = n as f32 * 0.1;
        c.fill_circle(
            x,
            y,
            r * k,
            [tint[0], tint[1], tint[2], (alpha as f32 * (1. - k)) as u8],
        );
    }
}
pub fn render_canvas(role: &str, theme: &str, time: f32) -> Canvas {
    let (mut c, left, s) = if role == "vk03" {
        (Canvas::new(960, 360, [0; 3]), 0., 1.)
    } else {
        (Canvas::new(320, 240, [0; 3]), 960., 2. / 3.)
    };
    if theme == "orbit" {
        space(&mut c, left, s, time);
    } else {
        sea(&mut c, left, s, time);
    }
    c
}

fn space(c: &mut Canvas, left: f32, s: f32, t: f32) {
    sky(c, [9, 11, 37], [59, 37, 98]);
    let w = c.width as f32;
    for i in 0..16 {
        let a = noise(i) * TAU;
        let x = (noise(i + 70) * 1440. - left) * s;
        let y = (120. + 70. * (x * 0.005 + left * 0.005).cos() + a * 14.) * s;
        if x > -140. && x < w + 140. {
            glow(
                c,
                x,
                y,
                150. * s,
                if i % 2 == 0 {
                    [61, 122, 250]
                } else {
                    [208, 64, 192]
                },
                13,
            );
        }
    }
    for i in 0..480 {
        let x = (noise(i + 130) * 1440. - left) * s;
        if x < 0. || x > w {
            continue;
        }
        let y = noise(i + 722) * 350. * s;
        let phase = 12. * noise(2 * i + 321);
        let k = 0.66 + 0.32 * (t * 1.8 + phase).sin();
        let a = (250. * k) as u8;
        let r = 0.45 + 1.4 * noise(i + 44).powi(5);
        c.fill_circle(x, y, r, [215, 226, 255, a]);
        if i % 19 == 0 {
            c.stroke_line(x - 4., y, x + 4., y, 0.7, [190, 216, 255, a]);
            c.stroke_line(x, y - 4., x, y + 4., 0.7, [190, 216, 255, a]);
        }
    }
    // Orbital trails use the same time and geometry on both receivers.
    for (x, y, r, purple) in [
        (385., 142., 85., true),
        (1165., 163., 88., false),
        (811., 108., 22., false),
    ] {
        let x = (x - left) * s;
        let y = (y + 5. * (t * 0.4 + x * 0.003).sin()) * s;
        let r = r * s;
        if x < -r * 2. || x > w + r * 2. {
            continue;
        }
        let color = if purple {
            [255, 147, 132]
        } else {
            [78, 202, 255]
        };
        glow(c, x, y, 1.9 * r, color, 27);
        let ring = |c: &mut Canvas, back: bool| {
            if r < 24. {
                return;
            }
            for (ratio, width, alpha) in [(1.37, 0.12, 65), (1.52, 0.065, 180), (1.76, 0.025, 130)]
            {
                let pts: Vec<_> = (0..=72)
                    .map(|i| {
                        let a = (i as f32 / 72. + if back { 1. } else { 0. }) * TAU * 0.5;
                        let u = r * ratio * a.cos();
                        let v = r * ratio * 0.24 * a.sin();
                        (x + u * 0.966 + v * 0.259, y - u * 0.259 + v * 0.966)
                    })
                    .collect();
                c.stroke_polyline(&pts, r * width, [253, 205, 184, alpha]);
            }
        };
        ring(c, true);
        c.fill_circle(x, y, r, [color[0], color[1], color[2], 255]);
        for i in 0..28 {
            let k = i as f32 / 28.;
            let [a, b, d, _] = blended(color, [33, 21, 76], k.sqrt());
            c.fill_circle(
                x + r * k * 0.28,
                y + r * k * 0.63,
                r * (1. - k * 0.77),
                [a, b, d, 255],
            );
        }
        ring(c, false);
        if r > 24. {
            let angle = t * 0.53 + y;
            let (mx, my) = (x + r * 1.55 * angle.cos(), y + r * 1.15 * angle.sin());
            glow(c, mx, my, r * 0.3, [245, 182, 166], 28);
            c.fill_circle(mx, my, r * 0.075, [255, 240, 210, 250]);
        }
    }
    for k in 0..3 {
        let base = (t * (142. + k as f32 * 32.) + 550. * k as f32).rem_euclid(1810.) - 64.;
        let pos = |u: f32| {
            (
                (u - left) * s,
                (338. - 0.18 * u + 24. * (0.008 * u + k as f32 * 2.).sin()) * s,
            )
        };
        let (x, y) = pos(base);
        if x < -30. || x > w + 230. {
            continue;
        }
        for i in 0..38 {
            let f = 1. - i as f32 / 38.;
            let (a, b) = pos(base - 5. * i as f32);
            let (d, e) = pos(base - 5. * (i + 1) as f32);
            c.stroke_line(
                a,
                b,
                d,
                e,
                0.6 + 3. * f * s,
                [123, 235, 255, (f * f * 225.) as u8],
            );
        }
        glow(c, x, y, 25. * s, [100, 231, 255], 65);
        c.fill_circle(x, y, 3.5 * s, [255, 255, 240, 255]);
    }
    for j in 0..3 {
        let mut pts = vec![(0., 360. * s)];
        for i in 0..=80 {
            let x = i as f32 / 80. * w;
            let u = x / s + left;
            let y = 292.
                + j as f32 * 23.
                + (u * 0.018 + j as f32 * 3.).sin() * 21.
                + (u * 0.04).sin() * 8.
                + noise((u / 24.) as usize) * 7.;
            pts.push((x, y * s));
        }
        pts.push((w, 360. * s));
        c.fill_polygon(
            &pts,
            [[66, 47, 109, 230], [38, 30, 77, 255], [17, 17, 49, 255]][j],
        );
    }
}

fn sea(c: &mut Canvas, left: f32, s: f32, t: f32) {
    sky(c, [17, 163, 176], [4, 20, 48]);
    let w = c.width as f32;
    let h = 360. * s;
    for i in 0..31 {
        let u = i as f32 * 58. - 80.;
        let x = (u - left + 15. * (t * 0.35 + u / 22.).sin()) * s;
        let width = s * (3. + 32. * noise(i + 4));
        c.fill_polygon(
            &[
                (x, 0.),
                (x + width, 0.),
                (x - 114. * s + width * 1.5, h),
                (x - 130. * s, h),
            ],
            [164, 255, 248, 6 + (noise(i) * 18.) as u8],
        );
    }
    for j in 0..4 {
        let mut pts = vec![];
        for i in 0..=90 {
            let x = w * i as f32 / 90.;
            let y = (10.
                + j as f32 * 5.
                + 5. * (x / s * 0.035 + left * 0.035 + t * 1.5 + j as f32).sin()
                + 3. * (x / s * 0.1 + t).sin())
                * s;
            pts.push((x, y));
        }
        c.stroke_polyline(&pts, 3. * s, [148, 255, 241, 42]);
    }
    for i in 0..115 {
        let f = noise(i + 82);
        let x = (noise(i + 201) * 1440. - left + 5. * (t * 1.4 + i as f32).sin()) * s;
        if x < -4. || x > w + 4. {
            continue;
        }
        let y = (356. - (noise(i + 300) * 360. + t * (8. + 12. * f)).rem_euclid(360.)) * s;
        if f > 0.7 {
            c.stroke_circle(x, y, 3.7 * f * s, 0.9, [156, 251, 253, 115]);
            c.fill_circle(x + f, y - 1., 0.8, [242, 255, 255, 204]);
        } else {
            c.fill_circle(x, y, f + 0.5, [153, 229, 248, 136]);
        }
    }
    for j in 0..3 {
        let mut pts = vec![(0., h)];
        for i in 0..=60 {
            let x = w * i as f32 / 60.;
            let u = x / s + left;
            let y = 275.
                + j as f32 * 32.
                + 27. * (u * 0.012 + 2. * j as f32).cos()
                + 8. * (u * 0.041).sin();
            pts.push((x, y * s));
        }
        pts.push((w, h));
        c.fill_polygon(
            &pts,
            [[7, 62, 91, 146], [6, 46, 77, 228], [2, 27, 51, 255]][j],
        );
    }
    for i in 0..53 {
        let root = (noise(625 + i) * 1440. - left) * s;
        if root < -40. || root > w + 40. {
            continue;
        }
        let height = (26. + 104. * noise(84 + i).powi(2)) * s;
        let col = if i % 3 == 0 {
            [11, 112, 123, 198]
        } else {
            [4, 60, 81, 227]
        };
        for j in 0..3 {
            let path = |k: f32| {
                (
                    root + (15. * (j as f32 - 1.) * k
                        + 9. * k * (k * 5. + t * 0.8 + i as f32).sin())
                        * s,
                    h - height * k * (1. - (j as f32 - 1.).abs() * 0.25),
                )
            };
            let mut pts: Vec<_> = (0..=12).map(|n| path(n as f32 / 12.)).collect();
            for n in (0..=12).rev() {
                let k = n as f32 / 12.;
                let (x, y) = path(k);
                pts.push((x + (1. - k) * 9. * s, y));
            }
            c.fill_polygon(&pts, col);
        }
    }

    for i in 0..24 {
        let near = i < 5;
        let speed = if near { 85. } else { 29. + noise(i + 5) * 21. };
        let dir = if near || i % 3 != 0 { 1. } else { -1. };
        let u = (t * speed * dir + noise(i + 50) * 1680.).rem_euclid(1680.) - 120.;
        let x = (u - left) * s;
        if x < -100. || x > w + 100. {
            continue;
        }
        let y = if near {
            132. + i as f32 * 19. + 34. * (u * 0.009 + i as f32).sin()
        } else {
            58. + noise(i) * 200. + 10. * (t + u * 0.004).cos()
        };
        let scale = if near {
            0.68 + noise(i + 95) * 0.63
        } else {
            0.23 + noise(i + 95) * 0.25
        };
        fish(
            c,
            x,
            y * s,
            s * scale,
            dir,
            t * 5.3 + i as f32,
            if near { (i % 3) + 1 } else { 0 },
        );
    }
}

fn fish(c: &mut Canvas, x: f32, y: f32, z: f32, dir: f32, phase: f32, palette: usize) {
    let p = |a: f32, b: f32| (x + a * z * dir, y + b * z);
    let (base, fin) = match palette {
        1 => ([255, 160, 75, 255], [248, 85, 70, 255]),
        2 => ([72, 215, 226, 255], [8, 129, 177, 255]),
        3 => ([255, 205, 102, 255], [239, 124, 49, 255]),
        _ => ([9, 65, 93, 180], [9, 72, 98, 170]),
    };
    let wave = phase.sin() * 5.;
    let u = -50. + 6. * phase.cos();
    c.fill_polygon(
        &[
            p(-22., 0.),
            p(u, -17. + wave),
            p(u + 5., wave),
            p(u, 17. + wave),
        ],
        fin,
    );
    c.fill_polygon(&[p(-24., -7.), p(-9., -21.), p(3., -20.), p(13., -9.)], fin);
    c.fill_polygon(
        &[
            p(-26., -3.),
            p(-10., -11.),
            p(0., 0.),
            p(-10., 11.),
            p(-26., 3.),
        ],
        base,
    );
    c.fill_ellipse(x, y, 26. * z, 14. * z, base);
    if palette == 0 {
        return;
    }
    c.fill_polygon(
        &[
            p(-20., 5.),
            p(22., 5.),
            p(11., 12.),
            p(-4., 14.),
            p(-16., 10.),
        ],
        [255, 244, 208, 159],
    );
    for a in [-12., 0.] {
        let (px, py) = p(a, -1.);
        c.stroke_line(
            px - 2. * z * dir,
            py - 10. * z,
            px + z * dir,
            py + 11. * z,
            4.5 * z,
            [255, 251, 224, 202],
        );
    }
    c.fill_polygon(
        &[p(3., 1.), p(-10., 3.), p(-14., 9. + wave * 0.6), p(-4., 8.)],
        fin,
    );
    let (ex, ey) = p(15., -3.);
    c.fill_circle(ex, ey, 4. * z, [252, 253, 234, 255]);
    c.fill_circle(ex + z * dir, ey, 2.6 * z, [5, 23, 45, 255]);
    c.fill_circle(ex + z * dir, ey - z, 0.85 * z, [255; 4]);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moving_frames() {
        for theme in ["ocean", "orbit"] {
            for role in ["vk03", "b360"] {
                let a = render_canvas(role, theme, 1.).to_rgb();
                let b = render_canvas(role, theme, 2.).to_rgb();
                assert_eq!(a.dimensions(), super::super::layout::dimensions(role));
                assert!(a != b);
            }
        }
    }
}
