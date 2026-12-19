use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, io::Cursor, path::Path};

pub fn decode(bytes: &[u8], size: i32) -> Option<Vec<u32>> {
    if bytes.len() > 16 * 1024 * 1024 {
        return None;
    }
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let (w, h) = reader.info().size();
    if w.max(h) > 2048 {
        return None;
    }
    let mut buf = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (frame.width as usize, frame.height as usize);
    let side = w.max(h);
    let mut px = vec![0; side * side];
    for (i, c) in buf[..frame.buffer_size()]
        .chunks_exact(frame.color_type.samples())
        .enumerate()
    {
        let (r, g, b, a) = match *c {
            [v] => (v, v, v, 255),
            [v, a] => (v, v, v, a),
            [r, g, b] => (r, g, b, 255),
            [r, g, b, a] => (r, g, b, a),
            _ => return None,
        };
        let p = |v: u8| (v as u32 * a as u32 + 127) / 255;
        px[(i / w + (side - h) / 2) * side + i % w + (side - w) / 2] =
            ((a as u32) << 24) | (p(r) << 16) | (p(g) << 8) | p(b);
    }
    Some(square(px, side, size))
}
/// A square picture, `side` pixels wide (premultiplied), as an icon `size` pixels wide. Empty
/// margins around see-through pictures are trimmed so the drawing fills the icon.
pub fn square(px: Vec<u32>, side: usize, size: i32) -> Vec<u32> {
    let n = if size > 0 {
        size as usize
    } else {
        side.min(256)
    };
    if side >= 16 && px.iter().any(|c| c >> 24 == 0) {
        if let Some(f) = raster::icon_frame(px.clone(), side) {
            return raster::scale_frame(&f.pixels, f.side, f.side, n, n);
        }
    }
    raster::scale_frame(&px, side, side, n, n)
}
pub fn encode(px: &[u32], n: usize) -> Option<Vec<u8>> {
    if px.len() != n * n {
        return None;
    }
    let mut rgba = Vec::with_capacity(px.len() * 4);
    for &v in px {
        let a = v >> 24;
        let ch = |s: u32| ((((v >> s) & 255) * 255 + a / 2) / a.max(1)).min(255) as u8;
        rgba.extend([ch(16), ch(8), ch(0), a as u8]);
    }
    let mut out = vec![];
    let mut enc = png::Encoder::new(&mut out, n as u32, n as u32);
    enc.set_color(png::ColorType::Rgba);
    let mut writer = enc.write_header().ok()?;
    writer.write_image_data(&rgba).ok()?;
    writer.finish().ok()?;
    Some(out)
}
fn name(bytes: &[u8]) -> String {
    format!("{:x}.png", Sha256::digest(bytes))
}
pub fn store(dir: &Path, bytes: &[u8]) -> Option<PathBuf> {
    fs::create_dir_all(dir).ok()?;
    let path = dir.join(name(bytes));
    if fs::read(&path).ok().as_deref() != Some(bytes) {
        let tmp = path.with_extension("part");
        features::write_synced(&tmp, bytes).ok()?;
        fs::rename(tmp, &path).ok()?;
    }
    Some(path)
}
fn visit(panels: &mut [Panel], f: &mut impl FnMut(&mut PathBuf)) {
    for p in panels {
        if let Some(t) = &mut p.extra.trigger {
            f(t)
        }
        for (_, art) in &mut p.extra.art {
            f(art)
        }
        for (_, _, art) in &mut p.extra.systems {
            f(art)
        }
        visit(&mut p.panel.pages, f);
    }
}
#[derive(Serialize, Deserialize)]
struct Archive {
    panels: Vec<Panel>,
    icons: BTreeMap<String, String>,
}
pub fn pack(data: &[u8], dir: &Path) -> Vec<u8> {
    let Ok(mut panels) = features::parse_layout(data) else {
        return data.to_vec();
    };
    let mut icons = BTreeMap::new();
    visit(&mut panels, &mut |path| {
        if path.parent() != Some(dir) {
            return;
        }
        let Some(key) = path.file_name().and_then(|v| v.to_str()) else {
            return;
        };
        if key.len() != 68 || !key.ends_with(".png") || icons.contains_key(key) {
            return;
        }
        if let Ok(bytes) = fs::read(&*path) {
            if name(&bytes) == key {
                icons.insert(key.to_owned(), STANDARD.encode(bytes));
            }
        }
    });
    if icons.is_empty() {
        return data.to_vec();
    }
    serde_json::to_vec(&Archive { panels, icons }).unwrap_or_else(|_| data.to_vec())
}
pub fn unpack(data: &[u8], dir: &Path) -> Option<Vec<Panel>> {
    if let Ok(old) = features::parse_layout(data) {
        return Some(old);
    }
    let Archive { mut panels, icons } = serde_json::from_slice(data).ok()?;
    if panels.is_empty() {
        return None;
    }
    let mut paths = BTreeMap::new();
    for (key, encoded) in icons {
        if encoded.len() > 1024 * 1024 {
            return None;
        }
        let bytes = STANDARD.decode(encoded).ok()?;
        if key != name(&bytes) {
            return None;
        }
        decode(&bytes, 16)?;
        paths.insert(key, store(dir, &bytes)?);
    }
    visit(&mut panels, &mut |p| {
        if let Some(dest) = p
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(|key| paths.get(key))
        {
            *p = dest.clone();
        }
    });
    Some(panels)
}
#[test]
fn portable_icon_profile() {
    let root = std::env::temp_dir().join(format!("rf-icons-{}", std::process::id()));
    let dir = root.join("Icons");
    let px = vec![0xff335577; 64];
    let png = encode(&px, 8).unwrap();
    assert_eq!(decode(&png, 8).unwrap(), px);
    let path = store(&dir, &png).unwrap();
    let mut panel = Panel::default();
    panel.extra.trigger = Some(path.clone());
    let mut tab = Panel::default();
    tab.extra.art.push(("example.lnk".into(), path.clone()));
    panel.panel.pages.push(tab);
    let saved = pack(&serde_json::to_vec(&[panel]).unwrap(), &dir);
    fs::remove_file(path).unwrap();
    let target = root.join("other");
    let restored = unpack(&saved, &target).unwrap();
    let p = restored[0].extra.trigger.as_ref().unwrap();
    assert!(p.starts_with(&target));
    assert_eq!(fs::read(p).unwrap(), png);
    assert_eq!(*p, restored[0].panel.pages[0].extra.art[0].1);
    let mut bad: Archive = serde_json::from_slice(&saved).unwrap();
    bad.icons.insert("../bad".into(), STANDARD.encode(png));
    assert!(unpack(&serde_json::to_vec(&bad).unwrap(), &target).is_none());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn padded_png_fills_slot() {
    let mut px = vec![0; 64 * 64];
    for y in 26..38 {
        px[y * 64 + 26..y * 64 + 38].fill(0xff335577);
    }
    let out = decode(&encode(&px, 64).unwrap(), 64).unwrap();
    assert!(out[32 * 64 + 10] >> 24 > 200);
    assert_eq!(out[0], 0);
}
