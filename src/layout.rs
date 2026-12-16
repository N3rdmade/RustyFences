use super::*;
use motion::Box2;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Divider {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub color: u32,
    pub fade: u8,
    pub radius: i32,
}
impl Divider {
    pub fn new(vertical: bool, w: i32, h: i32) -> Self {
        let (width, height) = if vertical {
            (3, (h - 32).max(1))
        } else {
            ((w - 32).max(1), 3)
        };
        Self {
            x: (w - width) / 2,
            y: (h - height) / 2,
            w: width,
            h: height,
            color: 0xb6dfff,
            fade: 28,
            radius: 4,
        }
    }
    pub fn draw(&self, buf: &mut [u32], w: i32, h: i32) {
        let r = self.radius.min(self.w / 2).min(self.h / 2).max(0) as f32;
        let a = appearance::opacity(self.fade);
        let ch = |s: u32| (((self.color >> s) & 255) * a + 127) / 255;
        let color = a << 24 | ch(16) << 16 | ch(8) << 8 | ch(0);
        for y in self.y.max(0)..(self.y + self.h).min(h - HEADER) {
            for x in self.x.max(0)..(self.x + self.w).min(w) {
                let dx = (r - (x - self.x).min(self.x + self.w - 1 - x) as f32 - 0.5).max(0.);
                let dy = (r - (y - self.y).min(self.y + self.h - 1 - y) as f32 - 0.5).max(0.);
                if dx * dx + dy * dy <= r * r {
                    let k = ((HEADER + y) * w + x) as usize;
                    buf[k] = raster::composite(color, buf[k]);
                }
            }
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub side: i32,
    pub keep_horizontal: bool,
    pub letter_size: u8,
    pub letter_gap: u8,
    pub glass: bool,
    pub light: bool,
    pub title_font: String,
    pub icon_font: String,
    pub bars: Vec<Divider>,
    pub pages: Vec<Panel>,
    pub active: usize,
}
impl Layout {
    pub fn size(&self) -> i32 {
        if self.letter_size == 0 {
            18
        } else {
            self.letter_size.clamp(10, 32) as i32
        }
    }
    pub fn lettering(&self, height: i32, n: i32) -> (i32, i32, i32) {
        let step = (height / n.max(1)).clamp(10, self.size() + self.letter_gap.min(12) as i32);
        (self.size().min(step), step, n.min(height / step))
    }
    pub fn normalize(&mut self) {
        self.side = self.side.clamp(-1, 1);
        self.active = self.active.min(self.pages.len());
        for d in &mut self.bars {
            d.x = d.x.clamp(0, 6000);
            d.y = d.y.clamp(0, 4000);
            d.w = d.w.clamp(1, 6000);
            d.h = d.h.clamp(1, 4000);
            d.fade = d.fade.min(95);
            d.radius = d.radius.clamp(0, 200);
        }
    }
}
impl Panel {
    pub fn tab_count(&self) -> usize {
        self.panel.pages.len() + 1
    }
    pub fn tab_name(&self, index: usize) -> &str {
        let i = self.panel.active;
        if index == i {
            &self.title
        } else {
            &self.panel.pages[index - usize::from(index > i)].title
        }
    }
    fn frame_from(&mut self, p: &Panel) {
        self.x = p.x;
        self.y = p.y;
        self.w = p.w;
        self.h = p.h;
        self.area = p.area;
        self.extra.edge_gap = p.extra.edge_gap;
        self.hover = p.hover;
        self.rolled = p.rolled;
        self.panel.side = p.panel.side;
        self.panel.keep_horizontal = p.panel.keep_horizontal;
        self.extra.disable_draw = p.extra.disable_draw;
        self.extra.locked = p.extra.locked;
        self.extra.chain_size = p.extra.chain_size;
        self.extra.group = p.extra.group;
    }
    pub fn combine(&mut self, mut incoming: Panel) {
        let mut tabs = std::mem::take(&mut incoming.panel.pages);
        let pos = incoming.panel.active.min(tabs.len());
        incoming.panel.active = 0;
        tabs.insert(pos, incoming);
        self.panel.pages.extend(tabs);
    }
    pub fn switch(&mut self, index: usize) {
        let i = self.panel.active;
        if index == i || index >= self.tab_count() {
            return;
        }
        let mut tabs = std::mem::take(&mut self.panel.pages);
        self.panel.active = 0;
        let mut next = tabs.remove(index - usize::from(index > i));
        next.normalize();
        next.frame_from(self);
        std::mem::swap(self, &mut next);
        tabs.insert(i - usize::from(i > index), next);
        self.panel.pages = tabs;
        self.panel.active = index;
    }
    pub fn detach(&mut self) -> Option<Panel> {
        if self.panel.pages.is_empty() {
            return None;
        }
        let idx = self.panel.active;
        self.switch(if idx == 0 { 1 } else { idx - 1 });
        let mut detached = self.panel.pages.remove(idx.saturating_sub(1));
        if idx == 0 {
            self.panel.active = 0;
        }
        detached.frame_from(self);
        detached.panel.side = 0;
        detached.panel.keep_horizontal = false;
        detached.x += 48;
        detached.y += 58;
        detached.area = None;
        Some(detached)
    }
    pub fn frame(&self, work: Box2, roll: i32) -> Box2 {
        if self.panel.side == 0 {
            let y = motion::top(self.y, roll, work);
            return Box2(self.x, y, self.x + self.w, y + roll);
        }
        let length = (self.h - HEADER).min(work.3 - work.1).max(1);
        let y = self.y.clamp(work.1, (work.3 - length).max(work.1));
        let width = (HEADER + (roll - HEADER).max(0) * self.w / (self.h - HEADER).max(1))
            .min(work.2 - work.0);
        let x = if self.panel.side < 0 {
            work.0
        } else {
            work.2 - width
        };
        Box2(x, y, x + width, y + length)
    }
    pub fn logical(&self, x: i32, y: i32, width: i32) -> (i32, i32) {
        let side = self.panel.side;
        if side == 0 {
            return (x, y);
        }
        let length = self.h - HEADER;
        let t = y;
        let pad = (length - self.w).max(0) / 2;
        if side < 0 && x < HEADER || side > 0 && x >= width - HEADER {
            return (t - pad, HEADER / 2);
        }
        (
            if side < 0 {
                x - HEADER
            } else {
                x + self.w - (width - HEADER)
            },
            y + HEADER,
        )
    }
    pub fn title_width(&self) -> i32 {
        if self.panel.side == 0 {
            self.w
        } else {
            self.w.min(self.h - HEADER)
        }
    }
}
pub fn side_pixels(src: &[u32], stride: i32, length: i32, width: i32, side: i32, dst: &mut [u32]) {
    let pad = (length - stride).max(0) / 2;
    for y in 0..length {
        let t = if side < 0 { length - 1 - y } else { y };
        let start = (y * width) as usize;
        for x in 0..HEADER.min(width) {
            let u = if side < 0 { x } else { width - 1 - x };
            let v = (t - pad).clamp(0, stride - 1);
            dst[start + u as usize] = src[(x * stride + v) as usize];
        }
        let n = (width - HEADER).clamp(0, stride);
        if n > 0 {
            let from = ((y + HEADER) * stride + if side < 0 { 0 } else { stride - n }) as usize;
            let to = start + if side < 0 { HEADER as usize } else { 0 };
            dst[to..to + n as usize].copy_from_slice(&src[from..from + n as usize]);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mixed_tabs() {
        let mut p = Panel::default();
        p.title = "Monitor".into();
        p.extra.kind = 1;
        let mut q = Panel::default();
        q.title = "Work".into();
        q.extra.kind = 0;
        q.w = 540;
        p.combine(q);
        p.combine(Panel::default());
        p.switch(2);
        p.switch(1);
        assert_eq!((p.extra.kind, p.w), (0, 420));
        assert_eq!(p.tab_name(0), "Monitor");
        assert_eq!(p.tab_name(2), "Favorites");
        let saved = serde_json::to_vec(&p).unwrap();
        let mut p: Panel = serde_json::from_slice(&saved).unwrap();
        let tab = p.detach().unwrap();
        assert_eq!(tab.extra.kind, 0);
        assert_eq!(p.extra.kind, 1);
        assert_eq!(p.tab_count(), 2);
        assert_eq!(p.detach().unwrap().extra.kind, 1);
        assert_eq!(p.title, "Favorites");
    }
    #[test]
    fn edges() {
        let mut p = Panel::default();
        let a = Box2(-1920, -50, 0, 1030);
        for side in [-1, 1] {
            p.panel.side = side;
            let mut prev = 0;
            for h in HEADER..=p.h {
                let Box2(x, _, r, _) = p.frame(a, h);
                assert!(r - x >= prev);
                prev = r - x;
                if side < 0 {
                    assert_eq!(x, a.0)
                } else {
                    assert_eq!(r, a.2)
                }
            }
            assert_eq!(prev, p.w + HEADER);
            let mut src = vec![0; (p.w * p.h) as usize];
            for (i, v) in src.iter_mut().enumerate() {
                *v = i as u32;
            }
            let mut dst = vec![0; (prev * (p.h - HEADER)) as usize];
            side_pixels(&src, p.w, p.h - HEADER, prev, side, &mut dst);
            let x = if side < 0 { HEADER + 60 } else { 60 };
            assert_eq!(p.logical(x, 37, prev), (60, 81));
            assert_eq!(dst[(37 * prev + x) as usize], (81 * p.w + 60) as u32);
        }
    }
    #[test]
    fn bars() {
        let mut dst = vec![0; 400 * 300];
        for v in [true, false] {
            let d = Divider::new(v, 400, 256);
            d.draw(&mut dst, 400, 300);
        }
        assert!(dst[..400 * 44].iter().all(|v| *v == 0));
        assert_ne!(dst[172 * 400 + 200], 0);
    }
}
#[test]
fn every_tab_order() {
    let mut p = Panel::default();
    p.title = "0".into();
    for i in 1..7 {
        let mut q = Panel::default();
        q.title = i.to_string();
        p.combine(q);
    }
    for i in [4, 2, 6, 1, 0, 5, 3, 1, 6, 0] {
        p.switch(i);
        assert_eq!(p.title, i.to_string());
        for j in 0..7 {
            assert_eq!(p.tab_name(j), j.to_string());
        }
        let mut q = p.clone();
        assert_eq!(q.detach().unwrap().title, i.to_string());
        assert!(q.panel.active < q.tab_count());
        let mut k = 0;
        for j in 0..7 {
            if j != i {
                assert_eq!(q.tab_name(k), j.to_string());
                k += 1;
            }
        }
    }
}
#[test]
fn adaptive() {
    let mut p = Panel::default();
    p.panel.glass = true;
    p.transparency = 72;
    p.body_transparency = Some(72);
    p.extra.acrylic = true;
    let colors = |p: &Panel| p.colors(Default::default());
    assert_eq!(colors(&p).head, 40);
    p.panel.light = true;
    assert_eq!(colors(&p).body, 40);
    p.extra.acrylic = false;
    assert_eq!(colors(&p).body, 14);
    p.panel.light = false;
    assert_eq!(colors(&p).body, 18);
}
#[test]
fn old_and_cancel() {
    let mut obj = serde_json::to_value(Panel::default()).unwrap();
    obj.as_object_mut().unwrap().remove("panel");
    let mut p: Panel = serde_json::from_value(obj).unwrap();
    let old = p.clone();
    p.panel.bars.push(Divider::new(true, 420, 300));
    p.panel.title_font = "Test".into();
    p.panel.side = 1;
    appearance::finish(&mut p, &mut 0, old.clone(), 0, false);
    assert_eq!(p, old);
}
#[test]
fn upright_both_edges() {
    let mut p = Panel::default();
    p.panel = serde_json::from_str(r#"{"auto_side":false}"#).unwrap();
    assert!(!p.panel.keep_horizontal);
    assert_eq!(p.panel.lettering(250, 9), (18, 18, 9));
    p.panel.letter_gap = 3;
    assert_eq!(p.panel.lettering(250, 9), (18, 21, 9));
    assert_eq!(p.panel.lettering(120, 9), (13, 13, 9));
    for side in [-1, 1] {
        p.panel.side = side;
        let x = if side < 0 { 10 } else { 290 };
        assert!(p.logical(x, 20, 300).0 < p.logical(x, 100, 300).0);
    }
}
#[test]
fn retire_mail() {
    let mut monitor = Panel::default();
    monitor.extra.kind = 1;
    monitor.extra.graph = 3;
    let mut old = Panel::default();
    old.extra.kind = 2;
    let mut a = old.clone();
    a.combine(monitor.clone());
    a.combine(Panel::default());
    a.normalize();
    assert_eq!((a.extra.kind, a.extra.graph, a.tab_count()), (1, 3, 2));
    monitor.combine(old.clone());
    monitor.normalize();
    assert_eq!(monitor.tab_count(), 1);
    old.normalize();
    assert_eq!(old.extra.kind, 0);
}

impl Panel {
    // A fixed orientation uses the existing automatic edge switch plus the current side.
    pub fn orientation(&self) -> usize {
        if !self.panel.keep_horizontal {
            0
        } else {
            match self.panel.side {
                -1 => 2,
                1 => 3,
                _ => 1,
            }
        }
    }
    pub fn orient(&mut self, mode: usize, a: Box2) {
        if self.extra.chain && !self.extra.chain_bar {
            return;
        }
        let old = self.panel.side;
        let right = old > 0 || self.x + self.w == a.2;
        let left = old < 0 || self.x == a.0;
        let side = match mode {
            1 => 0,
            2 => -1,
            3 => 1,
            _ if !self.opt.snap => 0,
            _ if old != 0 => old,
            _ if self.y == a.1 || self.y + self.height(false) == a.3 => 0,
            _ if left => -1,
            _ if right => 1,
            _ => 0,
        };
        self.panel.keep_horizontal = mode != 0;
        self.panel.side = side;
        self.area = Some(a);
        let (w, h) = if self.extra.chain {
            chain::dimensions(self)
        } else {
            (
                self.w,
                if side != 0 {
                    self.h - HEADER
                } else {
                    self.height(false)
                },
            )
        };
        self.x = match side {
            -1 => a.0,
            1 => a.2 - w,
            _ if right => a.2 - w,
            _ => self.x,
        }
        .clamp(a.0, (a.2 - w).max(a.0));
        self.y = self.y.clamp(a.1, (a.3 - h).max(a.1));
    }
}
#[test]
fn fixed_titles() {
    for chain in [false, true] {
        let mut p = Panel::default();
        p.extra.chain = chain;
        p.extra.chain_bar = chain;
        let a = Box2(-1920, 0, 0, 1080);
        for mode in [2, 3, 1, 0] {
            p.orient(mode, a);
            p.normalize();
            let copy: Panel = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
            assert_eq!(copy.orientation(), mode);
            if mode == 3 {
                assert_eq!(copy.x, if chain { -HEADER } else { -p.w });
            }
            if mode == 1 {
                assert_eq!(copy.x, -p.w);
            }
        }
    }
}
