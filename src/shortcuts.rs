use std::collections::BTreeMap;
pub fn icon_path(bytes: &[u8]) -> Option<String> {
    let source = if bytes.starts_with(&[255, 254]) {
        String::from_utf16(
            &bytes[2..]
                .chunks_exact(2)
                .map(|v| u16::from_le_bytes([v[0], v[1]]))
                .collect::<Vec<_>>(),
        )
        .ok()?
    } else {
        std::str::from_utf8(bytes)
            .ok()?
            .trim_start_matches('\u{feff}')
            .to_owned()
    };
    let mut section = false;
    for line in source.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line.eq_ignore_ascii_case("[InternetShortcut]");
            continue;
        }
        if !section {
            continue;
        }
        if let Some((key, v)) = line.split_once('=') {
            let p = v.trim().trim_matches('"');
            let b = p.as_bytes();
            if key.trim().eq_ignore_ascii_case("IconFile")
                && b.len() > 7
                && b[0].is_ascii_alphabetic()
                && b[1] == b':'
                && b[2] == 92
                && !p.contains('\0')
                && !p[2..].contains(':')
                && p.to_ascii_lowercase().ends_with(".ico")
            {
                return Some(p.into());
            }
        }
    }
    None
}
pub fn ico_size(header: &[u8]) -> Option<i32> {
    if header.get(..4)? != [0, 0, 1, 0] {
        return None;
    }
    let count = u16::from_le_bytes([*header.get(4)?, *header.get(5)?]) as usize;
    header
        .get(6..6 + count * 16)?
        .chunks_exact(16)
        .filter(|e| e[0] == e[1])
        .map(|e| if e[0] == 0 { 256 } else { e[0] as i32 })
        .max()
}
fn desktop_id(key: &str) -> bool {
    let Some(name) = key.strip_prefix("p:").or_else(|| key.strip_prefix("u:")) else {
        return false;
    };
    !matches!(name, "" | "." | "..")
        && !name.eq_ignore_ascii_case("desktop.ini")
        && !name.contains(['/', '\\', ':', '\0', '*', '?'])
}
pub type Positions = BTreeMap<String, u64>;
pub fn positions(data: &[u8]) -> Option<Positions> {
    let v: serde_json::Value = serde_json::from_slice(data).ok()?;
    if v["version"] != 1 {
        return None;
    }
    let mut out = Positions::new();
    for monitor in v["layouts"].as_object()?.values() {
        for layout in monitor.as_object()?.values() {
            if let Some(items) = layout["items"].as_object() {
                for (id, slot) in items {
                    if !desktop_id(id) {
                        continue;
                    }
                    let stamp = slot["at"].as_u64().unwrap_or(0);
                    let old = out.entry(id.clone()).or_default();
                    *old = stamp.max(*old);
                }
            }
        }
    }
    Some(out)
}
pub fn moved<'a>(before: &Positions, after: &'a Positions) -> Option<&'a str> {
    let mut it = after
        .iter()
        .filter(|(k, v)| before.get(*k).copied().unwrap_or(0) < **v);
    let id = it.next()?.0;
    (it.next().is_none() && desktop_id(id)).then_some(id)
}
#[test]
fn local_ico_only() {
    let s = "[InternetShortcut]\r\nIconFile=C:\\Steam Games\\test.ico\r\n";
    assert_eq!(icon_path(s.as_bytes()).unwrap(), r"C:\Steam Games\test.ico");
    let b: Vec<_> = std::iter::once(0xfeff)
        .chain(s.encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect();
    assert_eq!(icon_path(&b), icon_path(s.as_bytes()));
    assert_eq!(
        icon_path(b"[InternetShortcut]\nIconFile=https://example.org/test.ico"),
        None
    );
}
#[test]
fn layout_moves() {
    let source=br#"{"version":1,"layouts":{"display":{"1080":{"items":{"p:notepad++.lnk":{"at":4},"u:test.url":{"at":1}}}}}}"#;
    let old = positions(source).unwrap();
    let mut new = old.clone();
    assert!(moved(&old, &new).is_none());
    new.insert("p:notepad++.lnk".into(), 5);
    assert_eq!(moved(&old, &new), Some("p:notepad++.lnk"));
    new.insert("u:test.url".into(), 6);
    assert!(moved(&old, &new).is_none());
}

// Resolve only unambiguous desktop shortcuts on a matching RustyFiles grid.
// Shared icons may never enter OLE or change position on a single display.
pub fn shortcut_at(
    data: &[u8],
    resolution: (i32, i32),
    work_width: i32,
    x: i32,
    y: i32,
) -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(data).ok()?;
    if v["version"] != 1 || v["auto_arrange"] == true || work_width <= 0 {
        return None;
    }
    let prefix = format!("{}x{}@", resolution.0, resolution.1);
    let mut hits = std::collections::BTreeSet::new();
    for monitor in v["layouts"].as_object()?.values() {
        for (key, map) in monitor.as_object()? {
            let Some(pct) = key
                .strip_prefix(&prefix)
                .and_then(|v| v.parse::<i32>().ok())
                .filter(|v| (50..=500).contains(v))
            else {
                continue;
            };
            let pitch = |axis: &str| {
                let spacing = &v["spacing"];
                let base = v["icon_size"].as_i64().unwrap_or(48).clamp(16, 256);
                let extra = spacing[axis].as_i64().unwrap_or(75).clamp(1, 512)
                    - spacing["icon"].as_i64().unwrap_or(48).clamp(1, 256);
                ((base + extra.max(0)).max(64) as i32 * pct + 50) / 100
            };
            let cols = work_width / pitch("x");
            if cols == 0 {
                continue;
            }
            let provisional = map["provisional"].as_object();
            let ordinary = map["items"]
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(k, _)| !provisional.is_some_and(|p| p.contains_key(*k)));
            for (id, cell) in ordinary.chain(provisional.into_iter().flatten()) {
                let col = cell["col"].as_i64()?;
                let row = cell["row"].as_i64()?;
                if !(0..cols as i64).contains(&col) || !(0..10000).contains(&row) {
                    continue;
                }
                let dx = cell["dx"].as_i64().unwrap_or(0).clamp(-4096, 4096);
                let dy = cell["dy"].as_i64().unwrap_or(0).clamp(-4096, 4096);
                let top = row * pitch("y") as i64 + dy;
                let edge = |c: i64| c * work_width as i64 / cols as i64 + dx;
                if (edge(col)..edge(col + 1)).contains(&(x as i64))
                    && (top..top + pitch("y") as i64).contains(&(y as i64))
                {
                    hits.insert(id.clone());
                }
            }
        }
    }
    if hits.len() != 1 {
        return None;
    }
    hits.pop_first().filter(|k| desktop_id(k))
}
#[test]
fn shared_grid() {
    let src=br#"{"version":1,"layouts":{"display":{"1920x1080@100":{"items":{"p:notepad++.lnk":{"col":1,"row":2}}}}}}"#;
    assert_eq!(
        shortcut_at(src, (1920, 1080), 1920, 110, 165).as_deref(),
        Some("p:notepad++.lnk")
    );
    assert!(shortcut_at(src, (1920, 1080), 1920, 25, 165).is_none());
}

#[test]
fn personal_shortcut_without_prior_move() {
    let data=br#"{"version":1,"layouts":{"A":{"1920x1080@100":{"items":{"u:notepad++.lnk":{"col":0,"row":1,"at":2}}}}}}"#;
    assert_eq!(
        shortcut_at(data, (1920, 1080), 1920, 30, 110).as_deref(),
        Some("u:notepad++.lnk")
    );
    assert_eq!(
        moved(&Positions::new(), &positions(data).unwrap()),
        Some("u:notepad++.lnk")
    );
}

pub fn resolve<'a>(origin: Option<&'a str>, moved: Option<&'a str>, icon: bool) -> Option<&'a str> {
    match (origin, moved) {
        (Some(a), Some(b)) if a != b => None,
        (_, Some(b)) => Some(b),
        (a, None) if icon => a,
        _ => None,
    }
}
#[test]
fn reflowed_public_shortcut() {
    let data=br#"{"version":1,"layouts":{"A":{"1920x1080@100":{"items":{"p:notepad++.lnk":{"col":2,"row":1}},"provisional":{"p:notepad++.lnk":{"col":1,"row":0}}}}}}"#;
    assert_eq!(
        shortcut_at(data, (1920, 1080), 1920, 90, 30).as_deref(),
        Some("p:notepad++.lnk")
    );
    assert!(shortcut_at(data, (1920, 1080), 1920, 165, 90).is_none());
}
#[test]
fn blocked_and_ambiguous_drops() {
    let name = Some("p:notepad++.lnk");
    assert_eq!(resolve(name, None, true), name);
    assert_eq!(resolve(name, Some("u:other.lnk"), true), None);
    assert_eq!(resolve(None, None, false), None);
    assert_eq!(resolve(None, name, true), name);
}

#[test]
fn desktop_formats() {
    for name in [
        "Notepad++.lnk",
        "game.url",
        "custom.ico",
        "app.exe",
        "Document.pdf",
        "Tools",
        "apps.appref-ms",
    ] {
        for prefix in ["u:", "p:"] {
            let key = format!("{prefix}{name}");
            let after = Positions::from([(key.clone(), 1)]);
            assert_eq!(moved(&Positions::new(), &after), Some(key.as_str()));
        }
    }
    for key in [
        "p:desktop.ini",
        "u:..",
        "virtual:bin",
        "p:*.lnk",
        r"p:..\file",
        "u:folder/file",
    ] {
        assert!(!desktop_id(key));
    }
}
