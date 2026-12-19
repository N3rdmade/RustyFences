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

/// A desktop icon's cell on a RustyFiles grid: its id and (left, top, right, bottom).
type Cell = (String, (i64, i64, i64, i64));
fn cells(data: &[u8], resolution: (i32, i32), work_width: i32) -> Option<Vec<Cell>> {
    let v: serde_json::Value = serde_json::from_slice(data).ok()?;
    if v["version"] != 1 || v["auto_arrange"] == true || work_width <= 0 {
        return None;
    }
    let prefix = format!("{}x{}@", resolution.0, resolution.1);
    let mut out = vec![];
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
                out.push((id.clone(), (edge(col), top, edge(col + 1), top + pitch("y") as i64)));
            }
        }
    }
    Some(out)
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
    let (x, y) = (x as i64, y as i64);
    let mut hits = std::collections::BTreeSet::new();
    for (id, (left, top, right, bottom)) in cells(data, resolution, work_width)? {
        if (left..right).contains(&x) && (top..bottom).contains(&y) {
            hits.insert(id);
        }
    }
    if hits.len() != 1 {
        return None;
    }
    hits.pop_first().filter(|k| desktop_id(k))
}
/// The desktop icons on a RustyFiles grid whose middle lies inside `bounds` (left, top, right,
/// bottom, measured like `shortcut_at`'s point), in the order the desktop lists them: down each
/// column, then across. An icon the grid places in several spots counts only when every one of
/// them is inside.
pub fn shortcuts_in(
    data: &[u8],
    resolution: (i32, i32),
    work_width: i32,
    bounds: (i32, i32, i32, i32),
) -> Vec<String> {
    let Some(cells) = cells(data, resolution, work_width) else {
        return vec![];
    };
    let inside = |(left, top, right, bottom): (i64, i64, i64, i64)| {
        let (x, y) = ((left + right) / 2, (top + bottom) / 2);
        (bounds.0 as i64..=bounds.2 as i64).contains(&x)
            && (bounds.1 as i64..=bounds.3 as i64).contains(&y)
    };
    let mut found: Vec<(&String, (i64, i64))> = vec![];
    for (id, cell) in &cells {
        if !desktop_id(id) || found.iter().any(|(k, _)| *k == id) {
            continue;
        }
        if cells.iter().filter(|(k, _)| k == id).all(|(_, c)| inside(*c)) {
            found.push((id, (cell.0, cell.1)));
        }
    }
    found.sort_by_key(|&(id, (x, y))| (x, y, id.clone()));
    found.into_iter().map(|(id, _)| id.clone()).collect()
}
/// Icons whose cell, measured from its top-left corner (`cell` wide and high), has its middle
/// inside `bounds` (left, top, right, bottom), in the order the desktop lists them.
pub fn within<T: Clone>(
    bounds: (i32, i32, i32, i32),
    cell: (i32, i32),
    icons: &[(T, (i32, i32))],
) -> Vec<T> {
    let (w, h) = (cell.0.max(1), cell.1.max(1));
    let mut found: Vec<_> = icons
        .iter()
        .filter(|(_, (x, y))| {
            let (mx, my) = (x + w / 2, y + h / 2);
            (bounds.0..=bounds.2).contains(&mx) && (bounds.1..=bounds.3).contains(&my)
        })
        .collect();
    found.sort_by_key(|(_, (x, y))| (x.div_euclid(w), *y, *x));
    found.into_iter().map(|(item, _)| item.clone()).collect()
}
#[test]
fn icons_in_a_drawn_box() {
    let src = br#"{"version":1,"layouts":{"display":{"1920x1080@100":{"items":{
        "u:a.lnk":{"col":0,"row":0},"u:b.lnk":{"col":0,"row":1},"u:c.lnk":{"col":1,"row":0},
        "p:d.lnk":{"col":5,"row":5},"u:desktop.ini":{"col":0,"row":2}}}}}}"#;
    // 75 pixel pitch on a 1920 wide work area: 25 columns, each a little under 77 wide.
    let one = shortcut_at(src, (1920, 1080), 1920, 30, 30);
    assert_eq!(one.as_deref(), Some("u:a.lnk"));
    let all = shortcuts_in(src, (1920, 1080), 1920, (0, 0, 400, 400));
    assert_eq!(all, ["u:a.lnk", "u:b.lnk", "u:c.lnk"]);
    // A box that only reaches the first icon's middle takes just that one.
    assert_eq!(shortcuts_in(src, (1920, 1080), 1920, (0, 0, 45, 45)), ["u:a.lnk"]);
    // Touching an icon's edge without reaching its middle takes nothing.
    assert!(shortcuts_in(src, (1920, 1080), 1920, (0, 0, 10, 10)).is_empty());
    assert!(shortcuts_in(b"not json", (1920, 1080), 1920, (0, 0, 400, 400)).is_empty());
    assert!(shortcuts_in(src, (800, 600), 1920, (0, 0, 400, 400)).is_empty());
}
#[test]
fn icons_by_position() {
    let icons = [
        ("c", (80, 0)),
        ("b", (0, 80)),
        ("a", (0, 0)),
        ("far", (400, 400)),
        ("edge", (-60, 0)),
    ];
    assert_eq!(within((0, 0, 200, 200), (75, 75), &icons), ["a", "b", "c"]);
    assert_eq!(within((0, 0, 40, 40), (75, 75), &icons), ["a"]);
    assert_eq!(within((0, 0, 200, 200), (0, 0), &icons), ["a", "b", "c"]);
    assert!(within((500, 500, 600, 600), (75, 75), &icons).is_empty());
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
