use super::*;
use std::cell::Cell;
const SHIFT: i32 = 38;
const W: i32 = 820 + SHIFT;
const H: i32 = 552;
const BG: u32 = 0x1b1b1d;
const RAIL: u32 = 0x161618;
const PANEL: u32 = 0x353537;
const TEXT: u32 = 0xf1f5fb;
const DIM: u32 = 0xb4b4bb;
const BLUE: u32 = 0x79cbff;
const CARD: u32 = 0x272729;
pub const DONE: u32 = WM_APP + 31;
use crate::settings_nav::{matching, PAGES};
thread_local! {static FILTER:Cell<HWND>=const{Cell::new(nil())};static SEARCH:Cell<HWND>=const{Cell::new(nil())};}
#[derive(Default)]
struct Ui {
    query: String,
    link_start: usize,
    link_status: String,
    links: Vec<personal::Entry>,
    reviewing: bool,
    importing: bool,
    wizard: Wizard,
    fonts: fonts::Browser,
    bar: usize,
    page: i32,
    hot: i32,
    drag: i32,
    start: bool,
    all: bool,
    buttons: Vec<(RECT, i32)>,
}
thread_local! {static UI:RefCell<Ui>=RefCell::new(Ui::default());static EDIT:Cell<HWND>=const{Cell::new(nil())};}
unsafe fn round(dc: HDC, r: RECT, c: u32, radius: i32) {
    let brush = CreateSolidBrush(rgb(c));
    let old = SelectObject(dc, brush);
    let pen = SelectObject(dc, GetStockObject(NULL_PEN));
    RoundRect(dc, r.left, r.top, r.right, r.bottom, radius * 2, radius * 2);
    SelectObject(dc, pen);
    SelectObject(dc, old);
    DeleteObject(brush);
}
impl Ui {
    unsafe fn personal_page(&mut self, dc: HDC) {
        let total = self.links.len();
        let count = self.links.iter().filter(|r| r.selected).count();
        label(
            dc,
            "Make shortcuts personal",
            rect(230, 69, 635, 101),
            TEXT,
            true,
            false,
        );
        self.chip(dc, rect(682, 70, 795, 101), 721, "Back", false);
        label(
            dc,
            "Move selected shortcuts from the Public Desktop to your Desktop.",
            rect(230, 105, 795, 129),
            TEXT,
            false,
            false,
        );
        label(
            dc,
            "Other accounts lose these icons. Installed apps stay in place.",
            rect(230, 130, 795, 154),
            TEXT,
            false,
            false,
        );
        label(
            dc,
            "Moves happen immediately. Windows may request approval.",
            rect(230, 155, 795, 179),
            DIM,
            false,
            false,
        );
        if total == 0 {
            label(
                dc,
                "No visible shared shortcuts to move.",
                rect(230, 226, 790, 295),
                DIM,
                false,
                true,
            );
        }
        for i in 0..6 {
            let Some(row) = self.links.get(self.link_start + i) else {
                break;
            };
            let y = 188 + 36 * i as i32;
            let selected = row.selected;
            let conflict = row.conflict;
            let name = row
                .source
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let id = 730 + i as i32;
            let r = rect(223, y, 795, y + 33);
            round(dc, r, if self.hot == id { PANEL } else { CARD }, 5);
            label(
                dc,
                &name,
                rect(264, y, 655, y + 33),
                if conflict { DIM } else { TEXT },
                false,
                false,
            );
            if conflict {
                label(
                    dc,
                    "Name in use",
                    rect(653, y, 787, y + 33),
                    DIM,
                    false,
                    true,
                );
            } else {
                label(
                    dc,
                    if selected { "☑" } else { "☐" },
                    rect(225, y, 264, y + 33),
                    BLUE,
                    true,
                    true,
                );
                self.buttons.push((r, id));
            }
        }
        if total > 0 {
            self.chip(dc, rect(223, 410, 332, 441), 724, "Select all", false);
            self.chip(dc, rect(340, 410, 420, 441), 725, "Clear", false);
            label(
                dc,
                &format!("{count} selected"),
                rect(427, 410, 566, 441),
                DIM,
                false,
                true,
            );
            if self.link_start > 0 {
                self.chip(dc, rect(580, 410, 690, 441), 722, "Previous", false);
            }
            if self.link_start + 6 < total {
                self.chip(dc, rect(700, 410, 795, 441), 723, "Next", false);
            }
        }
        label(
            dc,
            &self.link_status,
            rect(227, 447, 790, 481),
            BLUE,
            false,
            false,
        );
        if count > 0 && !self.importing {
            self.chip(
                dc,
                rect(590, 501, 796, 539),
                726,
                &format!("Move selected ({count})"),
                true,
            );
        }
        self.chip(dc, rect(224, 501, 369, 539), 721, "Back to layouts", false);
    }

    unsafe fn chip(&mut self, dc: HDC, r: RECT, id: i32, s: &str, on: bool) {
        let (bg, fg) = if on {
            (BLUE, RAIL)
        } else if self.hot == id {
            (0x434347, TEXT)
        } else {
            (PANEL, TEXT)
        };
        round(dc, r, bg, 6);
        label(dc, s, r, fg, false, true);
        self.buttons.push((r, id));
    }
    unsafe fn row(&mut self, dc: HDC, y: i32, s: &str, base: i32, names: &[&str], selected: usize) {
        round(dc, rect(220, y - 5, 800, y + 39), CARD, 7);
        if names == ["Off", "On"] {
            let on = selected == 1;
            let id = base + if on { 0 } else { 1 };
            let r = rect(220, y - 5, 800, y + 39);
            if self.hot == id {
                round(dc, r, 0x2e2e31, 7);
            }
            label(dc, s, rect(235, y, 644, y + 34), TEXT, false, false);
            label(
                dc,
                names[selected],
                rect(680, y, 735, y + 34),
                DIM,
                false,
                true,
            );
            round(
                dc,
                rect(739, y + 6, 782, y + 28),
                if on { BLUE } else { 0x707074 },
                11,
            );
            if !on {
                round(dc, rect(740, y + 7, 781, y + 27), PANEL, 10);
            }
            let x = if on { 765 } else { 744 };
            round(
                dc,
                rect(x, y + 10, x + 14, y + 24),
                if on { RAIL } else { TEXT },
                7,
            );
            self.buttons.push((r, id));
            return;
        }
        label(dc, s, rect(231, y, 428, y + 34), TEXT, false, false);
        let width = 366 / names.len() as i32;
        for (i, name) in names.iter().enumerate() {
            let x = 430 + i as i32 * width;
            self.chip(
                dc,
                rect(x, y, x + width - 5, y + 34),
                base + i as i32,
                name,
                selected == i,
            );
        }
    }
    unsafe fn slider(
        &mut self,
        dc: HDC,
        y: i32,
        s: &str,
        id: i32,
        value: u64,
        max: u64,
        unit: &str,
    ) {
        if self.page != 0 {
            round(dc, rect(220, y - 19, 800, y + 19), CARD, 7);
        }
        label(dc, s, rect(230, y - 17, 427, y + 17), TEXT, false, false);
        let x = 439 + (value * 268 / max) as i32;
        round(dc, rect(439, y - 2, 708, y + 3), 0x545458, 2);
        if x > 440 {
            round(dc, rect(439, y - 2, x, y + 3), BLUE, 2);
        }
        if id == 213 {
            fill(dc, rect(546, y - 6, 548, y + 7), TEXT);
        }
        let r = if self.hot == id || self.drag == id {
            9
        } else {
            7
        };
        round(dc, rect(x - r, y - r, x + r + 1, y + r + 1), BLUE, r);
        label(
            dc,
            &format!(
                "{}{}",
                value as i64
                    - if id == 213 {
                        64
                    } else if id == 215 {
                        -68
                    } else {
                        0
                    },
                unit
            ),
            rect(718, y - 17, 798, y + 17),
            BLUE,
            false,
            true,
        );
        self.buttons.push((rect(428, y - 17, 719, y + 17), id));
    }
    unsafe fn paint(&mut self, dc: HDC, s: &State) {
        let p = &s.p;
        let src = sync::current();
        let c = p.colors(src);
        self.buttons.clear();
        fill(dc, rect(0, 0, W, H), BG);
        fill(dc, rect(0, 0, 238, H), RAIL);
        fill(dc, rect(237, 0, 238, H), 0x333335);
        font_label(
            dc,
            "\u{E713}",
            rect(14, 10, 47, 46),
            BLUE,
            true,
            true,
            "Segoe MDL2 Assets",
        );
        label(dc, "Settings", rect(52, 10, 220, 46), TEXT, true, false);
        round(dc, rect(13, 53, 224, 86), CARD, 6);
        font_label(
            dc,
            "\u{E721}",
            rect(15, 54, 46, 85),
            DIM,
            false,
            true,
            "Segoe MDL2 Assets",
        );
        if self.query.is_empty() {
            label(
                dc,
                "Search settings",
                rect(51, 54, 215, 85),
                DIM,
                false,
                false,
            );
        }
        for (i, page) in matching(&self.query).into_iter().enumerate() {
            let y = 100 + i as i32 * 32;
            let r = rect(9, y, 228, y + 31);
            let active = self.page == page;
            if active || self.hot == 400 + page {
                round(dc, r, if active { 0x313135 } else { CARD }, 6);
            }
            if active {
                round(dc, rect(10, y + 9, 13, y + 27), BLUE, 2);
            }
            let icon = [
                "\u{E790}", "\u{ECA5}", "\u{E768}", "\u{E8B7}", "\u{E771}", "\u{E8D2}", "\u{E921}",
                "\u{E7F4}", "\u{E8B8}", "\u{E72E}", "\u{E9F9}", "\u{E895}",
            ][page as usize];
            font_label(
                dc,
                icon,
                rect(17, y, 49, y + 31),
                if active { BLUE } else { DIM },
                false,
                true,
                "Segoe MDL2 Assets",
            );
            label(
                dc,
                PAGES[page as usize],
                rect(54, y, 226, y + 36),
                TEXT,
                false,
                false,
            );
            self.buttons.push((r, 400 + page));
        }
        if self.buttons.is_empty() {
            label(
                dc,
                "No matching settings",
                rect(20, 103, 227, 143),
                DIM,
                false,
                false,
            );
        }
        fill(dc, rect(15, 489, 221, 490), PANEL);
        label(
            dc,
            "RustyFences    0.41",
            rect(22, 501, 224, 540),
            DIM,
            false,
            false,
        );
        let split = self.buttons.len();
        SetViewportOrgEx(dc, SHIFT, 0, nil());
        label(
            dc,
            PAGES[self.page as usize],
            rect(230, 14, 470, 56),
            TEXT,
            true,
            false,
        );
        let name = if p.extra.locked {
            format!("{}  (locked)", p.title)
        } else {
            p.title.clone()
        };
        label(dc, &name, rect(472, 16, 792, 54), DIM, false, true);
        fill(dc, rect(230, 62, 792, 63), PANEL);
        match self.page {
            11 => {
                round(dc, rect(220, 84, 800, 238), CARD, 9);
                label(
                    dc,
                    concat!(
                        "RustyFences   ",
                        env!("CARGO_PKG_VERSION"),
                        "    ·    Windows x64"
                    ),
                    rect(238, 96, 780, 128),
                    TEXT,
                    true,
                    false,
                );
                let status = updates::status();
                label(dc, &status, rect(238, 133, 791, 166), BLUE, false, false);
                self.chip(
                    dc,
                    rect(238, 180, 468, 218),
                    700,
                    if updates::ready() {
                        "Restart & install"
                    } else {
                        "Check for updates"
                    },
                    true,
                );
                self.chip(
                    dc,
                    rect(478, 180, 781, 218),
                    701,
                    "Release notes on GitHub",
                    false,
                );
                self.row(
                    dc,
                    255,
                    "Automatic updates",
                    702,
                    &["Off", "On"],
                    updates::enabled() as usize,
                );
                // Which build line to follow. Choosing one installs its latest build, even if
                // that is older than the one running, so a beta can always be undone.
                round(dc, rect(220, 305, 800, 349), CARD, 7);
                label(dc, "Update channel", rect(235, 310, 450, 344), TEXT, false, false);
                use crate::release::Channel;
                let channel = updates::channel();
                self.chip(dc, rect(450, 311, 555, 343), 705, "Stable", channel == Channel::Stable);
                self.chip(dc, rect(563, 311, 668, 343), 706, "Beta", channel == Channel::Beta);
                self.chip(dc, rect(676, 311, 784, 343), 707, "Testing", channel == Channel::Testing);
                label(
                    dc,
                    &match channel {
                        Channel::Testing => "Testing builds are experimental. Choose Beta or Stable to return.".to_string(),
                        Channel::Beta => "Beta builds contain features still being tested. Choose Testing for experimental previews.".to_string(),
                        Channel::Stable => updates::notes(),
                    },
                    rect(230, 356, 792, 394),
                    DIM,
                    false,
                    false,
                );
                label(
                    dc,
                    "RustyFiles",
                    rect(230, 410, 507, 438),
                    TEXT,
                    true,
                    false,
                );
                label(
                    dc,
                    &rusty::find()
                        .map(|p| p.display().to_string())
                        .unwrap_or("Auto-detect running RustyFiles".into()),
                    rect(231, 445, 600, 482),
                    DIM,
                    false,
                    false,
                );
                self.chip(dc, rect(610, 445, 791, 482), 704, "Set EXE path…", false);
            }
            10 => self.emulators(dc, p),
            9 => {
                self.row(
                    dc,
                    90,
                    "Lock this fence",
                    207,
                    &["Off", "On"],
                    p.extra.locked as usize,
                );
                for (i, text) in [
                    if p.extra.locked {
                        "LOCKED. This fence stays where it is."
                    } else {
                        "Unlocked. This fence can be moved and resized."
                    },
                    "Locking stops accidental dragging, dropping and resizing.",
                    "Right-click menu actions still work.",
                    "Press Save to keep the change.",
                ]
                .into_iter()
                .enumerate()
                {
                    let y = 150 + i as i32 * 34;
                    let color = if i == 0 { TEXT } else { DIM };
                    label(dc, text, rect(230, y, 796, y + 30), color, i == 0, false);
                }
            }
            8 if self.reviewing => self.personal_page(dc),
            8 => {
                label(
                    dc,
                    "All fences on this desktop",
                    rect(230, 76, 790, 107),
                    TEXT,
                    true,
                    false,
                );
                for (i, (icon, name, hint, button)) in [
                    (
                        "\u{E74E}",
                        "Save profile",
                        "Save layout, roll modes, filters and settings.",
                        "Save as…",
                    ),
                    (
                        "\u{E8E5}",
                        "Load profile",
                        "Choose a saved Gaming, Work or General layout.",
                        "Load…",
                    ),
                    (
                        "\u{E8B7}",
                        "Shared shortcuts",
                        "Move shortcuts to your personal Desktop.",
                        "Review…",
                    ),
                    (
                        "\u{E81C}",
                        "Restore backup",
                        "Choose a backup or undo the last restore.",
                        "Restore…",
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let y = 110 + i as i32 * 80;
                    round(dc, rect(222, y, 800, y + 78), CARD, 8);
                    font_label(
                        dc,
                        icon,
                        rect(230, y, 270, y + 78),
                        BLUE,
                        true,
                        true,
                        "Segoe MDL2 Assets",
                    );
                    label(dc, name, rect(275, y + 10, 650, y + 37), TEXT, true, false);
                    label(dc, hint, rect(275, y + 36, 655, y + 65), DIM, false, false);
                    self.chip(
                        dc,
                        rect(662, y + 21, 786, y + 57),
                        [260, 261, 720, 262][i],
                        button,
                        false,
                    );
                }
                label(
                    dc,
                    "Profiles save immediately, including the current fence preview.",
                    rect(230, 430, 794, 455),
                    DIM,
                    false,
                    false,
                );
                label(
                    dc,
                    "Restoring replaces the desktop layout and closes Settings.",
                    rect(230, 455, 794, 481),
                    DIM,
                    false,
                    false,
                );
            }

            7 => {
                if !p.extra.chain || p.extra.chain_bar {
                    self.row(
                        dc,
                        86,
                        "Title orientation",
                        200,
                        &["Auto", "Horizontal", "Left", "Right"],
                        p.orientation(),
                    );
                    label(
                        dc,
                        "Left and Right stack the title vertically and open toward the center.",
                        rect(230, 131, 796, 166),
                        DIM,
                        false,
                        false,
                    );
                    label(
                        dc,
                        "Auto follows the edge you snap to.",
                        rect(230, 167, 796, 203),
                        DIM,
                        false,
                        false,
                    );
                } else {
                    label(
                        dc,
                        "Switch to a collapsed bar to show a title.",
                        rect(230, 86, 796, 133),
                        DIM,
                        false,
                        false,
                    );
                }
                self.row(
                    dc,
                    235,
                    "Move snapped group",
                    205,
                    &["Off", "On"],
                    p.extra.group as usize,
                );
                self.row(
                    dc,
                    284,
                    "Fade when idle",
                    209,
                    &["Off", "On"],
                    p.extra.fade as usize,
                );
                self.slider(
                    dc,
                    356,
                    "Screen edge gap",
                    213,
                    (p.extra.edge_gap + 64) as u64,
                    160,
                    " px",
                );
                self.slider(
                    dc,
                    405,
                    "Vertical text size",
                    211,
                    p.panel.size() as u64,
                    32,
                    " px",
                );
                self.slider(
                    dc,
                    450,
                    "Letter spacing",
                    212,
                    p.panel.letter_gap.min(12) as u64,
                    12,
                    " px",
                );
            }
            6 => {
                let count = p.panel.bars.len();
                self.chip(dc, rect(230, 78, 407, 114), 220, "+  Horizontal", false);
                self.chip(dc, rect(417, 78, 592, 114), 221, "+  Vertical", false);
                if count == 0 {
                    label(
                        dc,
                        "Add a divider to this fence",
                        rect(228, 199, 793, 241),
                        TEXT,
                        true,
                        true,
                    );
                    label(
                        dc,
                        "Adjust its size and position on the desktop as you go.",
                        rect(228, 242, 793, 276),
                        DIM,
                        false,
                        true,
                    );
                } else {
                    self.bar = self.bar.min(count - 1);
                    self.chip(dc, rect(605, 78, 793, 114), 222, "Remove selected", false);
                    self.chip(dc, rect(230, 128, 319, 160), 223, "‹", false);
                    self.chip(dc, rect(328, 128, 417, 160), 224, "›", false);
                    label(
                        dc,
                        &format!("Divider {} of {}", self.bar + 1, count),
                        rect(442, 128, 792, 160),
                        BLUE,
                        false,
                        false,
                    );
                    let d = &p.panel.bars[self.bar];
                    for (i, (t, v, max)) in [
                        ("Width", d.w, p.w),
                        ("Height", d.h, p.h - HEADER),
                        ("From left", d.x, p.w - 1),
                        ("From top", d.y, p.h - HEADER - 1),
                        ("Corner radius", d.radius, 100),
                        ("Transparency", d.fade as i32, 95),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        self.slider(
                            dc,
                            191 + 42 * i as i32,
                            t,
                            230 + i as i32,
                            v.min(max) as u64,
                            max as u64,
                            if i == 5 { "%" } else { " px" },
                        );
                    }
                    label(dc, "Color", rect(230, 437, 415, 473), TEXT, false, false);
                    self.chip(
                        dc,
                        rect(430, 437, 649, 473),
                        115,
                        &format!("#{:06X}", d.color),
                        false,
                    );
                    round(dc, rect(447, 444, 469, 466), d.color, 5);
                    self.chip(dc, rect(658, 437, 793, 473), 135, "⊕  Pick", false);
                }
            }
            5 => {
                for (i, (t, f)) in [
                    ("Fence name", &p.panel.title_font),
                    ("Icon labels", &p.panel.icon_font),
                ]
                .into_iter()
                .enumerate()
                {
                    let x = 230 + i as i32 * 286;
                    self.chip(
                        dc,
                        rect(x, 76, x + 276, 113),
                        240 + i as i32,
                        &format!("{}   ·   {}", t, fonts::name(f)),
                        self.fonts.icons == (i == 1),
                    );
                }
                self.chip(
                    dc,
                    rect(230, 124, 386, 157),
                    242,
                    "Installed",
                    !self.fonts.web,
                );
                self.chip(dc, rect(394, 124, 546, 157), 243, "Online", self.fonts.web);
                self.chip(dc, rect(556, 124, 792, 157), 244, "Restore Segoe UI", false);
                label(
                    dc,
                    "Search fonts",
                    rect(230, 164, 365, 202),
                    DIM,
                    false,
                    false,
                );
                for i in 0..5 {
                    let idx = self.fonts.offset + i;
                    let Some((family, _)) = self.fonts.entries.get(idx) else {
                        break;
                    };
                    let local = !self.fonts.web || self.fonts.ready(family);
                    let y = 210 + i as i32 * 39;
                    let id = 250 + i as i32;
                    let r = rect(230, y, 792, y + 36);
                    let chosen = family
                        == fonts::name(if self.fonts.icons {
                            &p.panel.icon_font
                        } else {
                            &p.panel.title_font
                        });
                    round(
                        dc,
                        r,
                        if self.hot == id || chosen {
                            0x243f54
                        } else {
                            CARD
                        },
                        6,
                    );
                    font_label(
                        dc,
                        family,
                        rect(244, y, 650, y + 36),
                        TEXT,
                        true,
                        false,
                        if local { family } else { "" },
                    );
                    label(
                        dc,
                        if chosen {
                            "Selected"
                        } else if local {
                            "Apply"
                        } else {
                            if self.fonts.loading(family) { "Loading…" } else { "Load" }
                        },
                        rect(654, y, 785, y + 36),
                        BLUE,
                        false,
                        true,
                    );
                    self.buttons.push((r, id));
                }
                self.chip(dc, rect(230, 413, 334, 444), 245, "‹  Previous", false);
                self.chip(dc, rect(688, 413, 792, 444), 246, "Next  ›", false);
                let n = self.fonts.entries.len();
                label(
                    dc,
                    &format!(
                        "{} – {}   of   {}",
                        (self.fonts.offset + 1).min(n),
                        (self.fonts.offset + 5).min(n),
                        n
                    ),
                    rect(335, 413, 685, 444),
                    DIM,
                    false,
                    true,
                );
                label(
                    dc,
                    if self.fonts.message.is_empty() {
                        "Online fonts preview automatically. Select a font to keep it."
                    } else {
                        &self.fonts.message
                    },
                    rect(230, 449, 794, 483),
                    DIM,
                    false,
                    false,
                );
            }

            0 => {
                label(
                    dc,
                    "Click a swatch to edit it or use Pick to sample any visible window.",
                    rect(230, 72, 795, 100),
                    DIM,
                    false,
                    false,
                );
                for (i, (name, id, color, slider, amount)) in [
                    (
                        "Folder name",
                        114,
                        p.title_color(c),
                        105,
                        p.opt.name_transparency,
                    ),
                    ("Title bar", 110, c.bar, 100, c.head),
                    (
                        "Fence interior",
                        111,
                        c.bg,
                        101,
                        if p.extra.clear_body { 100 } else { c.body },
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let y = 112 + 108 * i as i32;
                    round(dc, rect(226, y, 796, y + 98), CARD, 12);
                    label(dc, name, rect(244, y + 6, 500, y + 49), TEXT, true, false);
                    let r = rect(534, y + 9, 672, y + 45);
                    round(dc, r, if self.hot == id { 0x464649 } else { PANEL }, 7);
                    round(dc, rect(545, y + 16, 567, y + 38), DIM, 5);
                    round(dc, rect(546, y + 17, 566, y + 37), color, 4);
                    label(
                        dc,
                        &format!("#{:06X}", color),
                        rect(572, y + 9, 665, y + 45),
                        TEXT,
                        false,
                        true,
                    );
                    self.buttons.push((r, id));
                    let pick = id + 20;
                    self.chip(dc, rect(681, y + 9, 781, y + 45), pick, "⊕   Pick", false);
                    self.slider(
                        dc,
                        y + 70,
                        "    Transparency",
                        slider,
                        amount as u64,
                        if slider == 100 { 95 } else { 100 },
                        "%",
                    );
                }
                self.chip(
                    dc,
                    rect(228, 440, 420, 476),
                    43,
                    "Use theme name color",
                    p.opt.name_color.is_none(),
                );
                self.chip(
                    dc,
                    rect(429, 440, 597, 476),
                    51,
                    "Black interior",
                    p.black_body,
                );
                self.chip(dc, rect(606, 440, 793, 476), 14, "Browse themes  ›", false);
            }
            4 => {
                self.row(
                    dc,
                    79,
                    "Theme source",
                    20,
                    &["Local", "Windows", "RustyFiles"],
                    p.opt.source as usize,
                );
                let hint = match p.opt.source {
                    1 => "Tracks Windows mode, accent and transparency effects.",
                    2 if src.rusty.is_none() => {
                        "RustyFiles settings unavailable. Using Windows until detected."
                    }
                    2 => "Tracks RustyFiles colors. Glass transparency is approximated.",
                    _ if p.opt.snapshot.is_some() => {
                        "Saved color copy. Select a preset below to replace it."
                    }
                    _ => "Pick a palette, or follow another theme and save a copy.",
                };
                label(dc, hint, rect(230, 116, 795, 145), DIM, false, false);
                for (i, t) in THEMES.iter().enumerate() {
                    let x = 230 + (i as i32 % 3) * 190;
                    let y = 155 + (i as i32 / 3) * 48;
                    let r = rect(x, y, x + 182, y + 41);
                    let active = !p.panel.glass
                        && p.opt.source == 0
                        && p.opt.snapshot.is_none()
                        && p.theme == i;
                    round(
                        dc,
                        r,
                        if active {
                            BLUE
                        } else if self.hot == 30 + i as i32 {
                            DIM
                        } else {
                            PANEL
                        },
                        9,
                    );
                    round(dc, rect(x + 1, y + 1, x + 181, y + 40), t.2, 8);
                    round(dc, rect(x + 12, y + 13, x + 27, y + 28), t.3, 8);
                    label(dc, t.0, rect(x + 36, y, x + 148, y + 41), t.4, false, false);
                    if active {
                        label(dc, "✓", rect(x + 147, y, x + 178, y + 41), t.3, true, true)
                    }
                    self.buttons.push((r, 30 + i as i32));
                }
                if p.opt.source == 0 {
                    self.chip(
                        dc,
                        rect(230, 258, 606, 291),
                        36,
                        "Clear Glass    ·    Adaptive tint",
                        p.panel.glass,
                    );
                } else {
                    self.chip(dc, rect(230, 258, 405, 291), 40, "Copy current look", false);
                    self.chip(
                        dc,
                        rect(415, 258, 605, 291),
                        41,
                        if p.opt.follow_alpha {
                            "✓  Follow transparency"
                        } else {
                            "Follow transparency"
                        },
                        p.opt.follow_alpha,
                    );
                }
                self.chip(
                    dc,
                    rect(615, 258, 792, 291),
                    42,
                    "Accent on title",
                    p.opt.accent_title,
                );
                self.row(
                    dc,
                    315,
                    "Dropdown fill",
                    284,
                    &["Theme", "Pure black", "Off"],
                    if p.extra.clear_body {
                        2
                    } else {
                        p.black_body as usize
                    },
                );
                for (i, (name, color)) in [("Accent", c.accent), ("Icon labels", c.fg)]
                    .into_iter()
                    .enumerate()
                {
                    let y = 373 + i as i32 * 55;
                    label(dc, name, rect(230, y, 421, y + 35), TEXT, false, false);
                    let r = rect(430, y, 665, y + 35);
                    let id = 112 + i as i32;
                    self.chip(dc, r, id, &format!("#{:06X}", color), false);
                    round(dc, rect(447, y + 7, 468, y + 28), color, 4);
                    self.chip(dc, rect(676, y, 792, y + 35), id + 20, "⊕   Pick", false);
                }
            }
            1 => {
                self.row(
                    dc,
                    84,
                    "Title alignment",
                    52,
                    &["Left", "Center"],
                    p.centered as usize,
                );
                self.slider(dc, 158, "Corner radius", 214, p.radius as u64, 22, " px");
                self.row(
                    dc,
                    198,
                    "Icon size (px)",
                    60,
                    &["32", "48", "64", "96", "128"],
                    items::SIZES.iter().position(|v| *v == p.size).unwrap_or(2),
                );
                self.row(
                    dc,
                    255,
                    "Spacing",
                    65,
                    &["Tight", "Regular", "Roomy"],
                    if p.opt.spacing < 0 {
                        0
                    } else if p.opt.spacing > 0 {
                        2
                    } else {
                        1
                    },
                );
                self.row(
                    dc,
                    312,
                    "Icon labels",
                    68,
                    &["Hide", "Show"],
                    p.opt.names as usize,
                );
                self.row(
                    dc,
                    369,
                    "File extensions",
                    70,
                    &["Show", "Hide"],
                    p.hide_extensions as usize,
                );
                label(
                    dc,
                    "Changes appear directly on the selected fence.",
                    rect(230, 425, 792, 467),
                    DIM,
                    false,
                    false,
                );
            }
            2 => {
                self.row(
                    dc,
                    83,
                    "Fence behavior",
                    72,
                    &["Keep open", "Roll up", "Hover"],
                    if p.hover {
                        2
                    } else if p.rolled {
                        1
                    } else {
                        0
                    },
                );
                self.slider(dc, 158, "Open delay", 102, p.opt.delay, 1500, " ms");
                self.slider(dc, 211, "Close delay", 103, p.opt.close, 2000, " ms");
                self.slider(dc, 264, "Roll duration", 104, p.opt.speed, 600, " ms");
                self.row(
                    dc,
                    308,
                    "Icon lift on hover",
                    75,
                    &["Off", "On"],
                    p.opt.hover_pop as usize,
                );
                self.row(
                    dc,
                    363,
                    "Snap to edges & fences",
                    77,
                    &["Off", "On"],
                    p.opt.snap as usize,
                );
                self.chip(dc, rect(230, 427, 420, 462), 79, "Preview roll", false);
                label(
                    dc,
                    "Hold Shift while dragging to ignore snapping.",
                    rect(433, 427, 792, 462),
                    DIM,
                    false,
                    false,
                );
            }
            _ => {
                label(
                    dc,
                    "Fence name",
                    rect(230, 85, 424, 119),
                    TEXT,
                    false,
                    false,
                );
                if p.extra.kind == 0 {
                    label(
                        dc,
                        "Linked folder",
                        rect(230, 146, 790, 174),
                        DIM,
                        false,
                        false,
                    );
                    label(
                        dc,
                        &p.folder
                            .as_ref()
                            .map(|v| v.display().to_string())
                            .unwrap_or_else(|| "Pins only".into()),
                        rect(230, 174, 792, 207),
                        TEXT,
                        false,
                        false,
                    );
                    self.chip(dc, rect(230, 213, 410, 249), 80, "Choose folder…", false);
                    self.chip(dc, rect(420, 213, 584, 249), 81, "Unlink folder", false);
                    self.chip(dc, rect(594, 213, 792, 249), 82, "Show hidden items", false);
                } else if p.extra.kind == crate::loot::KIND {
                    label(dc, "RustyLoot settings are in the gear on the fence.", rect(230, 150, 790, 208), DIM, false, false);
                } else {
                    self.row(
                        dc,
                        150,
                        "Monitor style",
                        270,
                        &["Trace", "Meters", "Bars", "Tiles", "Match"],
                        p.extra.graph as usize,
                    );
                    self.row(
                        dc,
                        202,
                        "Circle gauges",
                        360,
                        &["Accent", "Tiles", "Compact", "Dashboard"],
                        p.extra.graph.wrapping_sub(5) as usize,
                    );
                    label(
                        dc,
                        "Drag gauges to reorder. Scroll for more drives.",
                        rect(230, 242, 795, 279),
                        DIM,
                        false,
                        false,
                    );
                }
                self.row(
                    dc,
                    291,
                    "Start with Windows",
                    84,
                    &["Off", "On"],
                    self.start as usize,
                );
                label(
                    dc,
                    "Startup applies to this Windows account.",
                    rect(230, 328, 792, 362),
                    DIM,
                    false,
                    false,
                );
                if p.extra.kind == 1 {
                    self.slider(
                        dc,
                        390,
                        "Gauge / graph size",
                        215,
                        (dashboard::size(p) - 68) as u64,
                        132,
                        " px",
                    );
                }
                if p.extra.kind == 0 && p.tab_count() == 1 {
                    self.row(
                        dc,
                        372,
                        "RustyFence · ChainLink",
                        280,
                        &["Off", "Icon", "Collapsed bar"],
                        if p.extra.chain {
                            1 + p.extra.chain_bar as usize
                        } else {
                            0
                        },
                    );
                    if p.extra.chain {
                        self.chip(
                            dc,
                            rect(230, 428, 443, 464),
                            283,
                            "Game Launchers",
                            p.extra.gaming,
                        );
                        self.chip(
                            dc,
                            rect(451, 428, 627, 464),
                            276,
                            "Custom icon…",
                            !p.extra.gaming && p.extra.trigger.is_some(),
                        );
                        self.chip(
                            dc,
                            rect(635, 428, 787, 464),
                            277,
                            "Default",
                            !p.extra.gaming && p.extra.trigger.is_none(),
                        );
                    } else {
                        self.row(
                            dc,
                            427,
                            "Folders as ChainLinks",
                            278,
                            &["Off", "On"],
                            p.extra.expand_folders as usize,
                        );
                    }
                }
            }
        }
        fill(dc, rect(200, 489, W, 490), 0x39393b);
        if self.page == 8 && self.reviewing {
            // The review page has an explicit move action.
        } else if self.page == 11 {
            self.chip(dc, rect(690, 503, 795, 539), 93, "Done", true);
        } else if self.page == 10 {
            label(
                dc,
                "Use the blue button above to save your emulator choices.",
                rect(223, 498, 680, 545),
                DIM,
                false,
                false,
            );
            self.chip(dc, rect(690, 503, 795, 539), 92, "Cancel", false);
        } else {
            self.chip(dc, rect(222, 503, 337, 539), 90, "Reset style", false);
            self.chip(
                dc,
                rect(348, 503, 555, 539),
                91,
                if self.all {
                    "✓  Style all fences"
                } else {
                    "Apply style to all"
                },
                self.all,
            );
            self.chip(dc, rect(581, 503, 678, 539), 92, "Cancel", false);
            self.chip(dc, rect(690, 503, 795, 539), 93, "Save", true);
        }
        for (r, _) in &mut self.buttons[split..] {
            r.left += SHIFT;
            r.right += SHIFT;
        }
        SetViewportOrgEx(dc, 0, 0, nil());
    }
    fn hit(&self, x: i32, y: i32) -> i32 {
        self.buttons
            .iter()
            .rev()
            .find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
            .map_or(0, |(_, id)| *id)
    }
}
unsafe fn redraw(win: HWND, h: HWND) {
    apply(h);
    InvalidateRect(h, null(), 0);
    UpdateWindow(h);
    InvalidateRect(win, null(), 0);
}
pub(super) fn preview_startup() -> Option<bool> {
    WINDOWS.with(|v| v.borrow().iter().any(|(_,s)| s.saved_style.is_some()))
        .then(|| UI.with(|u| u.borrow().start))
}
unsafe fn title(h: HWND) {
    let e = EDIT.with(Cell::get);
    if e.is_null() {
        return;
    }
    let mut buf = [0u16; 128];
    let count = GetWindowTextW(e, buf.as_mut_ptr(), 128);
    state(h, |s| {
        s.p.rename(&String::from_utf16_lossy(&buf[..count as usize]))
    });
}
thread_local! {static DEMO:Cell<u64>=const{Cell::new(0)};}
unsafe fn select_font(h: HWND, name: String, icons: bool) {
    state(h, |s| {
        if icons {
            s.p.panel.icon_font = name
        } else {
            s.p.panel.title_font = name
        }
    });
}
unsafe fn change(win: HWND, h: HWND, id: i32, x: i32) {
    if id == 0 || UI.with(|u| u.borrow().importing) {
        return;
    }
    if (720..=735).contains(&id) {
        if id == 726 {
            let chosen = UI.with(|u| {
                let mut u = u.borrow_mut();
                u.importing = true;
                u.links.clone()
            });
            let status = personal::import(win, &chosen);
            let links = personal::entries();
            UI.with(|u| {
                let mut u = u.borrow_mut();
                u.links = links;
                u.link_status = status;
                u.link_start = 0;
                u.importing = false;
                for v in &mut u.links {
                    v.selected = false;
                }
            });
        } else {
            UI.with(|u| {
                let mut u = u.borrow_mut();
                match id {
                    720 => {
                        u.reviewing = true;
                        u.links = personal::entries();
                        u.link_status.clear();
                        u.link_start = 0;
                    }
                    721 => u.reviewing = false,
                    722 => u.link_start = u.link_start.saturating_sub(6),
                    723 if u.link_start + 6 < u.links.len() => u.link_start += 6,
                    724 | 725 => {
                        for row in &mut u.links {
                            row.selected = id == 724 && !row.conflict;
                        }
                    }
                    730..=735 => {
                        let index = u.link_start + (id - 730) as usize;
                        if let Some(row) = u.links.get_mut(index) {
                            if !row.conflict {
                                row.selected = !row.selected;
                            }
                        }
                    }
                    _ => {}
                }
            });
        }
        InvalidateRect(win, null(), 0);
        return;
    }
    if (700..=707).contains(&id) {
        match id {
            700 => {
                if updates::ready() {
                    updates::restart()
                } else {
                    updates::start("check")
                }
            }
            701 => updates::website(win),
            702 | 703 => updates::toggle(),
            705 => updates::switch_to(crate::release::Channel::Stable),
            706 => updates::switch_to(crate::release::Channel::Beta),
            707 => updates::switch_to(crate::release::Channel::Testing),
            _ => {
                rusty::configure(win);
            }
        }
        InvalidateRect(win, null(), 0);
        return;
    }
    if (500..=614).contains(&id) {
        wizard_action(win, h, id);
        InvalidateRect(win, null(), 0);
        return;
    }
    if (260..=262).contains(&id) {
        if id == 260 { title(h); }
        tools::profile(win, id - 150);
        return;
    }
    if id == 92 || id == 93 {
        PostMessageW(win, DONE, (id == 93) as usize, 0);
        return;
    }
    if id == 410 && UI.with(|u| u.borrow().wizard.previews.is_empty()) {
        let rows = UI.with(|u| u.borrow().wizard.rows.clone());
        let previews = rows.iter().map(|r| preview(&r.art)).collect();
        UI.with(|u| u.borrow_mut().wizard.previews = previews);
    }
    if (400..412).contains(&id) {
        UI.with(|c| c.borrow_mut().page = id - 400);
        let edit = EDIT.with(Cell::get);
        if !edit.is_null() {
            ShowWindow(edit, if id == 403 { SW_SHOW } else { SW_HIDE });
        }
        let find = SEARCH.with(Cell::get);
        ShowWindow(find, if id == 405 { SW_SHOW } else { SW_HIDE });
        SetFocus(if id == 405 { find } else { win });
    }
    if (240..=254).contains(&id) {
        let choice = UI.with(|c| {
            let mut u = c.borrow_mut();
            let f = &mut u.fonts;
            match id {
                240 | 241 => f.icons = id == 241,
                242 | 243 => {
                    f.web = id == 243;
                    f.filter()
                }
                244 => {f.cancel();return Some((String::new(), f.icons))},
                245 | 246 => f.step(if id == 245 { -1 } else { 1 }),
                250..=254 => return f.choose((id - 250) as usize),
                _ => {}
            }
            None
        });
        if let Some((name, icons)) = choice {
            select_font(h, name, icons);
        }
        redraw(win, h);
        return;
    }
    let bar = UI.with(|c| c.borrow().bar);
    if (110..=115).contains(&id) || (130..=135).contains(&id) {
        let sample = id >= 130;
        let id = if sample { id - 20 } else { id };
        use windows_sys::Win32::UI::Controls::Dialogs::*;
        let palette = state(h, |s| s.p.colors(sync::current()));
        let mut picker: CHOOSECOLORW = zeroed();
        let mut custom = [0xffffffu32; 16];
        for (i, t) in THEMES.iter().enumerate() {
            custom[i] = rgb(t.3)
        }
        picker.lStructSize = size_of::<CHOOSECOLORW>() as u32;
        picker.hwndOwner = win;
        picker.lpCustColors = custom.as_mut_ptr();
        picker.Flags = CC_FULLOPEN | CC_RGBINIT;
        picker.rgbResult = rgb([
            palette.bar,
            palette.bg,
            palette.accent,
            palette.fg,
            state(h, |s| s.p.title_color(palette)),
            state(h, |s| s.p.panel.bars.get(bar).map_or(0, |d| d.color)),
        ][(id - 110) as usize]);
        let choice = if sample {
            pipette::pick(win)
        } else if ChooseColorW(&mut picker) != 0 {
            Some(rgb(picker.rgbResult))
        } else {
            None
        };
        if let Some(color) = choice {
            state(h, |s| {
                let p = &mut s.p;
                if id == 115 {
                    if let Some(d) = p.panel.bars.get_mut(bar) {
                        d.color = color;
                    }
                    return;
                }
                if id == 114 {
                    p.opt.name_color = Some(color);
                    return;
                }
                p.freeze(sync::current());
                p.panel.glass = false;
                if let Some(c) = &mut p.opt.snapshot {
                    match id {
                        110 => c.bar = color,
                        111 => {
                            p.black_body = false;
                            c.bg = color
                        }
                        112 => c.accent = color,
                        _ => c.fg = color,
                    }
                }
            });
            redraw(win, h);
        }
        return;
    }
    if id == 79 {
        DEMO.with(|c| c.set(GetTickCount64()));
        SetTimer(win, 7, 16, None);
        return;
    }
    if id == 91 {
        UI.with(|c| {
            let mut u = c.borrow_mut();
            u.all = !u.all;
        });
    }
    if (84..86).contains(&id) {
        UI.with(|c| c.borrow_mut().start = id == 85);
    }
    let folder = if id == 80 { choose(win) } else { None };
    let art = if id == 276 {
        tools::choose_art(win)
    } else {
        None
    };
    let src = sync::current();
    state(h, |s| {
        let p = &mut s.p;
        let scaled = |max: u64| ((x - SHIFT - 439).clamp(0, 268) as u64 * max + 134) / 268;
        if matches!(id, 21 | 22 | 30..=35) && p.panel.glass {
            p.panel.glass = false;
            p.extra.acrylic = false;
            p.transparency = 10;
            p.body_transparency = Some(20);
        }
        match id {
            36 => {
                p.panel.glass = true;
                p.extra.acrylic = true;
                p.black_body = false;
                p.opt.snapshot = None;
                p.opt.name_color = None;
                p.opt.accent_title = false;
                p.transparency = 72;
                p.body_transparency = Some(72);
                p.radius = 16;
            }
            200..=203 => {
                let mut r = zeroed();
                GetWindowRect(h, &mut r);
                let a = motion::inset(work(&r), chain::effective_gap(p));
                p.orient((id - 200) as usize, a);
            }
            360..=363 => {
                p.extra.graph = (id - 355) as u8;
                p.extra.graph_size = 0;
                s.widget.offset = 0;
            }
            270..=274 => {
                p.extra.graph = (id - 270) as u8;
                p.extra.graph_size = 0;
                s.widget.offset = 0;
            }
            280 => {
                p.extra.chain = false;
                p.extra.chain_bar = false;
                if let Some(a) = p.area {
                    update_area(p, a)
                }
            }
            281 | 282 => {
                chain::switch(p, id == 282);
                p.extra.acrylic = false;
            }
            283 => p.extra.gaming = true,
            276 => {
                if let Some(a) = art {
                    p.extra.gaming = false;
                    p.extra.trigger = Some(a)
                }
            }
            277 => {
                p.extra.gaming = false;
                p.extra.trigger = None
            }
            278 | 279 => p.extra.expand_folders = id == 279,

            213 => {
                let mut r = zeroed();
                GetWindowRect(h, &mut r);
                adjust_gap(p, work(&r), scaled(160) as i16 - 64);
            }
            215 => p.extra.graph_size = 68 + scaled(132) as u16,
            214 => p.radius = scaled(22) as i32,
            211 => p.panel.letter_size = scaled(32).max(10) as u8,
            212 => p.panel.letter_gap = scaled(12) as u8,
            205 | 206 => p.extra.group = id == 206,
            207 | 208 => p.extra.locked = id == 208,
            209 | 210 => p.extra.fade = id == 210,
            220 | 221 => {
                p.panel
                    .bars
                    .push(layout::Divider::new(id == 221, p.w, p.h - HEADER));
                UI.with(|u| u.borrow_mut().bar = p.panel.bars.len() - 1);
            }
            222 if bar < p.panel.bars.len() => {
                p.panel.bars.remove(bar);
            }
            223 | 224 if !p.panel.bars.is_empty() => {
                let n = p.panel.bars.len();
                UI.with(|u| u.borrow_mut().bar = (bar + if id == 223 { n - 1 } else { 1 }) % n);
            }
            230..=235 => {
                if let Some(d) = p.panel.bars.get_mut(bar) {
                    let w = p.w;
                    let b = p.h - HEADER;
                    match id {
                        230 => d.w = (scaled(w as u64) as i32).max(1),
                        231 => d.h = (scaled(b as u64) as i32).max(1),
                        232 => d.x = scaled((w - 1) as u64) as i32,
                        233 => d.y = scaled((b - 1) as u64) as i32,
                        234 => d.radius = scaled(100) as i32,
                        _ => d.fade = scaled(95) as u8,
                    }
                    d.x = d.x.min((w - d.w).max(0));
                    d.y = d.y.min((b - d.h).max(0));
                }
            }
            20 => {
                p.opt.source = 0;
                p.opt.follow_alpha = false;
            }
            21 | 22 => {
                p.opt.name_color = None;
                p.opt.source = (id - 20) as u8;
                p.opt.follow_alpha = true;
                p.black_body = false;
                p.opt.accent_title = true;
            }
            30..=35 => {
                p.opt.name_color = None;
                p.opt.snapshot = None;
                p.opt.source = 0;
                p.opt.follow_alpha = false;
                p.theme = (id - 30) as usize;
            }
            40 => p.freeze(src),
            41 => {
                if p.opt.source != 0 {
                    let c = p.colors(src);
                    p.transparency = c.head;
                    p.body_transparency = Some(c.body);
                    p.opt.follow_alpha = !p.opt.follow_alpha;
                }
            }
            42 => {
                p.opt.name_color = None;
                p.opt.accent_title = !p.opt.accent_title;
            }
            43 => p.opt.name_color = None,
            105 => p.opt.name_transparency = scaled(100) as u8,
            51 if UI.with(|u| u.borrow().page == 0) => {
                p.extra.clear_body = false;
                p.black_body = !p.black_body
            }
            284..=286 => {
                p.extra.clear_body = id == 286;
                p.black_body = id == 285
            }
            52 | 53 => p.centered = id == 53,
            54..=58 => p.radius = [0, 6, 10, 16, 20][(id - 54) as usize],
            60..=64 => p.size = items::SIZES[(id - 60) as usize],
            65..=67 => p.opt.spacing = [-4, 0, 16][(id - 65) as usize],
            68 | 69 => p.opt.names = id == 69,
            70 | 71 => p.hide_extensions = id == 71,
            72..=74 => {
                p.hover = id == 74;
                p.rolled = id != 72;
            }
            75 | 76 => p.opt.hover_pop = id == 76,
            77 | 78 => p.opt.snap = id == 78,
            80 => {
                if folder.is_some() {
                    p.folder = folder;
                    s.scroll = 0;
                    s.refresh()
                }
            }
            81 => {
                p.folder = None;
                p.tab_step(false);
                s.refresh()
            }
            82 => {
                p.hidden.clear();
                s.refresh()
            }
            90 => p.copy_style(&Panel::default()),
            100 | 101 => {
                let c = p.colors(src);
                if p.panel.glass {
                    p.freeze(src);
                    p.panel.glass = false;
                }
                p.opt.follow_alpha = false;
                p.transparency = if id == 100 { scaled(95) as u8 } else { c.head };
                if id == 101 {
                    p.extra.clear_body = scaled(100) == 100;
                    p.body_transparency = Some(scaled(100).min(99) as u8)
                } else {
                    p.body_transparency = Some(c.body)
                }
            }
            102 => s.p.opt.delay = scaled(150) * 10,
            103 => s.p.opt.close = scaled(200) * 10,
            104 => s.p.opt.speed = (scaled(60) * 10).max(10),
            _ => {}
        }
        s.scroll = s.scroll.min(s.p.max_scroll(s.files.len()));
    });
    redraw(win, h)
}
unsafe extern "system" fn dialog(win: HWND, msg: u32, w: usize, l: isize) -> isize {
    let h = GetWindow(win, GW_OWNER);
    let (x, y) = (l as i16 as i32, (l >> 16) as i16 as i32);
    match msg {
        WM_CTLCOLOREDIT => {
            let dc = w as HDC;
            SetTextColor(dc, rgb(TEXT));
            SetBkColor(dc, rgb(CARD));
            SetDCBrushColor(dc, rgb(CARD));
            return GetStockObject(DC_BRUSH) as isize;
        }
        WM_ERASEBKGND => return 1,
        WM_COMMAND if (w >> 16) == EN_CHANGE as usize && l as HWND == FILTER.with(Cell::get) => {
            let mut buf = [0; 128];
            let n = GetWindowTextW(l as HWND, buf.as_mut_ptr(), 128);
            UI.with(|c| {
                c.borrow_mut().query = String::from_utf16_lossy(&buf[..n as usize]).to_lowercase()
            });
            InvalidateRect(win, null(), 0);
        }
        WM_PAINT if !h.is_null() => {
            let mut ps = zeroed();
            let out = BeginPaint(win, &mut ps);
            let dc = CreateCompatibleDC(out);
            let bmp = CreateCompatibleBitmap(out, W, H);
            let old = SelectObject(dc, bmp);
            UI.with(|u| state(h, |s| u.borrow_mut().paint(dc, s)));
            BitBlt(out, 0, 0, W, H, dc, 0, 0, SRCCOPY);
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
            EndPaint(win, &ps);
        }
        WM_TIMER if w == 7 => {
            let elapsed = GetTickCount64().saturating_sub(DEMO.with(Cell::get));
            let done = state(h, |s| {
                let d = s.p.opt.speed.max(1);
                let wait = s.p.opt.close;
                let start = wait + d + s.p.opt.delay;
                let t = if elapsed < wait {
                    1.
                } else if elapsed < wait + d {
                    1. - (elapsed - wait) as f64 / d as f64
                } else if elapsed < start {
                    0.
                } else {
                    ((elapsed - start) as f64 / d as f64).min(1.)
                };
                s.roll.height =
                    HEADER + ((s.p.h - HEADER) as f64 * t * t * (3. - 2. * t)).round() as i32;
                elapsed >= start + d
            });
            place(h);
            if done {
                KillTimer(win, 7);
            }
        }
        WM_TIMER if w == 9 && UI.with(|u| u.borrow().page == 11) => {
            updates::poll();
            InvalidateRect(win, null(), 0);
        }
        WM_TIMER if w == 9 => {
            UI.with(|u| {
                let mut u = u.borrow_mut();
                if u.page == 5 { u.fonts.preload(); }
            });
            let pending = UI.with(|u| u.borrow().fonts.pending());
            if pending {
                let result = UI.with(|u| u.borrow_mut().fonts.poll());
                if let Some((name, icons)) = result {
                    select_font(h, name, icons);
                    redraw(win, h);
                } else {
                    InvalidateRect(win, null(), 0);
                }
            }
        }
        WM_MOUSEWHEEL
            if UI.with(|c| {
                let u = c.borrow();
                u.page == 8 && u.reviewing
            }) =>
        {
            change(win, h, if (w >> 16) as i16 > 0 { 722 } else { 723 }, 0);
        }
        WM_MOUSEWHEEL if UI.with(|c| c.borrow().page == 10) => {
            wizard_action(win, h, if (w >> 16) as i16 > 0 { 500 } else { 501 });
            InvalidateRect(win, null(), 0);
        }
        WM_MOUSEWHEEL if UI.with(|c| c.borrow().page == 5) => {
            change(win, h, if (w >> 16) as i16 > 0 { 245 } else { 246 }, 0);
        }
        WM_COMMAND if (w >> 16) == EN_CHANGE as usize && l as HWND == SEARCH.with(Cell::get) => {
            let mut buf = [0; 128];
            let n = GetWindowTextW(l as HWND, buf.as_mut_ptr(), 128);
            UI.with(|u| {
                let mut u = u.borrow_mut();
                u.fonts.query = String::from_utf16_lossy(&buf[..n as usize]);
                u.fonts.filter();
            });
            InvalidateRect(win, null(), 0);
        }
        WM_TIMER if w == 8 => {
            sync::poll(false);
            InvalidateRect(win, null(), 0);
        }
        WM_COMMAND if (w >> 16) == EN_CHANGE as usize => {
            title(h);
            redraw(win, h);
        }
        WM_CLOSE => {
            PostMessageW(win, DONE, 0, 0);
        }
        WM_LBUTTONDOWN => {
            let id = UI.with(|u| u.borrow().hit(x, y));
            if matches!(id, 211..=215) || (100..=105).contains(&id) || (230..=235).contains(&id) {
                UI.with(|u| u.borrow_mut().drag = id);
                SetCapture(win);
            }
            change(win, h, id, x);
        }
        WM_MOUSEMOVE => {
            let (id, drag, changed) = UI.with(|u| {
                let mut ui = u.borrow_mut();
                let id = ui.hit(x, y);
                let changed = id != ui.hot;
                ui.hot = id;
                (id, ui.drag, changed)
            });
            if drag > 0 && GetCapture() == win {
                change(win, h, drag, x)
            } else if changed {
                InvalidateRect(win, null(), 0);
            }
            if id > 0 {
                SetCursor(LoadCursorW(nil(), IDC_HAND));
            }
        }
        WM_LBUTTONUP if GetCapture() == win => {
            ReleaseCapture();
        }
        WM_CAPTURECHANGED => UI.with(|u| u.borrow_mut().drag = 0),
        _ => return DefWindowProcW(win, msg, w, l),
    }
    0
}
pub unsafe fn show(h: HWND) {
    show_page(h, 3)
}
pub unsafe fn show_page(h: HWND, page: i32) {
    show_at(h, page, 0)
}
pub unsafe fn shared_shortcuts(h: HWND) {
    show_at(h, 8, 1)
}
pub unsafe fn show_missing(h: HWND, name: &str) {
    let index = CONSOLES.iter().position(|v| v.0 == name).unwrap_or(0);
    show_at(h, 10, index / 5);
    apply(h);
    save()
}
unsafe fn show_at(h: HWND, page: i32, first: usize) {
    sync::poll(true);
    UI.with(|u| {
        *u.borrow_mut() = Ui {
            page,
            wizard: Wizard::load(&state(h, |s| s.p.clone())),
            start: startup::enabled(),
            ..Default::default()
        }
    });

    if page == 8 && first == 1 {
        let links = personal::entries();
        UI.with(|v| {
            let mut u = v.borrow_mut();
            u.reviewing = true;
            u.links = links;
        });
    }
    if page == 10 {
        let rows = UI.with(|u| u.borrow().wizard.rows.clone());
        let previews = rows.iter().map(|c| preview(&c.art)).collect();
        UI.with(|u| {
            let mut u = u.borrow_mut();
            u.wizard.page = first;
            u.wizard.previews = previews
        });
    }
    let name = wide("RustyFencesAppearance");
    let mut wc: WNDCLASSW = zeroed();
    wc.lpszClassName = name.as_ptr();
    wc.lpfnWndProc = Some(dialog);
    wc.hInstance = GetModuleHandleW(null());
    wc.hCursor = LoadCursorW(nil(), IDC_ARROW);
    RegisterClassW(&wc);
    let (before, scroll) = state(h, |s| (s.p.clone(), s.scroll));
    let mut r = zeroed();
    GetWindowRect(h, &mut r);
    let area = work(&r);
    let Box2(l, t, u, b) = before.frame(area, before.h);
    r = rect(l, t, u, b);
    let mut bounds = rect(0, 0, W, H);
    let style = WS_CAPTION | WS_SYSMENU | WS_POPUP | WS_CLIPCHILDREN;
    AdjustWindowRectEx(&mut bounds, style, 0, WS_EX_TOOLWINDOW);
    let (width, height) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
    let x = if r.right + 16 + width <= area.2 {
        r.right + 16
    } else {
        (r.left - width - 16).max(area.0)
    };
    let x = if x < r.right && x + width > r.left {
        if r.left - area.0 > area.2 - r.right {
            area.0
        } else {
            (area.2 - width).max(area.0)
        }
    } else {
        x
    };
    let y = r.top.min(area.3 - height).max(area.1);
    let win = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        name.as_ptr(),
        wide("RustyFences    /    Fence settings").as_ptr(),
        style,
        x,
        y,
        width,
        height,
        h,
        nil(),
        wc.hInstance,
        nil(),
    );
    if win.is_null() {
        alert(h, "Could not open Fence settings.");
        return;
    }
    let e = CreateWindowExW(
        0,
        wide("EDIT").as_ptr(),
        wide(&before.title).as_ptr(),
        WS_CHILD | WS_BORDER | ES_AUTOHSCROLL as u32,
        430 + SHIFT,
        87,
        360,
        30,
        win,
        nil(),
        wc.hInstance,
        nil(),
    );
    let find = CreateWindowExW(
        WS_EX_CLIENTEDGE,
        wide("EDIT").as_ptr(),
        null(),
        WS_CHILD | ES_AUTOHSCROLL as u32,
        368 + SHIFT,
        168,
        424,
        29,
        win,
        nil(),
        wc.hInstance,
        nil(),
    );
    let filter = CreateWindowExW(
        0,
        wide("EDIT").as_ptr(),
        null(),
        WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32,
        49,
        60,
        166,
        21,
        win,
        nil(),
        wc.hInstance,
        nil(),
    );
    FILTER.with(|v| v.set(filter));
    let input_font = CreateFontW(
        -14,
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide("Segoe UI").as_ptr(),
    );
    SendMessageW(filter, WM_SETFONT, input_font as usize, 1);
    SendMessageW(filter, 0x1501, 1, wide("Search settings").as_ptr() as isize);
    SendMessageW(filter, 0xc5, 100, 0);
    ShowWindow(e, if page == 3 { SW_SHOW } else { SW_HIDE });
    SEARCH.with(|c| c.set(find));
    SendMessageW(find, WM_SETFONT, input_font as usize, 1);
    UI.with(|u| u.borrow_mut().fonts.load());
    SetTimer(win, 9, 200, None);
    EDIT.with(|c| c.set(e));
    SendMessageW(e, 0xc5, 60, 0);
    SendMessageW(e, WM_SETFONT, input_font as usize, 0);
    SetTimer(win, 8, 3000, None);
    let dark = 1u32;
    DwmSetWindowAttribute(win, 20, (&dark as *const u32).cast(), 4);
    let handles = WINDOWS.with(|v| v.borrow().iter().map(|(k, _)| *k).collect::<Vec<_>>());
    for &k in &handles {
        EnableWindow(k, 0);
    }
    state(h, |s| {
        s.saved_style = Some(before);
        s.roll = Roll::new(s.p.h);
        s.hot = -1;
    });

    apply(h);
    UpdateWindow(h);
    ShowWindow(win, SW_SHOW);
    SetForegroundWindow(win);
    let mut m: MSG = zeroed();
    let mut restore = false;
    let commit = loop {
        let result = GetMessageW(&mut m, nil(), 0, 0);
        if result <= 0 {
            if result == 0 {
                PostQuitMessage(m.wParam as i32)
            }
            break false;
        }
        if m.message == WM_KEYDOWN
            && m.wParam == VK_F as usize
            && GetKeyState(VK_CONTROL as i32) < 0
        {
            SetFocus(filter);
            SendMessageW(filter, 0xb1, 0, -1);
            continue;
        }
        if m.hwnd == filter && m.message == WM_KEYDOWN {
            if m.wParam == VK_RETURN as usize {
                let page = UI.with(|u| matching(&u.borrow().query).first().copied());
                if let Some(i) = page {
                    change(win, h, 400 + i, 0);
                }
                continue;
            }
            if m.wParam == VK_ESCAPE as usize {
                SetWindowTextW(filter, wide("").as_ptr());
                SetFocus(win);
                continue;
            }
        }
        if (m.hwnd == win || m.hwnd == e || m.hwnd == find && m.wParam == VK_ESCAPE as usize)
            && m.message == WM_KEYDOWN
            && [VK_ESCAPE as usize, VK_RETURN as usize].contains(&m.wParam)
        {
            if m.wParam == VK_RETURN as usize && UI.with(|u| u.borrow().page == 10) {
                wizard_action(win, h, 502);
                continue;
            }
            break m.wParam == VK_RETURN as usize;
        }
        if m.hwnd == win && m.message == DONE {
            restore = m.wParam == 2;
            break m.wParam == 1;
        }
        TranslateMessage(&m);
        DispatchMessageW(&m);
    };
    let (all, start) = UI.with(|u| {
        let c = u.borrow();
        (c.all, c.start)
    });
    if commit {
        title(h);
        if startup::enabled() != start {
            startup::toggle(win);
        }
    }
    EDIT.with(|c| c.set(nil()));
    for &k in &handles {
        EnableWindow(k, 1);
    }
    SEARCH.with(|v| v.set(nil()));
    FILTER.with(|v| v.set(nil()));
    DestroyWindow(win);
    DeleteObject(input_font);
    if restore {
        PostThreadMessageW(GetCurrentThreadId(), WM_APP + 99, 0, 0);
    }
    state(h, |s| {
        if let Some(original) = s.saved_style.take() {
            finish(&mut s.p, &mut s.scroll, original, scroll, commit);
        }
        if !commit {
            s.refresh()
        }
        s.roll = Roll::new(s.p.height(false));
    });

    if commit && all {
        let model = state(h, |s| s.p.clone());
        tools::theme_all(&model);
    }
    if commit {
        install_chain(h);
    }
    UI.with(|u| u.borrow_mut().wizard.previews.clear());
}

const CONSOLES: [(&str, &str); 21] = [
    ("PlayStation", "DuckStation"),
    ("PlayStation 2", "PCSX2"),
    ("PlayStation 3", "RPCS3"),
    ("PlayStation 4", "shadPS4"),
    ("PSP", "PPSSPP"),
    ("Wii", "Dolphin"),
    ("Wii U", "Cemu"),
    ("GameCube", "Dolphin"),
    ("Switch", "Choose your emulator"),
    ("Nintendo 3DS", "Azahar"),
    ("NES", "Mesen"),
    ("Super Nintendo", "Snes9x"),
    ("Nintendo 64", "Project64"),
    ("Nintendo DS", "melonDS"),
    ("Game Boy Advance", "mGBA"),
    ("Xbox", "xemu"),
    ("Xbox 360", "Xenia"),
    ("Mega Drive", "RetroArch"),
    ("Dreamcast", "Flycast"),
    ("Atari 2600", "Stella"),
    ("MAME", "MAME"),
];
fn badge(name: &str) -> PathBuf {
    std::env::current_exe()
        .unwrap_or_default()
        .with_file_name("badges")
        .join(format!("{name}.ico"))
}
#[derive(Default, Clone)]
struct Console {
    on: bool,
    exe: PathBuf,
    art: PathBuf,
}
#[derive(Default)]
struct Wizard {
    rows: Vec<Console>,
    previews: Vec<Preview>,
    page: usize,
    ready: Option<Vec<(String, PathBuf, PathBuf)>>,
}
struct Preview(HICON);
impl Drop for Preview {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                DestroyIcon(self.0);
            }
        }
    }
}
unsafe fn preview(path: &PathBuf) -> Preview {
    if items::suffix(path, "png") && path.metadata().is_ok_and(|m|m.len() <= 1024*1024) {
        if let Ok(bytes) = fs::read(path) {
            let icon = CreateIconFromResourceEx(bytes.as_ptr(), bytes.len() as u32, 1, 0x30000, 42, 42, LR_DEFAULTCOLOR);
            if !icon.is_null() { return Preview(icon); }
        }
    }
    if path
        .extension()
        .is_some_and(|v| v.eq_ignore_ascii_case("ico"))
    {
        let icon = LoadImageW(
            nil(),
            wide(path).as_ptr(),
            IMAGE_ICON,
            42,
            42,
            LR_LOADFROMFILE,
        );
        if !icon.is_null() {
            return Preview(icon);
        }
    }
    let mut info: SHFILEINFOW = zeroed();
    SHGetFileInfoW(
        wide(path).as_ptr(),
        0,
        &mut info,
        size_of::<SHFILEINFOW>() as u32,
        SHGFI_ICON | SHGFI_LARGEICON,
    );
    Preview(info.hIcon)
}
impl Wizard {
    fn load(p: &Panel) -> Self {
        let rows = CONSOLES
            .iter()
            .map(|&(name, _)| {
                if let Some((_, exe, art)) = p.extra.systems.iter().find(|v| v.0 == name) {
                    Console {
                        on: true,
                        exe: exe.clone(),
                        art: art.clone(),
                    }
                } else {
                    Console {
                        art: badge(name),
                        ..Default::default()
                    }
                }
            })
            .collect();
        Self {
            rows,
            ..Default::default()
        }
    }
}
impl Ui {
    unsafe fn emulators(&mut self, dc: HDC, p: &Panel) {
        let start = self.wizard.page * 5;
        let count = self.wizard.rows.iter().filter(|c| c.on).count();
        label(
            dc,
            "Emulator Daisy Chain",
            rect(231, 72, 570, 98),
            TEXT,
            true,
            false,
        );
        label(
            dc,
            "Link a folder or EXE now or later. Click a badge to replace it.",
            rect(231, 99, 798, 123),
            DIM,
            false,
            false,
        );
        self.chip(dc, rect(630, 70, 671, 99), 500, "‹", false);
        self.chip(dc, rect(750, 70, 792, 99), 501, "›", false);
        label(
            dc,
            &format!("{} / 5", self.wizard.page + 1),
            rect(673, 70, 749, 99),
            TEXT,
            false,
            true,
        );
        for i in start..(start + 5).min(CONSOLES.len()) {
            let y = 132 + ((i - start) as i32) * 58;
            let c = self.wizard.rows[i].clone();
            let id = 510 + i as i32 * 5;
            round(dc, rect(223, y, 799, y + 54), CARD, 7);
            self.chip(
                dc,
                rect(230, y + 13, 258, y + 41),
                id,
                if c.on { "✓" } else { " " },
                c.on,
            );
            if let Some(Preview(icon)) = self.wizard.previews.get(i) {
                if !icon.is_null() {
                    DrawIconEx(dc, 269, y + 6, *icon, 42, 42, 0, nil(), DI_NORMAL);
                }
            }
            self.buttons.push((rect(262, y, 318, y + 53), id + 1));
            let (name, hint) = CONSOLES[i];
            label(dc, name, rect(321, y + 3, 501, y + 27), TEXT, true, false);
            let path = c.exe.to_string_lossy();
            let help = if name == "Switch" {
                "Folder or EXE optional".to_owned()
            } else {
                format!("Example – {hint}")
            };
            label(
                dc,
                if path.is_empty() { &help } else { &path },
                rect(321, y + 26, 501, y + 51),
                DIM,
                false,
                false,
            );
            let folder = c.exe.is_dir();
            self.chip(
                dc,
                rect(507, y + 10, 606, y + 44),
                id + 4,
                "Link folder",
                folder,
            );
            self.chip(
                dc,
                rect(611, y + 10, 693, y + 44),
                id + 2,
                "Link EXE",
                !folder && !path.is_empty(),
            );
            self.chip(
                dc,
                rect(698, y + 10, 792, y + 44),
                id + 3,
                "Reset icon",
                false,
            );
        }
        label(
            dc,
            &format!("{count} selected   ·   Shortcuts only"),
            rect(230, 434, 532, 475),
            DIM,
            false,
            false,
        );
        self.chip(
            dc,
            rect(536, 434, 794, 474),
            502,
            if p.extra.systems.is_empty() {
                "Save & create Daisy Chain"
            } else {
                "Save & update Daisy Chain"
            },
            true,
        );
    }
}
unsafe fn wizard_action(win: HWND, _h: HWND, id: i32) {
    if id == 500 || id == 501 {
        UI.with(|u| {
            let mut u = u.borrow_mut();
            u.wizard.page = (u.wizard.page + if id == 500 { 4 } else { 1 }) % 5
        });
        return;
    }
    if id == 502 {
        let rows = UI.with(|u| u.borrow().wizard.rows.clone());
        let mut chosen = vec![];
        for (i, c) in rows.into_iter().enumerate().filter(|(_, c)| c.on) {
            let name = CONSOLES[i].0;
            if !c.art.is_file() {
                UI.with(|u| u.borrow_mut().wizard.page = i / 5);
                alert(
                    win,
                    &format!("Choose an icon for {name} or use Reset icon."),
                );
                return;
            }
            chosen.push((name.to_string(), c.exe, c.art));
        }
        if chosen.is_empty() {
            alert(win, "Select at least one system.");
            return;
        }
        let missing = features::unlinked_names(&chosen);
        if !missing.is_empty() {
            alert(win,&format!("No available folder or EXE for {}.\n\nTheir icons will still appear. Click an unlinked icon to finish setup.",missing.join(", ")))
        }
        UI.with(|u| u.borrow_mut().wizard.ready = Some(chosen));
        PostMessageW(win, DONE, 1, 0);
        return;
    }
    if id < 510 {
        return;
    }
    let i = ((id - 510) / 5) as usize;
    if i >= CONSOLES.len() {
        return;
    }
    let action = (id - 510) % 5;
    let path = if action == 4 {
        choose_folder(win, "Choose a folder to open from this badge")
    } else if action == 1 || action == 2 {
        tools::choose_file(win, action == 2)
    } else {
        None
    };
    UI.with(|u| {
        let mut u = u.borrow_mut();
        let c = &mut u.wizard.rows[i];
        match action {
            0 => c.on = !c.on,
            1 => {
                if let Some(p) = path {
                    c.art = p
                }
            }
            2 | 4 => {
                if let Some(p) = path {
                    c.exe = p;
                    c.on = true
                }
            }
            _ => c.art = badge(CONSOLES[i].0),
        }
    });
    if action == 1 || action == 3 {
        let path = UI.with(|u| u.borrow().wizard.rows[i].art.clone());
        let icon = preview(&path);
        UI.with(|u| {
            if let Some(v) = u.borrow_mut().wizard.previews.get_mut(i) {
                *v = icon
            }
        });
    }
}
unsafe fn install_chain(h: HWND) {
    let Some(chosen) = UI.with(|u| u.borrow_mut().wizard.ready.take()) else {
        return;
    };
    let model = state(h, |s| s.p.clone());
    let editing = !model.extra.systems.is_empty();
    let dir = if editing {
        model.pins.iter().find_map(|p| {
            p.parent()
                .filter(|d| d.starts_with(config().with_file_name("Emulators")))
                .map(|d| d.to_owned())
        })
    } else {
        None
    }
    .unwrap_or_else(|| {
        config().with_file_name("Emulators").join(format!(
            "{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ))
    });
    let links: Vec<_> = chosen
        .iter()
        .map(|v| dir.join(format!("{}.lnk", v.0)))
        .collect();
    let data: Vec<_> = chosen
        .iter()
        .zip(&links)
        .filter(|((_, exe, _), _)| features::linked(exe))
        .map(|((_, exe, art), link)| serde_json::json!({"target":exe,"folder":exe.is_dir(),"art":art,"link":link}))
        .collect();
    if fs::create_dir_all(&dir).is_err()
        || (!data.is_empty()
            && !widgets::powershell(include_str!("emulators.ps1"))
                .env("RF_LINKS", data_to_json(&data))
                .output()
                .is_ok_and(|v| v.status.success()))
        || chosen
            .iter()
            .zip(&links)
            .any(|(v, p)| features::linked(&v.1) && !p.is_file())
    {
        alert(h,"Windows could not create the emulator shortcuts. Check Windows Script Host and your profile folder.");
        return;
    }
    let mut p = if editing {
        model.clone()
    } else {
        let mut p = Panel::default();
        p.copy_style(&model);
        p.title = "RustyFence · Emulators".into();
        p.extra.chain_size = 124;
        p.extra.trigger = None;
        let mut r = zeroed();
        GetWindowRect(h, &mut r);
        let a = work(&r);
        p.x = (a.0 + a.2) / 2 - 62;
        p.y = (a.1 + a.3) / 2 - 62;
        p.area = Some(a);
        p
    };
    let old: Vec<_> = p
        .extra
        .systems
        .iter()
        .map(|v| dir.join(format!("{}.lnk", v.0)))
        .collect();
    p.pins.retain(|v| !old.contains(v));
    p.extra.art.retain(|v| !old.contains(&v.0));
    p.order.retain(|v| !old.contains(v) || links.contains(v));
    for (link, (_, _, art)) in links.into_iter().zip(&chosen) {
        p.pins.push(link.clone());
        p.extra.art.push((link, art.clone()))
    }
    p.extra.chain = true;
    p.extra.daisy = true;
    p.extra.systems = chosen;
    if editing {
        state(h, |s| {
            s.p = p;
            s.icons.clear();
            s.refresh()
        });
        apply(h)
    } else {
        create(p)
    }
    save()
}
fn data_to_json(v: &[serde_json::Value]) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

