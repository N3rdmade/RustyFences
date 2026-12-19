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
/// A picture of any shape as an `n` by `n` icon: shrunk to fit, centred, and clear around it.
/// `data` is `w` by `h` pixels as the shell or a decoder hands them over (0xAARRGGBB): opaque
/// pictures sometimes arrive with every alpha at zero, and some arrive with straight alpha.
pub fn fit_square(mut data: Vec<u32>, w: usize, h: usize, n: usize) -> Vec<u32> {
    if n == 0 || w == 0 || h == 0 || data.len() != w * h {
        return vec![0; n * n];
    }
    if data.iter().all(|&c| c >> 24 == 0) && data.iter().any(|&c| c != 0) {
        for c in &mut data {
            *c |= 0xff00_0000;
        }
    }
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
    let (tw, th) = if w >= h {
        (n, (h * n / w).max(1))
    } else {
        ((w * n / h).max(1), n)
    };
    let scaled = scale_frame(&data, w, h, tw, th);
    let mut out = vec![0; n * n];
    let (left, top) = ((n - tw) / 2, (n - th) / 2);
    for y in 0..th {
        out[(top + y) * n + left..(top + y) * n + left + tw]
            .copy_from_slice(&scaled[y * tw..(y + 1) * tw]);
    }
    out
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
            // A negative horizontal Lanczos lobe multiplied by a negative
            // vertical lobe can resurrect a pixel in a transparent corner.
            if n > w && out[3] < 0.0 {
                *out = [0.0; 4];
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
    fn pictures_fit_the_square_without_stretching() {
        // 4 by 2, opaque: it fills the width and the middle two rows of a 4 by 4 icon.
        let wide = vec![0xff102030; 8];
        let icon = fit_square(wide, 4, 2, 4);
        assert_eq!(icon.len(), 16);
        assert!(icon[..4].iter().all(|&c| c == 0));
        assert!(icon[12..].iter().all(|&c| c == 0));
        assert!(icon[4..12].iter().all(|&c| c == 0xff102030));
        // 2 by 4 goes the other way.
        let tall = fit_square(vec![0xff102030; 8], 2, 4, 4);
        for row in tall.chunks(4) {
            assert_eq!(row, [0, 0xff102030, 0xff102030, 0]);
        }
    }
    #[test]
    fn thumbnails_with_no_alpha_become_opaque() {
        let icon = fit_square(vec![0x00336699; 4], 2, 2, 2);
        assert!(icon.iter().all(|&c| c == 0xff336699));
        // A picture with nothing in it stays clear.
        assert!(fit_square(vec![0; 4], 2, 2, 2).iter().all(|&c| c == 0));
    }
    #[test]
    fn straight_alpha_is_premultiplied() {
        let icon = fit_square(vec![0x80ff0000; 4], 2, 2, 2);
        assert!(icon.iter().all(|&c| c == 0x80800000), "{icon:08x?}");
    }
    #[test]
    fn bad_sizes_give_a_clear_square() {
        assert!(fit_square(vec![1; 3], 2, 2, 4).iter().all(|&c| c == 0));
        assert_eq!(fit_square(vec![], 0, 0, 4).len(), 16);
        assert!(fit_square(vec![1], 1, 1, 0).is_empty());
    }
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

// Shell image lists can center a small icon in a transparent jumbo bitmap.
// Measure the visible resource before scaling, including at the requested size.
pub struct IconFrame {
    pub pixels: Vec<u32>,
    pub side: usize,
    pub detail: usize,
    pub padded: bool,
}
// Returns the content box inside a rectangular outline, or None when the outer
// lines are not a thin frame (solid artwork, or an edge that is only partly drawn).
fn inside_frame(
    data: &[u32],
    w: usize,
    threshold: u32,
    (l, t, r, b): (usize, usize, usize, usize),
) -> Option<(usize, usize, usize, usize)> {
    let on = |x: usize, y: usize| data[y * w + x] >> 24 > threshold;
    let row = |y: usize, a: usize, z: usize| (a..z).filter(|&x| on(x, y)).count() * 10 >= (z - a) * 6;
    let col = |x: usize, a: usize, z: usize| (a..z).filter(|&y| on(x, y)).count() * 10 >= (z - a) * 6;
    if !(row(t, l, r) && row(b - 1, l, r) && col(l, t, b) && col(r - 1, t, b)) {
        return None;
    }
    let limit = (w / 8).max(2);
    let (mut a, mut c, mut d, mut e) = (l, t, r, b);
    while c < e && row(c, a, d) {
        c += 1;
    }
    while e > c && row(e - 1, a, d) {
        e -= 1;
    }
    while a < d && col(a, c, e) {
        a += 1;
    }
    while d > a && col(d - 1, c, e) {
        d -= 1;
    }
    if c - t > limit || b - e > limit || a - l > limit || r - d > limit || a >= d || c >= e {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (w, w, 0, 0);
    for y in c..e {
        for x in a..d {
            if on(x, y) {
                x0 = x0.min(x);
                x1 = x1.max(x + 1);
                y0 = y0.min(y);
                y1 = y1.max(y + 1);
            }
        }
    }
    (x1 > x0 && y1 > y0).then_some((x0, y0, x1, y1))
}
// Bounding box of the artwork after removing anything thinner than about 2r+1 pixels.
fn without_thin_lines(
    data: &[u32],
    w: usize,
    threshold: u32,
    (l, t, r, b): (usize, usize, usize, usize),
) -> Option<(usize, usize, usize, usize)> {
    let r_ = (w / 64).max(1);
    let on = |x: usize, y: usize| data[y * w + x] >> 24 > threshold;
    // Horizontal erosion, then vertical.
    let mut rows = vec![false; w * w];
    for y in t..b {
        for x in l + r_..r.saturating_sub(r_) {
            rows[y * w + x] = (x - r_..=x + r_).all(|i| on(i, y));
        }
    }
    let (mut x0, mut y0, mut x1, mut y1) = (w, w, 0, 0);
    for y in t + r_..b.saturating_sub(r_) {
        for x in l..r {
            if (y - r_..=y + r_).all(|j| rows[j * w + x]) {
                x0 = x0.min(x);
                x1 = x1.max(x + 1);
                y0 = y0.min(y);
                y1 = y1.max(y + 1);
            }
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let (a, c, d, e) = (
        x0.saturating_sub(r_).max(l),
        y0.saturating_sub(r_).max(t),
        (x1 + r_).min(r),
        (y1 + r_).min(b),
    );
    // Only an outline surrounds the artwork on every side, within a thin band of the edge.
    let gap = ((r - l).max(b - t) / 16).max(2);
    if a - l < gap || c - t < gap || r - d < gap || b - e < gap {
        return None;
    }
    let band = (w / 32).max(3);
    let stray = (t..b)
        .flat_map(|y| (l..r).map(move |x| (x, y)))
        .filter(|&(x, y)| on(x, y) && (!(a..d).contains(&x) || !(c..e).contains(&y)))
        .filter(|&(x, y)| {
            x >= l + band && x + band < r && y >= t + band && y + band < b
        })
        .count();
    (stray * 50 <= (r - l + b - t) * band).then_some((a, c, d, e))
}
// A jumbo shell image can have bright corners, broken edges or extra lines.
// Measure the interior independently. A wide empty gap on ALL four sides
// separates small artwork from a frame without clipping full-width designs.
fn isolated_center(
    data: &[u32],
    w: usize,
    threshold: u32,
    (l, t, r, b): (usize, usize, usize, usize),
) -> Option<(usize, usize, usize, usize)> {
    let side = (r - l).max(b - t);
    if side < 16 || (r - l).min(b - t) * 4 < side * 3 {
        return None;
    }
    let band = side / 8;
    let gap = side / 5;
    let (mut left, mut top, mut right, mut bottom) = (r, b, l, t);
    for y in t + band..b - band {
        for x in l + band..r - band {
            if data[y * w + x] >> 24 <= threshold {
                continue;
            }
            if x < l + gap || y < t + gap || x >= r - gap || y >= b - gap {
                return None;
            }
            left = left.min(x);
            top = top.min(y);
            right = right.max(x + 1);
            bottom = bottom.max(y + 1);
        }
    }
    if right < left + 3 || bottom < top + 3
        || (right - left).max(bottom - top) * 2 > side
    {
        return None;
    }
    Some((left, top, right, bottom))
}

pub fn icon_frame(data: Vec<u32>, w: usize) -> Option<IconFrame> {
    if w == 0 || data.len() != w.checked_mul(w)? {
        return None;
    }
    let max = data.iter().map(|c| c >> 24).max()?;
    if max <= 8 {
        return None;
    }
    // Ignore faint shadows and the thin translucent frame around some shell icons.
    let threshold = (max / 4).max(8);
    let (mut l, mut t, mut r, mut b) = (w, w, 0, 0);
    for (i, c) in data.iter().enumerate() {
        if c >> 24 <= threshold {
            continue;
        }
        let (x, y) = (i % w, i / w);
        l = l.min(x);
        r = r.max(x + 1);
        t = t.min(y);
        b = b.max(y + 1);
    }
    let mut detail = (r - l).max(b - t);
    if detail < 3 {
        return None;
    }
    // An outline around the artwork is not the artwork, wherever it sits in the bitmap.
    // Artwork that merely has a border and fills it stays whole.
    // A shell tile can have a translucent fill as well as a rounded outline.
    // Only trim it if a small opaque logo is isolated well inside all four edges.
    let core = || {
        let (mut x0, mut y0, mut x1, mut y1) = (w, w, 0, 0);
        for (i, pixel) in data.iter().enumerate() {
            if pixel >> 24 > max * 2 / 3 {
                x0 = x0.min(i % w);
                y0 = y0.min(i / w);
                x1 = x1.max(i % w + 1);
                y1 = y1.max(i / w + 1);
            }
        }
        let inset = detail / 5;
        let span = (x1 - x0).max(y1 - y0);
        (span >= 5 && span * 2 <= detail && x0 >= l + inset && y0 >= t + inset
            && x1 + inset <= r && y1 + inset <= b).then_some((x0, y0, x1, y1))
    };
    let outline = isolated_center(&data, w, threshold, (l, t, r, b))
        .or_else(|| inside_frame(&data, w, threshold, (l, t, r, b)))
        .or_else(|| without_thin_lines(&data, w, threshold, (l, t, r, b)))
        .or_else(core);
    if let Some((a, c, d, e)) = outline {
        let inner = (d - a).max(e - c);
        if inner * 20 < detail * 17 {
            (l, t, r, b) = (a, c, d, e);
            detail = inner;
        }
    }
    if detail * 4 >= w * 3 {
        return Some(IconFrame {
            pixels: data,
            side: w,
            detail,
            padded: false,
        });
    }
    let side = (detail + 2 * detail.div_ceil(24)).min(w);
    let x = ((l + r).saturating_sub(side) / 2).min(w - side);
    let y = ((t + b).saturating_sub(side) / 2).min(w - side);
    let mut pixels = Vec::with_capacity(side * side);
    for row in y..y + side {
        pixels.extend_from_slice(&data[row * w + x..row * w + x + side]);
    }
    Some(IconFrame {
        pixels,
        side,
        detail,
        padded: true,
    })
}
#[cfg(test)]
mod icon_tests {
    use super::*;
    #[test]
    fn tiny_icon_inside_broken_jumbo_border_fills_fence() {
        for w in [64usize, 256] {
            let mut data = vec![0u32; w * w];
            for y in 0..w {
                for x in 0..w {
                    let dx = x.min(w - 1 - x);
                    let dy = y.min(w - 1 - y);
                    if dx.min(dy) < w / 16 && dx.max(dy) < w / 5 {
                        data[y * w + x] = 0xc0909090;
                    }
                    if x.abs_diff(w / 2) <= 5 && y.abs_diff(w / 2) <= 5 {
                        data[y * w + x] = 0xff336699;
                    }
                }
            }
            let f = icon_frame(data, w).unwrap();
            assert_eq!(f.detail, 11);
            assert!(f.padded);
            let out = resize(f.pixels, f.side, f.side, 64);
            assert_eq!(out[0], 0);
            assert!(out[32 * 64..33 * 64].iter().filter(|p| **p >> 24 > 127).count() >= 52);
        }
    }
    #[test]
    fn shell_tile_with_translucent_fill() {
        let mut tile = vec![0x48111111; 64 * 64];
        for y in 26..38 {
            tile[y * 64 + 26..y * 64 + 38].fill(0xffeeeeee);
        }
        let frame = icon_frame(tile, 64).unwrap();
        assert_eq!((frame.detail, frame.side), (12, 14));
    }
    #[test]
    fn padded_logo() {
        for w in [64, 256] {
            let mut data = vec![0; w * w];
            for i in 0..w {
                data[i] = 0x20202020;
                data[w * w - 1 - i] = 0x20202020;
            }
            for y in w / 2 - 4..w / 2 + 4 {
                for x in w / 2 - 8..w / 2 + 8 {
                    data[y * w + x] = 0xffff0000;
                }
            }
            let f = icon_frame(data, w).unwrap();
            assert!(f.padded);
            assert_eq!(f.detail, 16);
            let out = resize(f.pixels, f.side, f.side, 64);
            let count = |it: Vec<u32>| it.iter().filter(|c| **c >> 24 > 127).count();
            assert_eq!(count(out[32 * 64..33 * 64].to_vec()), 56);
            assert_eq!(count(out.iter().step_by(64).copied().collect()), 0);
            assert_eq!(count(out[32..].iter().step_by(64).copied().collect()), 28);
        }
    }
    #[test]
    fn framed_orb_is_not_small() {
        for w in [64usize, 256] {
            let mut data = vec![0u32; w * w];
            let t = w / 64 + 1;
            for y in 0..w {
                for x in 0..w {
                    if x < t || y < t || x >= w - t || y >= w - t {
                        data[y * w + x] = 0x60404040;
                    }
                }
            }
            let o = w / 8;
            for y in w / 2 - o..w / 2 + o {
                for x in w / 2 - o..w / 2 + o {
                    data[y * w + x] = 0xffe08020;
                }
            }
            let f = icon_frame(data, w).unwrap();
            assert!(f.padded);
            assert_eq!(f.detail, 2 * o);
            assert!(f.side < w / 3);
        }
    }
    #[test]
    fn dashed_frame_is_not_artwork() {
        for w in [64usize, 256] {
            let mut data = vec![0u32; w * w];
            let t = w / 128 + 1;
            for y in 0..w {
                for x in 0..w {
                    let edge = x < t || y < t || x >= w - t || y >= w - t;
                    // Half of each outline is missing, with rounded-off corners.
                    let dash = (x + y) / 3 % 2 == 0;
                    if edge && dash {
                        data[y * w + x] = 0x80808080;
                    }
                }
            }
            let o = w / 10;
            for y in w / 2 - o..w / 2 + o {
                for x in w / 2 - o..w / 2 + o {
                    data[y * w + x] = 0xffe0a020;
                }
            }
            let f = icon_frame(data, w).unwrap();
            assert!(f.padded, "w={w}");
            assert!(f.detail >= 2 * o && f.detail <= 2 * o + 2 * (w / 64).max(1));
        }
    }
    #[test]
    fn frame_smaller_than_the_bitmap() {
        // A thin square drawn inside a larger transparent canvas, with a small orb in it.
        for w in [64usize, 256] {
            let mut data = vec![0u32; w * w];
            let (lo, hi) = (w * 18 / 100, w * 82 / 100);
            let t = w / 128 + 1;
            for y in lo..hi {
                for x in lo..hi {
                    if x < lo + t || y < lo + t || x >= hi - t || y >= hi - t {
                        data[y * w + x] = 0xa0707070;
                    }
                }
            }
            let o = (hi - lo) * 35 / 100;
            for y in w / 2 - o..w / 2 + o {
                for x in w / 2 - o..w / 2 + o {
                    if (x as i32 - w as i32 / 2).pow(2) + (y as i32 - w as i32 / 2).pow(2) < (o * o) as i32 {
                        data[y * w + x] = 0xffe08020;
                    }
                }
            }
            let f = icon_frame(data, w).unwrap();
            assert!(f.padded, "w={w}");
            assert!(f.detail <= 2 * o + 1 && f.detail + 2 >= 2 * o, "w={w} detail={}", f.detail);
            assert!(f.side <= f.detail + 2 * f.detail.div_ceil(24));
        }
    }
    #[test]
    fn rays_on_every_side_are_kept() {
        let w = 64;
        let mut data = vec![0u32; w * w];
        for y in 24..40 {
            for x in 24..40 {
                data[y * w + x] = 0xffe0c020;
            }
        }
        for i in 4..60 {
            for k in 31..33 {
                data[i * w + k] = 0xffe0c020;
                data[k * w + i] = 0xffe0c020;
            }
        }
        let f = icon_frame(data.clone(), w).unwrap();
        assert_eq!(f.detail, 56);
    }
    #[test]
    fn bordered_artwork_stays_intact() {
        let w = 64;
        let mut data = vec![0xff203040u32; w * w];
        for y in 0..w {
            for x in 0..w {
                if x < 2 || y < 2 || x >= w - 2 || y >= w - 2 {
                    data[y * w + x] = 0xffffffff;
                }
            }
        }
        let f = icon_frame(data.clone(), w).unwrap();
        assert!(!f.padded);
        assert_eq!(f.pixels, data);
    }
    #[test]
    fn full_width_logo_stays_intact() {
        let mut data = vec![0; 64 * 64];
        data[28 * 64..36 * 64].fill(0xffffffff);
        let f = icon_frame(data.clone(), 64).unwrap();
        assert!(!f.padded);
        assert_eq!(f.pixels, data);
    }
    #[test]
    fn corner_resource() {
        let mut data = vec![0; 256 * 256];
        for y in 224..256 {
            data[y * 256..y * 256 + 32].fill(0xff778899);
        }
        let f = icon_frame(data, 256).unwrap();
        assert_eq!(f.pixels.iter().filter(|&&p| p != 0).count(), 1024);
        assert!(icon_frame(vec![0; 32 * 32], 32).is_none());
    }
}
