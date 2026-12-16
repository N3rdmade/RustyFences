// Separable Lanczos-2 on premultiplied BGRA. Calculate coefficients once per
// axis, and cache only the final bitmap in the fence's icon cache.
fn weights(src: usize, dst: usize) -> Vec<Vec<(usize, f32)>> {
    let ratio = src as f32 / dst as f32;
    let width = ratio.max(1.);
    (0..dst)
        .map(|i| {
            let center = (i as f32 + 0.5) * ratio - 0.5;
            let a = (center - 2. * width).ceil().max(0.) as usize;
            let b = ((center + 2. * width).floor() as usize).min(src - 1);
            let mut sum = 0.;
            let mut taps = Vec::with_capacity(b - a + 1);
            for j in a..=b {
                let x = (j as f32 - center) * std::f32::consts::PI / width;
                let k = if x.abs() < 0.00001 {
                    1.
                } else {
                    x.sin() * (x * 0.5).sin() * 2. / (x * x)
                };
                sum += k;
                taps.push((j, k));
            }
            for (_, v) in &mut taps {
                *v /= sum
            }
            taps
        })
        .collect()
}
pub fn resize(mut data: Vec<u32>, w: usize, h: usize, n: usize) -> Vec<u32> {
    // Some providers return straight alpha. Do not let hidden RGB bleed into edges.
    let straight = data.iter().any(|&c| {
        let a = c >> 24;
        a != 0 && [0, 8, 16].iter().any(|s| ((c >> s) & 255) > a + 1)
    });
    for c in &mut data {
        let a = *c >> 24;
        if a == 0 {
            *c = 0
        } else if straight && a != 255 {
            let ch = |s: u32| (((*c >> s) & 255) * a + 127) / 255;
            *c = (a << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0);
        }
    }
    scale_frame(&data, w, h, n, n)
}
pub fn scale_frame(data: &[u32], w: usize, h: usize, n: usize, m: usize) -> Vec<u32> {
    if (w, h) == (n, m) {
        return data.to_vec();
    }
    let xs = weights(w, n);
    let ys = weights(h, m);
    let mut tmp = vec![[0f32; 4]; n * h];
    for y in 0..h {
        for (x, taps) in xs.iter().enumerate() {
            let out = &mut tmp[y * n + x];
            for &(i, k) in taps {
                let color = data[y * w + i].to_le_bytes();
                for c in 0..4 {
                    out[c] += color[c] as f32 * k
                }
            }
        }
    }
    let mut output = Vec::with_capacity(n * m);
    for taps in &ys {
        for x in 0..n {
            let mut out = [0f32; 4];
            for &(i, k) in taps {
                let p = tmp[i * n + x];
                for c in 0..4 {
                    out[c] += p[c] * k
                }
            }
            let a = out[3].round().clamp(0., 255.) as u8;
            let ch = |i: usize| (out[i].round() as u8).min(a);
            output.push(u32::from_le_bytes([ch(0), ch(1), ch(2), a]))
        }
    }
    output
}
pub fn composite(src: u32, dst: u32) -> u32 {
    let inv = 255 - (src >> 24);
    if inv == 255 {
        return dst;
    }
    if inv == 0 {
        return src;
    }
    let ch = |s: u32| (((src >> s) & 255) + (((dst >> s) & 255) * inv + 127) / 255).min(255);
    (ch(24) << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_native_pixels() {
        let data = vec![0xff285152, 0x80800000, 0, 0xffffffff];
        assert_eq!(resize(data.clone(), 2, 2, 2), data);
    }
    #[test]
    fn circular_edge() {
        let img = (0..256 * 256)
            .map(|i: i32| {
                let x = i % 256 - 128;
                let y = i / 256 - 128;
                if x * x + y * y < 120 * 120 {
                    0xffffffff
                } else {
                    0x0000ff00
                }
            })
            .collect();
        let out = resize(img, 256, 256, 64);
        assert_eq!(out[0], 0);
        assert_eq!(out[32 * 64 + 32], 0xffffffff);
        assert!(
            out.iter()
                .filter(|&&c| c >> 24 > 0 && c >> 24 < 255)
                .count()
                > 100
        );
        for c in out {
            assert_eq!(c, (c >> 24) * 0x01010101)
        }
    }
    #[test]
    fn no_halo() {
        assert_eq!(composite(0x80800000, 0xff0000ff), 0xff80007f);
        assert_eq!(composite(0, 0x41332211), 0x41332211);
        assert_eq!(resize(vec![0x80ff0000; 16], 4, 4, 8), vec![0x80800000; 64]);
    }
    #[test]
    fn high_frequency() {
        let data = (0..256 * 256)
            .map(|i| {
                if (i % 256 + i / 256) % 2 == 0 {
                    0xffffffff
                } else {
                    0xff000000
                }
            })
            .collect();
        let out = resize(data, 256, 256, 64);
        assert!(out.iter().all(|x| (120..=135).contains(&(x & 255))));
    }
}

#[test]
fn translucent_frame() {
    let src = vec![0x80402010; 420 * 336];
    let thumb = scale_frame(&src, 420, 336, 215, 172);
    assert_eq!(thumb, vec![0x80402010; 215 * 172]);
}

// Apply coverage after text, icons and the side-bar rotation. Only sample
// pixels crossed by the arc. All four channels are premultiplied.
pub fn corners(pixels: &mut [u32], width: i32, height: i32, radius: i32) {
    let r = radius.min(width / 2).min(height / 2);
    for y in 0..r {
        for x in 0..r {
            let u = r - x;
            let v = r - y;
            if u * u + v * v <= r * r {
                continue;
            }
            let mut n = 0u32;
            if (u - 1) * (u - 1) + (v - 1) * (v - 1) < r * r {
                for j in 0..8 {
                    for i in 0..8 {
                        let dx = u * 16 - 1 - 2 * i;
                        let dy = v * 16 - 1 - 2 * j;
                        n += u32::from(dx * dx + dy * dy <= r * r * 256);
                    }
                }
            }
            for row in [y, height - 1 - y] {
                for col in [x, width - 1 - x] {
                    let p = &mut pixels[(row * width + col) as usize];
                    *p = u32::from_le_bytes(
                        p.to_le_bytes().map(|c| ((c as u32 * n + 32) / 64) as u8),
                    );
                }
            }
        }
    }
}
#[test]
fn smooth_corners() {
    for (w, h) in [(420, 44), (44, 320), (256, 164)] {
        let mut p = vec![0x80402010; (w * h) as usize];
        corners(&mut p, w, h, 0);
        assert!(p.iter().all(|&x| x == 0x80402010));
        corners(&mut p, w, h, 22);
        assert_eq!(p[0], 0);
        assert_eq!(p[22], 0x80402010);
        assert!(p.iter().any(|&x| x >> 24 > 0 && x >> 24 < 128));
        for (i, &x) in p.iter().enumerate() {
            assert_eq!(x, p[p.len() - 1 - i]);
            assert!((x & 255) <= x >> 24);
        }
    }
}

pub fn gauge(data: &mut [u32], w: i32, cx: i32, cy: i32, r: i32, value: f32, color: u32) {
    use std::f32::consts::TAU;
    let h = data.len() as i32 / w;
    for y in (cy - r).max(crate::HEADER)..(cy + r).min(h) {
        for x in (cx - r).max(0)..(cx + r).min(w) {
            let (u, v) = ((x - cx) as f32 + 0.5, (y - cy) as f32 + 0.5);
            let d = (u * u + v * v).sqrt();
            let half = if r < 54 || r > 100 { 2.25 } else { 3.5 };
            let cover = (half - (d - r as f32 + half).abs()).clamp(0., 1.);
            if cover == 0. {
                continue;
            }
            let angle = u.atan2(-v).rem_euclid(TAU);
            let alpha = if angle < TAU * value / 100. {
                255.
            } else {
                50.
            };
            let a = (alpha * cover).round() as u32;
            let channel = |n: u32| ((color >> n & 255) * a + 127) / 255;
            let k = (y * w + x) as usize;
            data[k] = composite(
                a << 24 | channel(16) << 16 | channel(8) << 8 | channel(0),
                data[k],
            );
        }
    }
}
#[test]
fn ring_fill() {
    let mut buf = vec![0; 200 * 230];
    gauge(&mut buf, 200, 100, 130, 70, 50., 0x55ffff);
    assert_eq!(buf[130 * 200 + 100], 0);
    assert_eq!(buf[130 * 200 + 166] >> 24, 255);
    assert_eq!(buf[130 * 200 + 33] >> 24, 50);
}
