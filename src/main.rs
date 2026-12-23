#![windows_subsystem = "windows"]
mod appearance;
mod artwork;
mod arrange;
mod chain;
mod dashboard;
mod displays;
mod features;
mod flyout;
mod glide;
mod ico;
mod items;
mod layout;
mod library;
mod loot;
mod motion;
mod raster;
mod rings;
mod release;
mod settings_nav;
mod sgdb;
mod shortcuts;
#[cfg_attr(not(windows), allow(dead_code))]
mod stash;
mod steam;
mod style;
mod svg;
#[cfg(windows)]
use motion::*;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};
const HEADER: i32 = 44;
const THEMES: [(&str, u32, u32, u32, u32); 6] = [
    ("Midnight", 0x121824, 0x202b3e, 0x87c8ff, 0xf1f6ff),
    ("Graphite", 0x19191b, 0x29292d, 0xd1d1d6, 0xffffff),
    ("Forest", 0x0e2221, 0x173735, 0x69e3bb, 0xecfff7),
    ("Orchid", 0x241c33, 0x37284e, 0xd3adff, 0xfffaff),
    ("Ember", 0x271d19, 0x443028, 0xffae7e, 0xfff4ec),
    ("Porcelain", 0xf4f7fc, 0xe2e9f4, 0x245aab, 0x172944),
];
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
struct Panel {
    #[serde(default)]
    panel: layout::Layout,
    #[serde(default)]
    extra: features::Extras,
    #[serde(default)]
    opt: style::Options,
    title: String,
    folder: Option<PathBuf>,
    pins: Vec<PathBuf>,
    #[serde(default)]
    order: Vec<PathBuf>,
    #[serde(default)]
    hidden: Vec<PathBuf>,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    rolled: bool,
    hover: bool,
    #[serde(default)]
    motion_version: u8,
    #[serde(default)]
    area: Option<motion::Box2>,
    /// The screen set-up (see `displays`) that `x`, `y`, `w`, `h` and `area` belong to.
    #[serde(default)]
    home_key: String,
    /// Where this fence was on each screen set-up it has been on.
    #[serde(default)]
    homes: Vec<displays::Home>,
    #[serde(default = "default_radius")]
    radius: i32,
    theme: usize,
    transparency: u8,
    #[serde(default)]
    body_transparency: Option<u8>,
    #[serde(default)]
    black_body: bool,
    #[serde(default)]
    centered: bool,
    #[serde(default)]
    clean_header: bool,
    #[serde(default)]
    hide_extensions: bool,
    size: i32,
}
fn default_radius() -> i32 {
    10
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            title: "Favorites".into(),
            panel: Default::default(),
            extra: Default::default(),
            opt: Default::default(),
            folder: None,
            pins: vec![],
            order: vec![],
            hidden: vec![],
            x: 64,
            y: 64,
            w: 420,
            h: 336,
            rolled: true,
            hover: true,
            motion_version: 1,
            area: None,
            home_key: String::new(),
            homes: vec![],
            radius: default_radius(),
            theme: 0,
            transparency: 10,
            body_transparency: Some(20),
            black_body: false,
            centered: true,
            clean_header: true,
            size: 64,
            hide_extensions: false,
        }
    }
}
impl Panel {
    fn height(&self, peek: bool) -> i32 {
        if self.rolled && !peek {
            HEADER
        } else {
            self.h
        }
    }
    fn rename(&mut self, s: &str) {
        if !s.trim().is_empty() {
            self.title = s.trim().chars().take(60).collect()
        }
    }
    fn normalize(&mut self) {
        self.panel.normalize();
        if let Some(lib)=&mut self.extra.library {lib.reconcile_selection();}
        if self.extra.kind == 1 && self.title == "System Monitor" {
            self.title = "Rusty•Monitor".into()
        }
        if self.title == "New fence" {
            self.title = "Rusty•Fence".into()
        }

        if self.extra.chain {
            if !self.extra.chain_bar {
                self.panel.side = 0;
            } else if self.panel.side == 0 && !self.panel.keep_horizontal && self.opt.snap {
                if let Some(a) = self.area {
                    if self.y != a.1 && self.y + HEADER != a.3 {
                        crate::chain::switch(self, true)
                    }
                }
            }
            if matches!(self.title.as_str(), "Icon chain" | "RustyFence Chainlink") {
                self.title = "Rusty•Chain".into()
            }
        }
        while self.extra.kind == 2 && self.tab_count() > 1 {
            self.detach();
        }
        if self.extra.kind == 2 {
            self.extra.kind = 0;
            self.title = "Shortcuts".into();
        }
        let active = self.panel.active;
        self.panel.active -= self.panel.pages[..active]
            .iter()
            .filter(|p| p.extra.kind == 2)
            .count();
        self.panel.pages.retain(|p| p.extra.kind != 2);
        self.extra.graph = self.extra.graph.min(8);
        self.opt.name_transparency = self.opt.name_transparency.min(100);
        self.opt.spacing = self.opt.spacing.clamp(-4, 20);
        self.opt.source = self.opt.source.min(2);
        self.opt.speed = self.opt.speed.clamp(1, 600);
        self.opt.delay = self.opt.delay.min(1500);
        self.opt.close = self.opt.close.min(2000);
        if !self.clean_header {
            self.centered = true;
            self.clean_header = true;
        }
        if self.motion_version == 0 {
            self.motion_version = 1;
            self.hover = true;
            self.rolled = true;
        }
        self.radius = self.radius.clamp(0, 22);
        self.extra.chain_padding = self.extra.chain_padding.min(12);
        self.extra.radial_gap = self.extra.radial_gap.clamp(-40, 100);
        self.extra.radial_distance = self.extra.radial_distance.clamp(-96, 320);
        self.extra.radial_rings = self.extra.radial_rings.min(3);
        self.extra.edge_gap = self.extra.edge_gap.clamp(-64, 96);
        self.theme = self.theme.min(THEMES.len() - 1);
        self.transparency = self.transparency.min(95);
        self.w = self.w.clamp(255, 6000);
        self.h = self.h.clamp(164, 4000);
        self.body_transparency = Some(self.body_transparency.unwrap_or(self.transparency).min(99));
        self.size = match self.size {
            24 => 32,
            40 | 56 => 64,
            n if items::SIZES.contains(&n) => n,
            _ => 64,
        }
    }
    fn cols(&self) -> i32 {
        ((self.w - 20) / (self.size + 52 + self.opt.spacing)).max(1)
    }
    fn row(&self) -> i32 {
        self.size + if self.opt.names { 46 } else { 18 } + self.opt.spacing
    }
    fn max_scroll(&self, n: usize) -> i32 {
        (((n as i32 + self.cols() - 1) / self.cols()) * self.row() - (self.h - self.grid_top() - 16)).max(0)
    }
    fn items(&self) -> (Vec<PathBuf>, bool) {
        if self.extra.kind != 0 {
            return (vec![], true);
        }
        let mut v = self.pins.clone();
        if let Some(dir) = &self.folder {
            let Ok(entries) = fs::read_dir(dir) else {
                return (self.ordered(v), false);
            };
            let mut paths: Vec<_> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    features::matches(p, &self.extra.rule)
                        && !self.hidden.contains(p)
                        && !self.pins.contains(p)
                        && !p
                            .file_name()
                            .unwrap_or_default()
                            .eq_ignore_ascii_case("desktop.ini")
                })
                .collect();
            paths.sort_by_cached_key(|p| {
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase()
            });
            v.extend(paths)
        }
        (self.ordered(v), true)
    }
}
#[cfg(windows)]
mod win;
#[cfg(windows)]
fn main() {
    unsafe { win::run() }
}
#[cfg(not(windows))]
fn main() {
    println!("Windows only")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_roundtrip() {
        let mut p = Panel {
            folder: Some("D:/Downloads".into()),
            theme: 4,
            transparency: 60,
            rolled: true,
            ..Default::default()
        };
        p.rename("   Games 🎮  ");
        p.rename("  ");
        assert_eq!(p.title, "Games 🎮");
        assert_eq!(p.folder, Some("D:/Downloads".into()));
        assert_eq!(p.height(false), 44);
        assert_eq!(p.height(true), 336);
        assert_eq!(
            p,
            serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap()
        );
    }
    #[test]
    fn limits() {
        let mut p = Panel {
            w: 0,
            h: 0,
            theme: 999,
            transparency: 255,
            ..Default::default()
        };
        p.normalize();
        assert!(p.cols() > 0);
        assert_eq!(p.max_scroll(0), 0);
        assert!(p.max_scroll(90) > 0);
        assert_eq!(p.transparency, 95);
        assert!(p.theme < THEMES.len())
    }
    #[test]
    fn portal() {
        let d = std::env::temp_dir().join(format!("rf-portal-{}", std::process::id()));
        fs::create_dir(&d).unwrap();
        let file = d.join("game.lnk");
        fs::write(&file, []).unwrap();
        let mut p = Panel {
            folder: Some(d.clone()),
            ..Default::default()
        };
        assert_eq!(p.items().0, vec![file.clone()]);
        p.pins.push(file.clone());
        assert_eq!(p.items().0.len(), 1);
        p.pins.clear();
        assert!(file.exists());
        fs::remove_file(file).unwrap();
        assert!(p.items().0.is_empty());
        fs::remove_dir(d).unwrap();
        assert!(!p.items().1)
    }
}

#[test]
fn migration_only_once() {
    let mut v = serde_json::to_value(Panel::default()).unwrap();
    v.as_object_mut().unwrap().remove("motion_version");
    v["hover"] = false.into();
    v["rolled"] = false.into();
    v["x"] = (-410).into();
    let mut p: Panel = serde_json::from_value(v).unwrap();
    p.normalize();
    assert!(p.hover && p.rolled);
    assert_eq!(p.x, -410);
    p.hover = false;
    p.rolled = false;
    p.normalize();
    assert!(!p.hover && !p.rolled);
}

#[test]
fn appearance_upgrade() {
    let mut v = serde_json::to_value(Panel::default()).unwrap();
    for k in ["black_body", "body_transparency", "centered"] {
        v.as_object_mut().unwrap().remove(k);
    }
    v["transparency"] = 60.into();
    let mut p: Panel = serde_json::from_value(v).unwrap();
    p.normalize();
    assert_eq!(p.body_transparency, Some(60));
    p.transparency = 15;
    p.centered = true;
    p.black_body = true;
    p.normalize();
    assert_eq!(p.body_transparency, Some(60));
    assert_eq!(
        p,
        serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap()
    );
}

#[test]
fn icon_layout() {
    let mut p = Panel::default();
    for size in items::SIZES {
        p.size = size;
        p.hide_extensions = true;
        p.normalize();
        assert_eq!(p.size, size);
        assert!(p.cols() > 0);
        assert!(p.row() > size);
        assert_eq!(
            p,
            serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap()
        )
    }
    let mut v = serde_json::to_value(&p).unwrap();
    v.as_object_mut().unwrap().remove("hide_extensions");
    v["size"] = 40.into();
    let mut old: Panel = serde_json::from_value(v).unwrap();
    old.normalize();
    assert_eq!(old.size, 64);
    assert!(!old.hide_extensions);
}

#[test]
fn old_layout_centers_once() {
    let mut p = Panel {
        clean_header: false,
        centered: false,
        ..Default::default()
    };
    p.normalize();
    assert!(p.centered);
    p.centered = false;
    p.normalize();
    assert!(!p.centered);
}

