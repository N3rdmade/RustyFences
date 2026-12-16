use super::*;
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize, Default)]
pub struct Colors {
    pub bg: u32,
    pub bar: u32,
    pub accent: u32,
    pub fg: u32,
    pub head: u8,
    pub body: u8,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub source: u8,
    pub snapshot: Option<Colors>,
    pub follow_alpha: bool,
    pub hover_pop: bool,
    pub snap: bool,
    pub delay: u64,
    pub close: u64,
    pub speed: u64,
    pub spacing: i32,
    pub names: bool,
    pub accent_title: bool,
    pub name_color: Option<u32>,
    pub name_transparency: u8,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            source: 0,
            snapshot: None,
            follow_alpha: false,
            hover_pop: true,
            snap: true,
            delay: 120,
            close: 320,
            speed: 160,
            spacing: 0,
            names: true,
            accent_title: false,
            name_color: None,
            name_transparency: 0,
        }
    }
}
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Sources {
    pub windows: Colors,
    pub rusty: Option<Colors>,
}
impl Panel {
    pub fn title_color(&self, c: Colors) -> u32 {
        self.opt.name_color.unwrap_or(if self.opt.accent_title {
            c.accent
        } else {
            c.fg
        })
    }
    pub fn colors(&self, s: Sources) -> Colors {
        let (_, bg, bar, accent, fg) = THEMES[self.theme];
        let mut c = match self.opt.source {
            1 => s.windows,
            2 => s.rusty.unwrap_or(s.windows),
            _ => self.opt.snapshot.unwrap_or(Colors {
                bg,
                bar,
                accent,
                fg,
                ..Default::default()
            }),
        };
        if self.opt.source == 0 || !self.opt.follow_alpha {
            c.head = self.transparency;
            c.body = self.body_transparency.unwrap_or(c.head)
        }
        if self.panel.glass {
            let light = self.panel.light;
            c.bg = match (light, self.extra.acrylic) {
                (true, true) => 0xffffff,
                (false, true) => 0,
                (true, false) => 0xf5f5f7,
                _ => 0x1c1c1e,
            };
            c.bar = c.bg;
            c.fg = if light { 0x13151b } else { 0xf8faff };
            c.accent = if light { 0x12548a } else { 0xa3dfff };
            let alpha = |t: u8| {
                if self.extra.acrylic {
                    // At least 60% tint, so text stays readable over bright
                    // or busy backgrounds.
                    if light {
                        ((t as u32 * 55 + 36) / 72).min(40) as u8
                    } else {
                        t.min(40)
                    }
                } else {
                    t.min(if light { 14 } else { 18 })
                }
            };
            c.head = alpha(c.head);
            c.body = alpha(c.body);
        }
        if self.black_body {
            c.bg = 0
        }
        c
    }
    pub fn copy_style(&mut self, p: &Panel) {
        self.panel.letter_size = p.panel.letter_size;
        self.panel.letter_gap = p.panel.letter_gap;
        self.panel.title_font = p.panel.title_font.clone();
        self.panel.icon_font = p.panel.icon_font.clone();
        self.panel.glass = p.panel.glass;
        self.extra.acrylic = p.extra.acrylic;
        self.theme = p.theme;
        self.transparency = p.transparency;
        self.body_transparency = p.body_transparency;
        self.radius = p.radius;
        self.black_body = p.black_body;
        self.extra.clear_body = p.extra.clear_body;
        self.centered = p.centered;
        self.size = p.size;
        self.hide_extensions = p.hide_extensions;
        self.opt.source = p.opt.source;
        self.opt.snapshot = p.opt.snapshot;
        self.opt.follow_alpha = p.opt.follow_alpha;
        self.opt.spacing = p.opt.spacing;
        self.opt.names = p.opt.names;
        self.opt.accent_title = p.opt.accent_title;
        self.opt.name_color = p.opt.name_color;
        self.opt.name_transparency = p.opt.name_transparency;
    }
    pub fn freeze(&mut self, s: Sources) {
        let original = self.black_body;
        self.black_body = false;
        let c = self.colors(s);
        self.black_body = original;
        self.opt.snapshot = Some(c);
        self.opt.source = 0;
        self.opt.follow_alpha = false;
        self.transparency = c.head;
        self.body_transparency = Some(c.body)
    }
}
pub fn hex(s: &str) -> Option<(u32, Option<u8>)> {
    let s = s.trim().trim_start_matches('#');
    if !s.is_ascii() {
        return None;
    }
    let value = u32::from_str_radix(s, 16).ok()?;
    match s.len() {
        3 => Some((
            ((value >> 8) * 17) << 16 | (((value >> 4) & 15) * 17) << 8 | (value & 15) * 17,
            None,
        )),
        6 => Some((value, None)),
        8 => Some((
            value >> 8,
            Some((100 - (value & 255) * 100 / 255).min(95) as u8),
        )),
        _ => None,
    }
}
pub fn windows(light: bool, accent: u32, transparent: bool) -> Colors {
    let (bg, bar, fg) = if light {
        (0xfafafa, 0xebebeb, 0x151515)
    } else {
        (0x171717, 0x242424, 0xf7f7f7)
    };
    Colors {
        bg,
        bar,
        fg,
        accent,
        head: if transparent { 28 } else { 0 },
        body: if transparent { 16 } else { 0 },
    }
}
pub fn safe_name(s: &str) -> bool {
    !s.is_empty()
        && !s.contains(['/', ':', '\\', '\0'])
        && s != "."
        && s != ".."
        && !s.ends_with(['.', ' '])
}
pub fn rusty(win: Colors, root: &toml::Value, custom: Option<&toml::Value>) -> Colors {
    let text = |key: &str| root.get(key).and_then(|v| v.as_str()).unwrap_or("");
    let mode = text("theme");
    let light = match mode {
        "light" => true,
        "dark" | "black" => false,
        _ => win.fg < 0x808080,
    };
    let mut c = windows(light, win.accent, true);
    c.accent = hex(text("accent_color")).map_or(c.accent, |v| v.0);
    let material = text("backdrop");
    if light {
        c.bg = 0xffffff;
        c.bar = 0xebebeb;
        c.body = 35;
        c.head = 38
    } else {
        c.bg = 0x141414;
        c.bar = 0x202020;
        c.body = 33;
        c.head = 38
    }
    if material == "glass" {
        let amount = root
            .get("hg_surface")
            .and_then(|v| v.as_integer())
            .unwrap_or(50)
            .clamp(0, 100) as u8;
        c.head = 60 - (amount as u16 * 3 / 10) as u8;
        c.body = if light {
            60 - amount / 3
        } else {
            66 - amount / 3
        };
    }
    if let Some(tint) = root
        .get("tint")
        .and_then(|v| v.as_integer())
        .filter(|x| (0..=0xffffff).contains(x))
    {
        for col in [&mut c.bg, &mut c.bar] {
            let blend = |n: u32| (((*col >> n) & 255) * 3 + ((tint as u32 >> n) & 255)) / 4;
            *col = blend(16) << 16 | blend(8) << 8 | blend(0);
        }
    }
    if let Some(section) = custom.and_then(|v| v.get(if light { "light" } else { "dark" })) {
        for key in [
            "window_bg",
            "titlebar_bg",
            "bar_bg",
            "content_bg",
            "text",
            "accent",
        ] {
            if let Some((rgb, a)) = section.get(key).and_then(|v| v.as_str()).and_then(hex) {
                match key {
                    "text" => c.fg = rgb,
                    "accent" => c.accent = rgb,
                    "content_bg" => {
                        c.bg = rgb;
                        c.body = a.unwrap_or(c.body)
                    }
                    _ => {
                        c.bar = rgb;
                        c.head = a.unwrap_or(c.head);
                        if key == "window_bg" {
                            c.bg = rgb;
                            c.body = c.head
                        }
                    }
                }
            }
        }
    }
    if mode == "black" {
        c.bar = 0;
        c.bg = 0;
        c.fg = 0xffffff
    }
    if mode == "black" || material == "solid" || win.head == 0 {
        c.body = 0;
        c.head = 0
    }
    c
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn read_settings() {
        let win = windows(false, 0xff0011, true);
        let root = "theme='light'\naccent_color='#48e'\nbackdrop='glass'\nhg_surface=50"
            .parse()
            .unwrap();
        let t = "[light]\ncontent_bg='#123456CC'\ntext='#101010'"
            .parse()
            .unwrap();
        let c = rusty(win, &root, Some(&t));
        assert_eq!(
            (c.accent, c.bg, c.fg, c.head, c.body),
            (0x4488ee, 0x123456, 0x101010, 45, 20)
        );
        assert!(!safe_name("../x"));
        assert!(safe_name("Solarized"));
    }
    #[test]
    fn freeze_keeps_style() {
        let mut p = Panel::default();
        p.opt.source = 1;
        p.opt.follow_alpha = true;
        let mut s = Sources {
            windows: windows(true, 0x7700ff, true),
            rusty: None,
        };
        let c = p.colors(s);
        p.freeze(s);
        s.windows = windows(false, 1, false);
        assert_eq!(p.colors(s), c);
        let mut q = Panel {
            title: "Other".into(),
            ..Panel::default()
        };
        q.copy_style(&p);
        assert_eq!(q.title, "Other");
        assert_eq!(q.colors(s), c)
    }
    #[test]
    fn oled() {
        let c = rusty(
            windows(true, 0, true),
            &"theme='black'".parse().unwrap(),
            None,
        );
        assert_eq!((c.bg, c.bar, c.body, c.head), (0, 0, 0, 0))
    }
}
#[test]
fn follow_and_local_alpha() {
    let mut p = Panel::default();
    p.opt.source = 2;
    p.opt.follow_alpha = true;
    let win = windows(false, 0x4488aa, true);
    let mut sources = Sources {
        windows: win,
        rusty: None,
    };
    assert_eq!(p.colors(sources), win);
    let rf = rusty(
        win,
        &"theme='system'\naccent_color='#ef9911'\nbackdrop='solid'"
            .parse()
            .unwrap(),
        None,
    );
    sources.rusty = Some(rf);
    assert_eq!(p.colors(sources).accent, 0xef9911);
    assert_eq!(p.colors(sources).body, 0);
    p.opt.follow_alpha = false;
    p.body_transparency = Some(40);
    assert_eq!(p.colors(sources).body, 40);
    p.black_body = true;
    assert_eq!(p.colors(sources).bg, 0);
}
#[test]
fn copy_does_not_replace_content() {
    let mut p = Panel {
        title: "Launchers".into(),
        pins: vec!["test".into()],
        x: 123,
        folder: Some("Games".into()),
        ..Panel::default()
    };
    let old = p.clone();
    let mut source = Panel::default();
    source.opt.source = 2;
    source.opt.snap = false;
    source.opt.delay = 700;
    p.copy_style(&source);
    assert_eq!(p.opt.source, 2);
    p.opt.source = 0;
    assert_eq!(p, old);
}
#[test]
fn independent_name() {
    let mut p = Panel::default();
    let old = p.colors(Sources::default());
    p.opt.name_color = Some(0xacdef0);
    p.opt.name_transparency = 37;
    assert_eq!(p.colors(Sources::default()), old);
    let mut q = Panel::default();
    q.copy_style(&p);
    assert_eq!(q.title_color(old), 0xacdef0);
    assert_eq!(q.opt.name_transparency, 37);
    let legacy: Options = serde_json::from_str("{}").unwrap();
    assert_eq!((legacy.name_color, legacy.name_transparency), (None, 0));
}
