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
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
/// Picture types a backup carries along, and the largest picture it takes.
const KINDS: [&str; 8] = ["png", "ico", "jpg", "jpeg", "bmp", "gif", "webp", "svg"];
const LARGEST: u64 = 4 * 1024 * 1024;
/// All the pictures of one backup together.
const ALL: usize = 64 * 1024 * 1024;
pub fn store(dir: &Path, bytes: &[u8]) -> Option<PathBuf> {
    store_as(dir, bytes, "png")
}
fn store_as(dir: &Path, bytes: &[u8], kind: &str) -> Option<PathBuf> {
    fs::create_dir_all(dir).ok()?;
    let path = dir.join(format!("{}.{kind}", hash(bytes)));
    if fs::read(&path).ok().as_deref() != Some(bytes) {
        let tmp = path.with_extension("part");
        features::write_synced(&tmp, bytes).ok()?;
        fs::rename(tmp, &path).ok()?;
    }
    Some(path)
}
/// Whether `bytes` start like a picture of this kind.
fn looks_like(kind: &str, b: &[u8]) -> bool {
    match kind {
        "png" => b.starts_with(b"\x89PNG\r\n\x1a\n"),
        "ico" => b.starts_with(&[0, 0, 1, 0]),
        "jpg" | "jpeg" => b.starts_with(&[0xff, 0xd8, 0xff]),
        "bmp" => b.starts_with(b"BM"),
        "gif" => b.starts_with(b"GIF8"),
        "webp" => b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP",
        "svg" => {
            let head = &b[..b.len().min(1024)];
            let head = head.strip_prefix(b"\xef\xbb\xbf").unwrap_or(head);
            head.iter().find(|c| !c.is_ascii_whitespace()) == Some(&b'<')
        }
        _ => false,
    }
}
/// The kind of picture a backup's key names: `<sha256>.<kind>`.
fn kind_of(key: &str) -> Option<&str> {
    let (stem, kind) = key.split_once('.')?;
    (stem.len() == 64 && stem.bytes().all(|c| c.is_ascii_hexdigit()) && KINDS.contains(&kind))
        .then_some(kind)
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
    /// For pictures that were kept somewhere other than the Icons folder: where each came from,
    /// and the entry of `icons` that holds it.
    #[serde(default)]
    files: BTreeMap<String, String>,
}
/// A layout with every custom picture it uses inside it, wherever the pictures are kept on this
/// computer, so that it can be restored on another one or after the pictures are gone.
pub fn pack(data: &[u8], dir: &Path) -> Vec<u8> {
    let Ok(mut panels) = features::parse_layout(data) else {
        return data.to_vec();
    };
    let mut icons = BTreeMap::new();
    let mut files = BTreeMap::new();
    let mut total = 0;
    visit(&mut panels, &mut |path| {
        let from = path.to_string_lossy().into_owned();
        if files.contains_key(&from) {
            return;
        }
        let Some(kind) = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .filter(|e| KINDS.contains(&e.as_str()))
        else {
            return;
        };
        if path.metadata().map_or(true, |m| !m.is_file() || m.len() > LARGEST) {
            return;
        }
        let Ok(bytes) = fs::read(&*path) else { return };
        if !looks_like(&kind, &bytes) || (kind == "png" && decode(&bytes, 16).is_none()) {
            return;
        }
        let key = format!("{}.{kind}", hash(&bytes));
        if !icons.contains_key(&key) {
            if total + bytes.len() > ALL {
                return;
            }
            total += bytes.len();
            icons.insert(key.clone(), STANDARD.encode(bytes));
        }
        // Pictures in the Icons folder are named by what is in them and found again by name.
        if path.parent() != Some(dir) || path.file_name().and_then(|v| v.to_str()) != Some(&key) {
            files.insert(from, key);
        }
    });
    if icons.is_empty() {
        return data.to_vec();
    }
    serde_json::to_vec(&Archive { panels, icons, files }).unwrap_or_else(|_| data.to_vec())
}
pub fn unpack(data: &[u8], dir: &Path) -> Option<Vec<Panel>> {
    if let Ok(old) = features::parse_layout(data) {
        return Some(old);
    }
    let Archive { mut panels, icons, files } =
        serde_json::from_slice(data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data)).ok()?;
    if panels.is_empty() || icons.len() > 4096 {
        return None;
    }
    let mut paths = BTreeMap::new();
    for (key, encoded) in icons {
        if encoded.len() > LARGEST as usize * 4 / 3 + 16 {
            return None;
        }
        let bytes = STANDARD.decode(encoded).ok()?;
        let kind = kind_of(&key)?.to_owned();
        if key != format!("{}.{kind}", hash(&bytes)) || !looks_like(&kind, &bytes) {
            return None;
        }
        if kind == "png" {
            decode(&bytes, 16)?;
        }
        let stored = store_as(dir, &bytes, &kind)?;
        paths.insert(key, stored);
    }
    visit(&mut panels, &mut |p| {
        let from = p.to_string_lossy().into_owned();
        if let Some(dest) = p
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(|key| paths.get(key))
        {
            *p = dest.clone();
        } else if let Some(dest) = files.get(&from).and_then(|key| paths.get(key)) {
            // Preserve the saved pixels even when an external file changed in place.
            // Never overwrite the person's newer file.
            let unchanged = p.metadata().is_ok_and(|m| m.is_file() && m.len() <= LARGEST)
                && fs::read(&*p).is_ok_and(|b| dest.file_stem().is_some_and(|s| s == hash(&b).as_str()));
            if !unchanged { *p = dest.clone(); }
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
fn pictures_kept_anywhere_travel_with_the_backup() {
    let root = std::env::temp_dir().join(format!("rf-anywhere-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let pictures = root.join("My Pictures");
    fs::create_dir_all(&pictures).unwrap();
    let ico = pictures.join("game.ico");
    let ico_bytes = [&[0u8, 0, 1, 0, 1, 0][..], &[7; 40]].concat();
    fs::write(&ico, &ico_bytes).unwrap();
    let jpg = pictures.join("cover.JPG");
    fs::write(&jpg, [&[0xffu8, 0xd8, 0xff, 0xe0][..], &[9; 30]].concat()).unwrap();
    let fake = pictures.join("not.png");
    fs::write(&fake, b"this is text").unwrap();
    let big = pictures.join("big.bmp");
    fs::write(&big, [&b"BM"[..], &vec![0; LARGEST as usize]].concat()).unwrap();
    let mut panel = Panel::default();
    for f in [&ico, &jpg, &fake, &big] {
        panel.extra.art.push(("x.lnk".into(), f.clone()));
    }
    let saved = pack(&serde_json::to_vec(&[panel]).unwrap(), &root.join("Icons"));
    let archive: Archive = serde_json::from_slice(&saved).unwrap();
    assert_eq!(archive.icons.len(), 2, "only real pictures of a sensible size");
    // Still there: the person's own files are left as they are.
    let same = unpack(&saved, &root.join("Icons")).unwrap();
    assert_eq!(same[0].extra.art[0].1, ico);
    fs::write(&ico, b"replacement").unwrap();
    let changed = unpack(&saved, &root.join("Icons")).unwrap();
    assert_eq!(fs::read(&changed[0].extra.art[0].1).unwrap(), ico_bytes);
    assert_eq!(fs::read(&ico).unwrap(), b"replacement");
    // Gone, or on another computer: the copies in the backup take their place.
    fs::remove_dir_all(&pictures).unwrap();
    let there = root.join("Elsewhere");
    let restored = unpack(&saved, &there).unwrap();
    let art = &restored[0].extra.art;
    assert!(art[0].1.starts_with(&there) && art[0].1.extension().unwrap() == "ico");
    assert_eq!(fs::read(&art[0].1).unwrap(), ico_bytes);
    assert!(art[1].1.starts_with(&there) && art[1].1.extension().unwrap() == "jpg");
    assert_eq!(art[2].1, fake);
    assert_eq!(art[3].1, big);
    // A picture whose name does not match what is in it is refused.
    let mut bad: Archive = serde_json::from_slice(&saved).unwrap();
    let (key, value) = bad.icons.iter().next().map(|(k, v)| (k.clone(), v.clone())).unwrap();
    bad.icons.remove(&key);
    bad.icons.insert(format!("{}.ico", "0".repeat(64)), value);
    assert!(unpack(&serde_json::to_vec(&bad).unwrap(), &there).is_none());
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
