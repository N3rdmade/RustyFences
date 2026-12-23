use super::*;
use std::path::Path;
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Extras {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub library: Option<crate::library::Library>,
    #[serde(skip_serializing_if = "View::empty")]
    pub view: View,
    // Written only on the first root of a snapshot. Never attached to a live tab.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preferences: Option<Preferences>,
    pub kind: u8,
    pub loot_disabled: Vec<String>,
    #[serde(skip_serializing_if="Vec::is_empty")]
    pub loot_hidden_from_all: Vec<String>,
    pub loot_list_only: bool,
    pub loot_interval: u8,
    pub loot_prime: bool,
    pub loot_prime_skip: Vec<String>,
    pub loot_automatic: bool,
    pub loot_skip_ai: bool,
    pub loot_skip_mature: bool,
    pub loot_minimum: u8,
    pub loot_tags: String,
    pub loot_daily_minute: u16,
    pub loot_notify: bool,
    pub loot_redeem: bool,
    pub loot_card_width: u16,
    pub loot_grid_art: bool,
    pub loot_skip_dlc: bool,
    pub loot_claims: Vec<crate::loot::Claim>,
    pub labels: Vec<(PathBuf, String)>,
    pub desktop_pins: Vec<PathBuf>,
    pub graph: u8,
    pub graph_size: u16,
    pub graph_order: Vec<String>,
    pub chain: bool,
    pub chain_names: bool,
    pub names_above: bool,
    pub daisy: bool,
    pub radial_size: u16,
    pub radial_gap: i16,
    pub chain_padding: u8,
    pub radial_distance: i16,
    pub radial_rings: u8,
    /// Rings are arranged by hand: every icon stays where it was put and nothing is fitted or
    /// resized automatically.
    pub ring_manual: bool,
    /// Where each icon sits when arranged by hand.
    pub ring_seats: Vec<crate::rings::Seat>,
    /// Radius of the outer ring when arranged by hand. Zero until first set.
    pub ring_radius: u16,
    /// Space between icon edges when arranged by hand.
    pub ring_gap: u16,
    pub systems: Vec<(String, PathBuf, PathBuf)>,
    pub chain_bar: bool,
    /// Icon mode size in pixels. Zero means the default.
    pub chain_size: u16,
    pub edge_gap: i16,
    pub gaming: bool,
    pub steam: bool,
    pub clear_body: bool,
    pub trigger: Option<PathBuf>,
    pub expand_folders: bool,
    /// Files show their icon instead of a picture of what is in them.
    pub no_thumbs: bool,
    pub locked: bool,
    pub group: bool,
    pub fade: bool,
    pub acrylic: bool,
    pub peek: bool,
    pub disable_draw: bool,
    pub tabs: Vec<PathBuf>,
    pub rule: String,
    pub art: Vec<(PathBuf, PathBuf)>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    pub scroll: i32,
    pub monitor: usize,
    pub tab: usize,
    pub store: usize,
    pub offset: usize,
    pub turn: usize,
}
impl View {
    fn empty(&self) -> bool { self == &Self::default() }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Preferences {
    pub startup: bool,
    pub automatic_updates: bool,
    pub channel: String,
    pub icons: Option<PathBuf>,
    pub rustyfiles: Option<PathBuf>,
}
pub fn take_preferences(panels: &mut [Panel]) -> Option<Preferences> {
    let saved = panels.first_mut()?.extra.preferences.take();
    for p in panels {
        p.extra.preferences = None;
        take_preferences(&mut p.panel.pages);
    }
    saved
}
pub fn matches(p: &Path, rule: &str) -> bool {
    let name = p
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    let ext = p
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    rule.trim().is_empty()
        || rule
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .any(|s| {
                if let Some(k) = s.strip_prefix('*') {
                    name.contains(&k.to_lowercase())
                } else {
                    ext == s.trim_start_matches('.').to_lowercase()
                }
            })
}
impl Panel {
    pub fn tab_step(&mut self, back: bool) {
        if self.extra.tabs.is_empty() {
            return;
        }
        let i = if back { self.extra.tabs.len() - 1 } else { 0 };
        let next = self.extra.tabs.remove(i);
        if let Some(old) = self.folder.replace(next) {
            if back {
                self.extra.tabs.insert(0, old)
            } else {
                self.extra.tabs.push(old)
            }
        }
    }
    pub fn add_tab(&mut self, path: PathBuf) {
        if !self.extra.tabs.contains(&path) && self.folder.as_ref() != Some(&path) {
            if self.folder.is_none() {
                self.folder = Some(path)
            } else {
                self.extra.tabs.push(path);
            }
        }
    }
}
/// Writes `data` and waits for it to reach the disk, so that renaming the file
/// into place cannot leave an empty or partial file after a power cut.
pub fn write_synced(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let mut file = std::fs::File::create(path)?;
    std::io::Write::write_all(&mut file, data)?;
    file.sync_all()
}
pub fn snapshot_text(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    write_synced(&tmp, data)?;
    fs::rename(tmp, path)
}
/// Parses a layout file, tolerating the byte order mark some editors add.
pub fn parse_layout(data: &[u8]) -> serde_json::Result<Vec<Panel>> {
    serde_json::from_slice(data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data))
}
/// Returns the newest usable automatic backup and its number.
pub fn recover(dir: &Path) -> Option<(u8, Vec<Panel>)> {
    (1..=10).find_map(|i| {
        let data = std::fs::read(dir.join(format!("backup-{i}.json"))).ok()?;
        let panels = artwork::unpack(&data, &dir.with_file_name("Icons"))?;
        (!panels.is_empty()).then_some((i, panels))
    })
}
/// The saved layouts everyone gets, and the file name of the fourth, whose name the person picks.
pub const PROFILES: [&str; 3] = ["Gaming", "Work", "General"];
pub const CUSTOM_PROFILE: &str = "Custom";
/// A profile name as it will be kept: no control characters, single spaces, at most 32 letters.
/// Nothing for a name that is empty once cleaned up.
pub fn profile_name(raw: &str) -> Option<String> {
    let name = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let name: String = name.chars().take(32).collect();
    let name = name.trim().to_owned();
    (!name.is_empty()).then_some(name)
}
/// Keeps `data` as `dir/name.json`, replacing an earlier one. Unlike the numbered backups it is
/// never pushed out by later saves.
pub fn snapshot(dir: &Path, name: &str, data: &[u8]) -> std::io::Result<()> {
    if !parse_layout(data).is_ok_and(|v| !v.is_empty()) {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "Invalid or empty layout"));
    }
    fs::create_dir_all(dir)?;
    let tmp = dir.join("pending.tmp");
    write_synced(&tmp, &artwork::pack(data, &dir.with_file_name("Icons")))?;
    fs::rename(tmp, dir.join(format!("{name}.json")))
}
pub fn backup(dir: &Path, old: &[u8], new: &[u8]) -> std::io::Result<()> {
    if old == new || parse_layout(old).map_or(true, |p| p.is_empty()) {
        return Ok(());
    }
    fs::create_dir_all(dir)?;
    let tmp = dir.join("pending.tmp");
    write_synced(&tmp, &artwork::pack(old, &dir.with_file_name("Icons")))?;
    for i in (1..10).rev() {
        let from = dir.join(format!("backup-{i}.json"));
        if from.exists() {
            fs::rename(from, dir.join(format!("backup-{}.json", i + 1)))?;
        }
    }
    fs::rename(tmp, dir.join("backup-1.json"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_names_are_cleaned_up() {
        assert_eq!(profile_name("  Streaming  ").as_deref(), Some("Streaming"));
        assert_eq!(profile_name("Movie\tnight\n").as_deref(), Some("Movie night"));
        assert_eq!(profile_name("a   b").as_deref(), Some("a b"));
        assert_eq!(profile_name("Ünïcode ✓").as_deref(), Some("Ünïcode ✓"));
        assert_eq!(profile_name("   "), None);
        assert_eq!(profile_name("\u{7}\u{0}"), None);
        let long = profile_name(&"x".repeat(80)).unwrap();
        assert_eq!(long.chars().count(), 32);
        // Cut in the middle of a space, the space does not stay.
        assert_eq!(profile_name(&format!("{} y", "x".repeat(31))).unwrap().chars().count(), 31);
    }
    #[test]
    fn snapshots_are_not_pushed_out_by_backups() {
        let d = std::env::temp_dir().join(format!("rf-snap-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let dir = d.join("backups");
        let one = serde_json::to_vec(&[Panel::default()]).unwrap();
        snapshot(&dir, "before-screen-change", &one).unwrap();
        for i in 0..25 {
            let mut p = Panel::default();
            p.x = i;
            backup(&dir, &serde_json::to_vec(&[p]).unwrap(), b"new").unwrap();
        }
        let kept = fs::read(dir.join("before-screen-change.json")).unwrap();
        assert_eq!(artwork::unpack(&kept, &d.join("Icons")).unwrap()[0].x, Panel::default().x);
        assert!(!dir.join("backup-11.json").exists());
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn rule() {
        assert!(matches(Path::new("A.PDF"), "doc,pdf"));
        assert!(!matches(Path::new("a.pdf.exe"), "pdf"));
        assert!(matches(Path::new("Start Steam.lnk"), "*steam"));
    }
    #[test]
    fn tabs() {
        let mut p = Panel::default();
        for a in ["A", "B", "C", "C"] {
            p.add_tab(a.into());
        }
        let initial = p.clone();
        p.tab_step(false);
        assert_eq!(p.folder, Some("B".into()));
        p.tab_step(true);
        assert_eq!(initial, p);
    }
    #[test]
    fn restore() {
        let d = std::env::temp_dir().join(format!("rf-test-{}", std::process::id()));
        for i in 0..15 {
            let mut p = Panel::default();
            p.x = i;
            backup(&d, &serde_json::to_vec(&[p]).unwrap(), b"new").unwrap();
        }
        assert_eq!(fs::read_dir(&d).unwrap().count(), 10);
        let p: Vec<Panel> =
            serde_json::from_slice(&fs::read(d.join("backup-1.json")).unwrap()).unwrap();
        assert_eq!(p[0].x, 14);
        fs::remove_dir_all(d).unwrap();
    }
}

#[test]
fn recovers_newest_good_backup() {
    let d = std::env::temp_dir().join(format!("rf-recover-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    assert!(recover(&d).is_none());
    let good = serde_json::to_vec(&[Panel::default()]).unwrap();
    write_synced(&d.join("backup-1.json"), &good[..good.len() / 2]).unwrap();
    write_synced(&d.join("backup-2.json"), b"[]").unwrap();
    write_synced(&d.join("backup-3.json"), &good).unwrap();
    let (n, panels) = recover(&d).unwrap();
    assert_eq!((n, panels.len()), (3, 1));
    let mut marked = b"\xef\xbb\xbf".to_vec();
    marked.extend(&good);
    assert_eq!(parse_layout(&marked).unwrap().len(), 1);
    std::fs::remove_dir_all(d).unwrap();
}

impl Panel {
    pub fn theme_from(&mut self, src: &Panel) {
        self.copy_style(src);
        self.panel.light = src.panel.light;
        self.opt.hover_pop = src.opt.hover_pop;
        let (a, b) = (&mut self.extra, &src.extra);

        a.fade = b.fade;

        a.edge_gap = b.edge_gap;
        if a.kind == 1 && b.kind == 1 {
            a.graph = b.graph;
            a.graph_size = b.graph_size;
        }
        if a.chain && b.chain {
            a.chain_names = b.chain_names;
            a.names_above = b.names_above
        }
        for page in &mut self.panel.pages {
            page.theme_from(src)
        }
    }
}
#[test]
fn theme_keeps_layout() {
    let mut s = Panel::default();
    s.extra.edge_gap = -11;
    s.radius = 17;
    s.panel.glass = true;
    s.extra.clear_body = true;
    s.opt.spacing = 8;
    let mut d = Panel::default();
    d.panel.side = -1;
    d.w = 638;
    d.pins.push("local".into());
    d.extra.kind = 1;
    d.extra.graph = 5;
    d.panel.pages.push(Panel::default());
    d.theme_from(&s);
    assert_eq!(
        (d.panel.side, d.w, d.extra.graph, d.pins.len()),
        (-1, 638, 5, 1)
    );
    assert_eq!(
        (d.panel.pages[0].radius, d.extra.edge_gap, d.opt.spacing),
        (17, -11, 8)
    );
    assert!(d.panel.glass && d.extra.clear_body);
}
#[test]
fn new_controls_roundtrip() {
    let mut p = Panel::default();
    p.extra.daisy = true;
    p.extra.names_above = true;
    p.extra.chain_names = true;
    p.extra.graph = 5;
    let mut q: Panel = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    q.normalize();
    assert!(q.extra.daisy && q.extra.names_above && q.extra.chain_names);
    assert_eq!(q.extra.graph, 5);
}
pub fn linked(path: &Path) -> bool {
    path.is_dir()
        || path
            .extension()
            .is_some_and(|v| v.eq_ignore_ascii_case("exe"))
            && path.is_file()
}
pub fn unlinked_names(rows: &[(String, PathBuf, PathBuf)]) -> Vec<&str> {
    rows.iter()
        .filter(|v| !linked(&v.1))
        .map(|v| v.0.as_str())
        .collect()
}
#[test]
fn unlinked_selection() {
    let rows = vec![
        ("PSP".into(), PathBuf::new(), "PSP.ico".into()),
        ("Wii".into(), "missing.exe".into(), "Wii.ico".into()),
    ];
    assert_eq!(unlinked_names(&rows), ["PSP", "Wii"]);
    let mut p = Panel::default();
    p.extra.systems = rows;
    p.pins = vec!["PSP.lnk".into(), "Wii.lnk".into()];
    assert_eq!(p.items().0.len(), 2);
}

#[test]
fn folder_counts_as_emulator_link() {
    let dir = std::env::temp_dir().join(format!("RustyFences folder test {}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let exe = dir.join("Emulator.EXE");
    fs::write(&exe, b"").unwrap();
    let rows = vec![
        ("Wii".into(), dir.clone(), PathBuf::new()),
        ("PS2".into(), exe.clone(), PathBuf::new()),
        ("Xbox".into(), PathBuf::new(), PathBuf::new()),
    ];
    assert_eq!(unlinked_names(&rows), ["Xbox"]);
    fs::remove_file(exe).unwrap();
    fs::remove_dir(dir).unwrap();
    assert_eq!(unlinked_names(&rows), ["Wii", "PS2", "Xbox"]);
}

impl Panel {
    pub fn display_label(&self, path: &Path, dir: bool) -> String {
        self.extra
            .labels
            .iter()
            .find(|v| v.0 == path)
            .map(|v| v.1.clone())
            .unwrap_or_else(|| items::label_for(path, dir, self.hide_extensions))
    }
    pub fn set_label(&mut self, path: &Path, name: &str) {
        self.extra.labels.retain(|v| v.0 != path);
        if !name.trim().is_empty() {
            self.extra
                .labels
                .push((path.to_owned(), name.trim().into()));
        }
    }
    pub fn managed(&self, out: &mut Vec<PathBuf>) {
        for path in &self.extra.desktop_pins {
            if self.pins.contains(path) && !out.contains(path) {
                out.push(path.clone());
            }
        }
        for page in &self.panel.pages {
            page.managed(out)
        }
    }
}
#[test]
fn local_label() {
    let mut p = Panel::default();
    let path = Path::new("Alpha.lnk");
    p.set_label(path, " Games ");
    assert_eq!(p.display_label(path, false), "Games");
    p.set_label(path, "");
    assert_eq!(p.display_label(path, false), "Alpha");
}
#[test]
fn desktop_membership() {
    let mut p = Panel::default();
    let k = PathBuf::from("Game.lnk");
    p.pins.push(k.clone());
    p.extra.desktop_pins.push(k.clone());
    let mut parent = Panel::default();
    parent.panel.pages.push(p);
    let mut out = vec![];
    parent.managed(&mut out);
    assert_eq!(out, [k.clone()]);
    parent.panel.pages[0].remove_item(&k);
    out.clear();
    parent.managed(&mut out);
    assert!(out.is_empty());
}

#[test]
fn restore_desktop_after_last_pin() {
    for name in ["Notepad++.lnk", "Game.url", "App.ico", "Tools", "App.exe"] {
        let k = PathBuf::from(name);
        let mut source = Panel::default();
        source.drop_paths(&[], std::slice::from_ref(&k), 0);
        source.extra.desktop_pins.push(k.clone());
        let mut dest = Panel::default();
        dest.extra.chain = true;
        dest.place_item(&[], &k, 0);
        dest.extra.desktop_pins.push(k.clone());
        let collect = |a: &Panel, b: &Panel| {
            let mut v = vec![];
            a.managed(&mut v);
            b.managed(&mut v);
            v
        };
        assert_eq!(collect(&source, &dest), [k.clone()]);
        source.remove_item(&k);
        assert_eq!(collect(&source, &dest), [k.clone()]);
        dest.remove_item(&k);
        assert!(collect(&source, &dest).is_empty());
    }
}

// Keep active and stacked pages linked to a shortcut after a personal import.
impl Panel {
    pub fn personal_shortcut(&mut self, from: &Path, to: &Path) {
        let same = |p: &Path| p.as_os_str().eq_ignore_ascii_case(from.as_os_str());
        let replace = |p: &mut PathBuf| {
            if same(p) {
                *p = to.to_owned()
            }
        };
        let pinned = self.pins.iter().any(|p| same(p));
        let launcher_copy = self.extra.trigger.as_ref().is_some_and(|p| same(p));
        for paths in [
            &mut self.pins,
            &mut self.order,
            &mut self.hidden,
            &mut self.extra.desktop_pins,
        ] {
            paths.iter_mut().for_each(replace);
            let mut seen = std::collections::HashSet::new();
            paths.retain(|p| seen.insert(p.clone()));
        }
        if let Some(lib)=&mut self.extra.library {
            for (p,_) in &mut lib.groups {replace(p);}
            for p in lib.launchers.values_mut() {replace(p);}
        }
        for (p, _) in &mut self.extra.labels {
            replace(p)
        }
        for (p, art) in &mut self.extra.art {
            replace(p);
            replace(art)
        }
        if let Some(trigger) = &mut self.extra.trigger {
            replace(trigger)
        }
        for (_, exe, image) in &mut self.extra.systems {
            replace(exe);
            replace(image)
        }
        if pinned && !launcher_copy && !self.extra.desktop_pins.iter().any(|p| p == to) {
            self.extra.desktop_pins.push(to.to_owned())
        }
        for page in &mut self.panel.pages {
            page.personal_shortcut(from, to)
        }
    }
}

#[test]
fn import_preserves_chain_and_tabs() {
    let old = PathBuf::from("Public/Nuvio.lnk");
    let new = PathBuf::from("Personal/Nuvio.lnk");
    let mut p = Panel::default();
    p.extra.chain = true;
    p.drop_paths(&[], &[old.clone(), PathBuf::from("Other")], 0);
    p.set_label(&old, "Watch");
    p.extra.art.push((old.clone(), "film.ico".into()));
    let mut tab = p.clone();
    tab.extra.trigger = Some(old.clone());
    p.panel.pages.push(tab);
    p.personal_shortcut(&old, &new);
    p.personal_shortcut(&old, &new);
    assert_eq!(p.pins[0], new);
    assert_eq!(p.order[0], new);
    assert_eq!(p.display_label(&new, false), "Watch");
    assert_eq!(p.extra.art[0].0, new);
    assert_eq!(p.panel.pages[0].extra.trigger.as_ref(), Some(&new));
    assert!(p.panel.pages[0].extra.desktop_pins.is_empty());
    assert_eq!(p.extra.desktop_pins, [new]);
}

pub fn shortcut_file(p: &Path) -> bool {
    ["lnk", "url", "appref-ms"]
        .iter()
        .any(|ext| items::suffix(p, ext))
}
#[test]
fn only_known_link_types_are_importable() {
    for name in ["Nuvio.lnk", "Game.URL", "App.appref-ms"] {
        assert!(shortcut_file(Path::new(name)))
    }
    for name in [
        "Data",
        "file.pdf",
        "installer.exe",
        "app.lnk.exe",
        "desktop.ini",
    ] {
        assert!(!shortcut_file(Path::new(name)))
    }
}

impl Panel {
    /// Paths this panel and its tabs still open. Labels and ordering do not count.
    pub fn in_use(&self, out: &mut Vec<PathBuf>) {
        out.extend(self.pins.iter().cloned());
        out.extend(self.extra.trigger.iter().cloned());
        out.extend(self.extra.systems.iter().map(|v| v.1.clone()));
        for page in &self.panel.pages {
            page.in_use(out)
        }
    }
}
#[test]
fn stacked_pins_stay_in_use() {
    let mut tab = Panel::default();
    tab.pins.push("Tab.lnk".into());
    let mut p = Panel::default();
    p.panel.pages.push(tab);
    p.set_label(Path::new("Gone.lnk"), "Old");
    let mut out = vec![];
    p.in_use(&mut out);
    assert_eq!(out, [PathBuf::from("Tab.lnk")]);
}

