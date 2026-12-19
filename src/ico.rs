// Reading .ico files: the biggest picture inside, as an icon. A picture inside is either a PNG
// (every modern icon) or a Windows bitmap (older ones), at 1, 4, 8, 24 or 32 bits per pixel.
use crate::artwork;

const LARGEST: usize = 8 * 1024 * 1024;

fn u16le(d: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(d.get(at..at.checked_add(2)?)?.try_into().ok()?) as usize)
}
fn u32le(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// The biggest picture in an .ico file as a `size` by `size` icon (premultiplied
/// `0xAARRGGBB`), or `None` if the file is not an icon or is damaged.
pub fn decode(bytes: &[u8], size: i32) -> Option<Vec<u32>> {
    if bytes.len() > LARGEST || u16le(bytes, 0)? != 0 || u16le(bytes, 2)? != 1 {
        return None;
    }
    let count = u16le(bytes, 4)?;
    // (pixels, bits per pixel, where, how long)
    let mut best: Option<(usize, usize, usize, usize)> = None;
    for i in 0..count.min(64) {
        let e = 6 + i * 16;
        let side = |v: u8| if v == 0 { 256 } else { v as usize };
        let (w, h) = (side(*bytes.get(e)?), side(*bytes.get(e + 1)?));
        let (bpp, len, at) = (u16le(bytes, e + 6)?, u32le(bytes, e + 8)?, u32le(bytes, e + 12)?);
        if len == 0 || at.checked_add(len)? > bytes.len() {
            continue;
        }
        if best.is_none_or(|b| (b.0, b.1) < (w * h, bpp)) {
            best = Some((w * h, bpp, at, len));
        }
    }
    let (_, _, at, len) = best?;
    let data = &bytes[at..at + len];
    if data.starts_with(&[0x89, b'P', b'N', b'G']) {
        return artwork::decode(data, size);
    }
    let (px, w, h) = bitmap(data)?;
    let side = w.max(h);
    let mut canvas = vec![0u32; side * side];
    let (x0, y0) = ((side - w) / 2, (side - h) / 2);
    for row in 0..h {
        canvas[(row + y0) * side + x0..(row + y0) * side + x0 + w]
            .copy_from_slice(&px[row * w..(row + 1) * w]);
    }
    Some(artwork::square(canvas, side, size))
}

/// A bitmap as stored inside an icon: header, colours, then a see-through mask underneath.
fn bitmap(d: &[u8]) -> Option<(Vec<u32>, usize, usize)> {
    let head = u32le(d, 0)?;
    if head < 40 || head > d.len() {
        return None;
    }
    let (w, tall) = (u32le(d, 4)? as u32 as i32, u32le(d, 8)? as u32 as i32);
    let (bpp, compression, used) = (u16le(d, 14)?, u32le(d, 16)?, u32le(d, 32)?);
    if !(1..=512).contains(&w) || tall == 0 || tall.unsigned_abs() > 1024 {
        return None;
    }
    if !(compression == 0 || compression == 3) || ![1, 4, 8, 24, 32].contains(&bpp) {
        return None;
    }
    let (w, h) = (w as usize, tall.unsigned_abs() as usize / 2);
    // The height counts the colours and the mask together.
    if h == 0 {
        return None;
    }
    let colours = if bpp <= 8 {
        if used > 0 { used.min(1 << bpp) } else { 1 << bpp }
    } else {
        0
    };
    let mut at = head + if compression == 3 && head == 40 { 12 } else { 0 };
    let palette = d.get(at..at.checked_add(colours * 4)?)?;
    at += colours * 4;
    let stride = (w * bpp).div_ceil(32) * 4;
    let pixels = d.get(at..at.checked_add(stride * h)?)?;
    at += stride * h;
    let mask_stride = w.div_ceil(32) * 4;
    let mask = d.get(at..at.checked_add(mask_stride * h)?);
    let up = tall > 0;
    let mut out = vec![(0u8, 0u8, 0u8, 0u8); w * h];
    for y in 0..h {
        let src = if up { h - 1 - y } else { y };
        let row = &pixels[src * stride..(src + 1) * stride];
        for x in 0..w {
            let index = match bpp {
                8 => row[x] as usize,
                4 => (row[x / 2] >> (4 * (1 - x % 2)) & 15) as usize,
                1 => (row[x / 8] >> (7 - x % 8) & 1) as usize,
                _ => 0,
            };
            out[y * w + x] = match bpp {
                32 => (row[x * 4 + 2], row[x * 4 + 1], row[x * 4], row[x * 4 + 3]),
                24 => (row[x * 3 + 2], row[x * 3 + 1], row[x * 3], 255),
                _ => {
                    let c = palette.get(index * 4..index * 4 + 4)?;
                    (c[2], c[1], c[0], 255)
                }
            };
        }
    }
    // A 32-bit bitmap with real transparency says so itself. Otherwise the mask decides.
    if !(bpp == 32 && out.iter().any(|c| c.3 != 0)) {
        for y in 0..h {
            let src = if up { h - 1 - y } else { y };
            for x in 0..w {
                let hidden = mask.is_some_and(|m| m[src * mask_stride + x / 8] >> (7 - x % 8) & 1 == 1);
                let c = &mut out[y * w + x];
                c.3 = if hidden { 0 } else { 255 };
            }
        }
    }
    let premultiplied = out
        .into_iter()
        .map(|(r, g, b, a)| {
            let p = |v: u8| (v as u32 * a as u32 + 127) / 255;
            (a as u32) << 24 | p(r) << 16 | p(g) << 8 | p(b)
        })
        .collect();
    Some((premultiplied, w, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn directory(entries: &[(u8, u8, u16, Vec<u8>)]) -> Vec<u8> {
        let mut out = vec![0, 0, 1, 0, entries.len() as u8, 0];
        let mut at = 6 + entries.len() * 16;
        for (w, h, bpp, data) in entries {
            out.extend([*w, *h, 0, 0, 1, 0]);
            out.extend(bpp.to_le_bytes());
            out.extend((data.len() as u32).to_le_bytes());
            out.extend((at as u32).to_le_bytes());
            at += data.len();
        }
        for (_, _, _, data) in entries {
            out.extend(data);
        }
        out
    }
    /// A bitmap of `w` by `h` as an icon stores it: `rows` run bottom to top.
    fn dib(w: i32, h: i32, bpp: u16, palette: &[[u8; 4]], rows: &[Vec<u8>], mask: &[Vec<u8>]) -> Vec<u8> {
        let mut d = Vec::new();
        d.extend(40u32.to_le_bytes());
        d.extend(w.to_le_bytes());
        d.extend((h * 2).to_le_bytes());
        d.extend(1u16.to_le_bytes());
        d.extend(bpp.to_le_bytes());
        d.extend([0u8; 4]); // compression
        d.extend([0u8; 4]); // size of the picture
        d.extend([0u8; 8]); // pixels per metre
        d.extend((palette.len() as u32).to_le_bytes()); // colours used
        d.extend([0u8; 4]); // colours that matter
        for c in palette {
            d.extend(c);
        }
        for r in rows.iter().chain(mask) {
            d.extend(r);
        }
        d
    }
    #[test]
    fn a_32_bit_bitmap_keeps_its_own_transparency() {
        // 2x2: top row red and see-through, bottom row green and blue (bottom row stored first).
        let rows = vec![
            vec![0, 255, 0, 255, 255, 0, 0, 255],
            vec![0, 0, 255, 255, 0, 0, 255, 0],
        ];
        let mask = vec![vec![0; 4], vec![0; 4]];
        let ico = directory(&[(2, 2, 32, dib(2, 2, 32, &[], &rows, &mask))]);
        let px = decode(&ico, 2).unwrap();
        assert_eq!(px.len(), 4);
        assert_eq!(px[0], 0xffff0000);
        assert_eq!(px[1] >> 24, 0);
        assert_eq!(px[2], 0xff00ff00);
        assert_eq!(px[3], 0xff0000ff);
    }
    #[test]
    fn a_24_bit_bitmap_uses_the_mask() {
        // 2x2 white; the mask hides the top right pixel.
        let row = vec![255, 255, 255, 255, 255, 255, 0, 0];
        let rows = vec![row.clone(), row];
        let mask = vec![vec![0, 0, 0, 0], vec![0b0100_0000, 0, 0, 0]];
        let ico = directory(&[(2, 2, 24, dib(2, 2, 24, &[], &rows, &mask))]);
        let px = decode(&ico, 2).unwrap();
        assert_eq!(px[0], 0xffffffff);
        assert_eq!(px[1] >> 24, 0);
        assert_eq!(px[2], 0xffffffff);
        assert_eq!(px[3], 0xffffffff);
    }
    #[test]
    fn a_palette_bitmap_looks_its_colours_up() {
        // 2x2 at 4 bits: indexes 1 and 2 in the palette.
        let palette = [[0, 0, 0, 0], [0, 0, 255, 0], [255, 0, 0, 0]];
        let rows = vec![vec![0x21, 0, 0, 0], vec![0x12, 0, 0, 0]];
        let mask = vec![vec![0; 4], vec![0; 4]];
        let ico = directory(&[(2, 2, 4, dib(2, 2, 4, &palette, &rows, &mask))]);
        let px = decode(&ico, 2).unwrap();
        // Top row is the second stored row: indexes 1, 2 = red, blue.
        assert_eq!(px[0], 0xffff0000);
        assert_eq!(px[1], 0xff0000ff);
        assert_eq!(px[2], 0xff0000ff);
        assert_eq!(px[3], 0xffff0000);
    }
    #[test]
    fn a_png_inside_is_decoded_and_the_biggest_picture_wins() {
        let red = crate::artwork::encode(&vec![0xffff0000; 16 * 16], 16).unwrap();
        let small = dib(
            2,
            2,
            24,
            &[],
            &[vec![0; 8], vec![0; 8]],
            &[vec![0; 4], vec![0; 4]],
        );
        let ico = directory(&[(2, 2, 24, small), (16, 16, 32, red)]);
        let px = decode(&ico, 32).unwrap();
        assert_eq!(px.len(), 32 * 32);
        assert!(px.iter().all(|&c| c == 0xffff0000));
    }
    #[test]
    fn damaged_files_give_nothing() {
        assert!(decode(b"", 16).is_none());
        assert!(decode(&[0, 0, 2, 0, 1, 0], 16).is_none());
        assert!(decode(&[0, 0, 1, 0, 1, 0, 1, 1, 0, 0, 1, 0, 32, 0, 99, 0, 0, 0, 22, 0, 0, 0], 16).is_none());
        let mut ico = directory(&[(2, 2, 24, dib(2, 2, 24, &[], &[vec![0; 8], vec![0; 8]], &[]))]);
        // A header that promises a size the file does not have.
        ico.truncate(ico.len() - 3);
        assert!(decode(&ico, 4).is_none());
        // Nonsense sizes.
        let mut huge = dib(2, 2, 24, &[], &[vec![0; 8], vec![0; 8]], &[vec![0; 4], vec![0; 4]]);
        huge[4..8].copy_from_slice(&100000i32.to_le_bytes());
        assert!(decode(&directory(&[(2, 2, 24, huge)]), 4).is_none());
    }
}
