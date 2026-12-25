pub const WIDTH: i32 = 272;
pub fn slider(id: i32) -> bool {
    matches!(id, 8001 | 8002 | 8004..=8013)
}
pub struct Entry {
    pub id: i32,
    pub name: String,
    pub checked: bool,
    pub icon: Option<&'static str>,
    pub top: i32,
    pub bottom: i32,
}
#[derive(Default)]
pub struct Menu {
    pub rows: Vec<Entry>,
    pub height: i32,
}
impl Menu {
    pub fn new() -> Self {
        let mut m = Self::default();
        m.add(13, "RustyFences settings…", false);
        m.divider();
        m
    }
    pub fn add(&mut self, id: i32, name: impl Into<String>, checked: bool) {
        self.rows.push(Entry {
            id,
            name: name.into(),
            checked,
            icon: None,
            top: 0,
            bottom: 0,
        })
    }
    pub fn add_icon(&mut self, id:i32, name:impl Into<String>, checked:bool, icon:&'static str) {
        self.add(id,name,checked);
        self.rows.last_mut().unwrap().icon=Some(icon);
    }
    pub fn divider(&mut self) {
        self.add(0, "", false)
    }
    pub fn layout(&mut self, available: i32) {
        let sliders = self.rows.iter().filter(|v| slider(v.id)).count() as i32;
        let divs = self.rows.iter().filter(|v| v.id == 0).count() as i32;
        let count = (self.rows.len() as i32 - divs - sliders).max(1);
        let room = available
            - 14
            - divs * 9
            - if self.rows.iter().any(|e| e.id == 13) {
                8
            } else {
                0
            };
        let track = if room < sliders * 44 + count * 24 {
            40
        } else {
            44
        };
        let row = ((room - sliders * track) / count).clamp(20, 30);
        let mut y = 7;
        for e in &mut self.rows {
            e.top = y;
            y += match e.id {
                0 => 9,
                13 => row + 8,
                id if slider(id) => track,
                _ => row,
            };
            e.bottom = y;
        }
        self.height = y + 7;
    }
    pub fn hit(&self, x: i32, y: i32) -> i32 {
        if !(5..WIDTH - 5).contains(&x) {
            return 0;
        }
        self.rows
            .iter()
            .find(|e| y >= e.top && y < e.bottom)
            .map_or(0, |v| v.id)
    }
    pub fn step(&self, active: i32, delta: i32) -> i32 {
        let n = self.rows.len() as i32;
        let mut i = self
            .rows
            .iter()
            .position(|e| e.id == active && active != 0)
            .map(|v| v as i32)
            .unwrap_or(if delta > 0 { -1 } else { 0 });
        for _ in 0..n {
            i = (i + delta).rem_euclid(n);
            let id = self.rows[i as usize].id;
            if id != 0 {
                return id;
            }
        }
        0
    }
}
// Two separable box passes soften the desktop without retaining an unblurred copy.
pub fn frost(data: &mut [u32], w: usize) {
    let h = data.len() / w;
    let mut tmp = vec![0; data.len()];
    fn pass(src: &[u32], dst: &mut [u32], n: usize, lines: usize, stride: usize, offset: usize) {
        for line in 0..lines {
            let base = line * offset;
            let mut sum = [0i32; 3];
            for i in 0..n + 10 {
                for (j, sign) in [(i as i32, 1), (i as i32 - 21, -1)] {
                    if j >= 0 && j < n as i32 {
                        let pixel = src[base + j as usize * stride];
                        for c in 0..3 {
                            sum[c] += sign * ((pixel >> (8 * c)) & 255) as i32;
                        }
                    }
                }
                if i >= 10 {
                    let count = ((i + 1).min(n) - (i + 1).saturating_sub(21)) as i32;
                    let val = |c: usize| (sum[c] / count) as u32;
                    dst[base + (i - 10) * stride] = val(0) | (val(1) << 8) | (val(2) << 16);
                }
            }
        }
    }
    for _ in 0..2 {
        pass(data, &mut tmp, w, h, 1, w);
        pass(&tmp, data, h, w, w, 1);
    }
    for pix in data {
        let mix = |s: u32| (((*pix >> s) & 255) * 21 + ((0x111824u32 >> s) & 255) * 79) / 100;
        *pix = mix(0) | (mix(8) << 8) | (mix(16) << 16);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_and_navigation() {
        let mut m = Menu::new();
        m.add(10, "Open", false);
        m.add(12, "Exit", false);
        m.layout(700);
        assert_eq!(m.hit(30, 15), 13);
        assert_eq!(m.hit(10, m.rows[1].top), 0);
        assert_eq!(m.step(13, 1), 10);
        assert_eq!(m.step(10, -1), 13);
        assert_eq!(m.step(13, -1), 12);
        assert_eq!(m.step(12, 1), 13);
    }
    #[test]
    fn large_menu() {
        let mut m = Menu::new();
        for i in 1..=19 {
            m.add(i + 20, "Action", true);
        }
        m.divider();
        m.divider();
        m.divider();
        m.layout(600);
        assert!(m.height <= 600);
        for e in &m.rows {
            assert_eq!(m.hit(20, e.bottom - 1), e.id);
        }
    }
    #[test]
    fn tint_contrast() {
        for color in [0xffffff, 0, 0x774433] {
            let mut pixels = vec![color; WIDTH as usize * 103];
            frost(&mut pixels, WIDTH as usize);
            assert!(pixels.iter().all(|&v| v == pixels[0] && v <= 0x454b53));
        }
    }
}
#[test]
fn slider_hit_areas() {
    let mut menu = Menu::new();
    menu.add(8001, "Edge gap", false);
    menu.add(8002, "Corners", false);
    menu.add(8006, "Icon size", false);
    menu.add(8004, "Extra icon spacing", false);
    menu.add(8005, "Extra distance", false);
    menu.add(3, "Rename", false);
    menu.layout(1080);
    for row in &menu.rows[2..7] {
        assert_eq!(row.bottom - row.top, 44);
        for x in [20, 128, 236] {
            assert_eq!(menu.hit(x, row.top + 32), row.id);
        }
    }
}

pub fn panel_menu(p: &crate::Panel, undo: bool, removable: bool) -> Menu {
    let mut m = Menu::new();
    if !p.extra.chain || p.extra.chain_bar {
        m.add(8002, "Corner radius", false);
    }
    m.add(8001, "Edge offset", false);
    if p.extra.chain {
        m.add(8006, "Icon size", false);
        let manual = p.extra.daisy && !p.extra.chain_bar && p.extra.ring_manual;
        if manual {
            m.add(8013, "Ring spacing", false);
        } else {
            m.add(8004, "Icon spacing", false);
        }
        m.add(8008, "Icon padding", false);
        if manual {
            m.add(8012, "Outer radius", false);
        } else {
            m.add(8005, "Distance from folder", false);
        }
        if p.extra.daisy && !p.extra.chain_bar {
            m.add(8011, "Rings", false);
        }

    } else if p.extra.kind == 1 {
        m.add(8007, "Gauge / graph size", false);
    } else {
        m.add(8010, "Icon size", false);
        m.add(8009, "Icon spacing", false);
    }
    m.divider();
    if p.extra.chain {
        if p.extra.steam && !p.extra.locked {
            m.add(906, "Rescan Steam shortcuts", false);
        }
        m.add(63, "Daisy Chain", p.extra.daisy);
        if p.extra.daisy && !p.extra.chain_bar {
            m.add(88, "Arrange by hand", p.extra.ring_manual);
        }
        m.add(66, "Launcher  ›", false);
        m.add(65, "Icon names  ›", p.extra.chain_names);
    } else {
        if p.extra.kind == 1 {
            m.add(57, "Monitor theme  ›", false);
        }
        m.add(1, if p.rolled { "Keep open" } else { "Roll up" }, false);
        if p.panel.side == 0 {
            m.add(89, "Open upward", p.panel.up);
        }
        m.add(64, "Hide background", p.extra.clear_body);
        m.add(91, "Show thumbnails", !p.extra.no_thumbs);
        if p.extra.library.is_some() {
            m.add(92, "Hide extensions", p.hide_extensions);
        }
    }
    m.add(3, "Rename fence…", false);
    if !p.extra.chain || p.extra.chain_bar {
        m.add(75, "Title orientation  ›", false);
    }
    m.add(8003, "Lock layout", p.extra.locked);
    if p.tab_count() > 1 {
        m.add(78, "Tabs  ›", false);
    }
    if p.extra.kind == 0 {
        if !p.extra.locked {
            m.add(84, "Pin desktop shortcut…", false);
        }
        m.add(24, "Folders and filters  ›", false);
    }
    if p.extra.kind != 0 {
        m.add(7, "Refresh", false);
    }
    if undo {
        m.add(19, "Undo last removal", false);
    }
    m.divider();
    m.add(21, "Tools and layouts  ›", false);
    if removable && p.tab_count() == 1 {
        m.add(9, "Remove fence…", false);
    }
    m.add(12, "Exit RustyFences", false);
    m
}
pub fn options(p: &crate::Panel, id: i32) -> Menu {
    let mut m = Menu::default();
    match id {
        75 => {
            for (i, name) in [
                "Auto · follow edge",
                "Horizontal",
                "Vertical · left",
                "Vertical · right",
            ]
            .iter()
            .enumerate()
            {
                m.add(80 + i as i32, *name, p.orientation() == i);
            }
        }
        78 => {
            m.add(53, "Switch tab…", false);
            m.add(54, "Detach active tab", false);
        }
        65 => {
            m.add(67, "Hidden", !p.extra.chain_names);
            m.add(
                68,
                "Above icons",
                p.extra.chain_names && p.extra.names_above,
            );
            m.add(
                69,
                "Below icons",
                p.extra.chain_names && !p.extra.names_above,
            );
        }
        57 => {
            for (i, name) in [
                "Trace",
                "Meters",
                "Bars",
                "Tiles",
                "Match fence",
                "Circle gauges",
                "Gauges · Tile colors",
                "Compact gauges",
                "Dashboard",
            ]
            .iter()
            .enumerate()
            {
                if i == 5 {
                    m.divider();
                }
                m.add(100 + i as i32, *name, p.extra.graph == i as u8);
            }
        }
        _ => {}
    }
    m
}
#[test]
fn quick_controls() {
    let mut p = crate::Panel::default();
    for (chain, bar, daisy, kind, expected) in [
        (false, false, false, 0, vec![8002, 8001, 8010, 8009]),
        (false, false, false, 1, vec![8002, 8001, 8007]),
        (true, false, false, 0, vec![8001, 8006, 8004, 8008, 8005]),
        (true, false, true, 0, vec![8001, 8006, 8004, 8008, 8005, 8011]),
        (
            true,
            true,
            true,
            0,
            vec![8002, 8001, 8006, 8004, 8008, 8005],
        ),
    ] {
        p.extra.chain = chain;
        p.extra.chain_bar = bar;
        p.extra.daisy = daisy;
        p.extra.kind = kind;
        p.folder = Some("folder".into());
        p.hidden = vec!["one".into()];
        let mut menu = panel_menu(&p, true, true);
        menu.layout(600);
        assert_eq!(menu.rows[0].id, 13);
        assert_eq!(
            menu.rows[2..]
                .iter()
                .take_while(|r| slider(r.id))
                .map(|r| r.id)
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(
            menu.rows.iter().filter(|r| slider(r.id)).count(),
            expected.len()
        );
        assert_eq!(menu.rows.iter().any(|r| r.id == 75), !chain || bar);
        assert_eq!(menu.rows.iter().any(|r| r.id == 63), chain);
        assert!(menu.height <= 600, "{}", menu.height);
        for r in &menu.rows {
            assert_eq!(menu.hit(21, r.bottom - 1), r.id);
        }
    }
    assert_eq!(options(&p, 75).rows.iter().filter(|e| e.checked).count(), 1);
}
#[test]
fn arranging_by_hand_hides_the_automatic_sliders() {
    let mut p = crate::Panel::default();
    p.extra.chain = true;
    p.extra.daisy = true;
    for manual in [false, true] {
        p.extra.ring_manual = manual;
        let menu = panel_menu(&p, false, false);
        let has = |id: i32| menu.rows.iter().any(|r| r.id == id);
        // The switch is always there, and the sliders that the automatic layout uses are not.
        assert!(has(88));
        assert_eq!(has(8004), !manual);
        assert_eq!(has(8005), !manual);
        assert_eq!(has(8012), manual);
        assert_eq!(has(8013), manual);
        assert!(has(8006) && has(8011));
    }
    p.extra.chain_bar = true;
    assert!(!panel_menu(&p, false, false).rows.iter().any(|r| r.id == 88));
}

#[test]
fn gamepad_extension_toggle_matches_saved_label_setting() {
    let mut p = crate::Panel::default();
    p.extra.library = Some(Default::default());
    let path = std::path::Path::new("Game.v2.url");
    for hide in [false, true] {
        p.hide_extensions = hide;
        let menu = panel_menu(&p, false, false);
        assert_eq!(menu.rows.iter().find(|r| r.id == 92).unwrap().checked, hide);
        assert_eq!(p.display_label(path, false), if hide { "Game.v2" } else { "Game.v2.url" });
    }
    p.set_label(path, "Game v2.0");
    assert_eq!(p.display_label(path, false), "Game v2.0");
}
