use crate::motion::Box2;
pub fn direction(a: Box2, x: i32, y: i32) -> (i32, i32, i32) {
    let gaps = [
        (x - a.0, 1, 0, a.2 - x),
        (a.2 - x, -1, 0, x - a.0),
        (y - a.1, 0, 1, a.3 - y),
        (a.3 - y, 0, -1, y - a.1),
    ];
    let (_, dx, dy, d) = gaps
        .into_iter()
        .filter(|v| v.3 >= 124)
        .min_by_key(|v| v.0)
        .unwrap_or(gaps[0]);
    (dx, dy, ((d - 46) / 76).max(1))
}
pub fn travel(i: i32, ms: u64) -> f32 {
    let t = ((ms as f32 - i as f32 * 38.) / 295.).clamp(0., 1.) - 1.;
    (1. + 2.3 * t * t * t + 1.3 * t * t) * 76. * (i + 1) as f32
}
#[test]
fn directions() {
    let a = Box2(-1920, 0, 0, 1080);
    for (x, y, dx, dy) in [
        (-1880, 500, 1, 0),
        (-40, 500, -1, 0),
        (-900, 40, 0, 1),
        (-900, 1040, 0, -1),
    ] {
        let (u, v, n) = direction(a, x, y);
        assert_eq!((u, v), (dx, dy));
        assert!(n > 0);
    }
    assert!(travel(0, 35) > 0.);
    assert!(travel(1, 35).abs() < 0.01);
    assert_eq!(travel(3, 1000), 304.);
}
pub fn dimensions(p: &crate::Panel) -> (i32, i32) {
    if p.extra.chain_bar && p.panel.side != 0 {
        (crate::HEADER, p.h - crate::HEADER)
    } else if p.extra.chain_bar {
        (p.w, crate::HEADER)
    } else {
        let s = icon_size(p);
        (s, height(s, p.extra.gaming))
    }
}
pub const ICON_MIN: i32 = 48;
pub const ICON_MAX: i32 = 512;
pub fn height(n: i32, game: bool) -> i32 {
    if game {
        (n * 649 + 446) / 893
    } else {
        n
    }
}
pub fn effective_gap(p: &crate::Panel) -> i16 {
    let g = p.extra.edge_gap;
    if p.extra.chain && !p.extra.chain_bar {
        g.max((20 - dimensions(p).1) as i16)
    } else {
        g.max(-32)
    }
}
pub fn reset_icon(p: &mut crate::Panel, a: Box2) {
    let (w, b) = dimensions(p);
    let right = p.x + w >= a.2 - 14;
    let bottom = p.y + b >= a.3 - 14;
    p.extra.chain_size = 0;
    p.extra.edge_gap = 0;
    let (nw, nb) = dimensions(p);
    if right {
        p.x = a.2 - nw
    } else if p.x <= a.0 + 14 {
        p.x = a.0
    }
    if bottom {
        p.y = a.3 - nb
    } else if p.y <= a.1 + 14 {
        p.y = a.1
    }
    dock(p, a, 0)
}

pub fn icon_size(p: &crate::Panel) -> i32 {
    match p.extra.chain_size {
        0 if p.extra.gaming => 288,
        0 => 76,
        n => (n as i32).clamp(ICON_MIN, ICON_MAX),
    }
}
/// Stores a size chosen by dragging an edge or corner.
pub fn resize(p: &mut crate::Panel, w: i32, h: i32) {
    if !p.extra.chain_bar {
        p.extra.chain_size = w.max(h).clamp(ICON_MIN, ICON_MAX) as u16;
    } else if p.panel.side == 0 {
        p.w = w.clamp(255, 6000);
    } else {
        p.h = (h + crate::HEADER).clamp(164, 4000);
    }
}
#[test]
fn resizing() {
    let mut p = crate::Panel::default();
    p.extra.chain = true;
    resize(&mut p, 140, 120);
    assert_eq!(dimensions(&p), (140, 140));
    resize(&mut p, 9, 9);
    assert_eq!(dimensions(&p), (48, 48));
    p.extra.chain_bar = true;
    resize(&mut p, 600, 44);
    assert_eq!(dimensions(&p), (600, 44));
    p.panel.side = 1;
    resize(&mut p, 44, 500);
    assert_eq!(dimensions(&p), (44, 500));
    assert_eq!(p.extra.chain_size, 48);
}
pub fn bar_route(a: Box2, r: Box2) -> (i32, i32, i32, i32, i32) {
    let (cx, cy) = ((r.0 + r.2) / 2, (r.1 + r.3) / 2);
    let gaps = [
        (r.1 - a.1, cx, r.3 - 38, 0, 1, a.3 - r.3),
        (a.3 - r.3, cx, r.1 + 38, 0, -1, r.1 - a.1),
        (r.0 - a.0, r.2 - 38, cy, 1, 0, a.2 - r.2),
        (a.2 - r.2, r.0 + 38, cy, -1, 0, r.0 - a.0),
    ];
    let (_, x, y, dx, dy, d) = gaps
        .into_iter()
        .filter(|g| g.5 >= 86)
        .min_by_key(|g| g.0)
        .unwrap_or(gaps[0]);
    (x, y, dx, dy, ((d - 8) / 76).max(1))
}
#[test]
fn collapsed_bar() {
    let mut p = crate::Panel::default();
    p.extra.chain = true;
    assert_eq!(dimensions(&p), (76, 76));
    p.extra.chain_bar = true;
    assert_eq!(dimensions(&p), (p.w, 44));
    let a = Box2(0, 0, 1920, 1080);
    assert_eq!(bar_route(a, Box2(0, 70, 420, 114)).2, 1);
    for (r, dir) in [
        (Box2(550, 0, 970, 44), (0, 1)),
        (Box2(0, 450, 420, 494), (1, 0)),
        (Box2(1500, 450, 1920, 494), (-1, 0)),
        (Box2(550, 1036, 970, 1080), (0, -1)),
    ] {
        let (_, _, dx, dy, _) = bar_route(a, r);
        assert_eq!((dx, dy), dir);
    }
}
pub fn dock(p: &mut crate::Panel, a: Box2, side: i32) {
    p.panel.side = if p.extra.chain_bar { side } else { 0 };
    let (w, h) = dimensions(p);
    if side < 0 {
        p.x = a.0
    } else if side > 0 {
        p.x = a.2 - w
    }
    p.x = p.x.clamp(a.0, (a.2 - w).max(a.0));
    p.y = p.y.clamp(a.1, (a.3 - h).max(a.1));
    p.area = Some(a);
}
pub fn switch(p: &mut crate::Panel, bar: bool) {
    let Some(a) = p.area else {
        p.extra.chain_bar = bar;
        return;
    };
    let (w, h) = if p.extra.chain {
        dimensions(p)
    } else {
        (p.w, p.height(false))
    };
    let right = p.x + w == a.2;
    let bottom = p.y + h == a.3;
    let side = if p.panel.keep_horizontal || !p.opt.snap {
        0
    } else if p.panel.side != 0 {
        p.panel.side
    } else if p.x == a.0 {
        -1
    } else if right {
        1
    } else {
        0
    };
    p.extra.chain = true;
    p.extra.chain_bar = bar;
    dock(p, a, side);
    let (nw, nh) = dimensions(p);
    if right {
        p.x = (a.2 - nw).max(a.0)
    }
    if bottom {
        p.y = (a.3 - nh).max(a.1)
    }
}
#[test]
fn switched_side() {
    for side in [-1, 1] {
        let mut p = crate::Panel::default();
        p.extra.chain = true;
        p.y = 40;
        p.x = if side < 0 { -1920 } else { -76 };
        p.area = Some(Box2(-1920, 0, 0, 1080));
        switch(&mut p, true);
        assert_eq!(p.panel.side, side);
        assert_eq!(dimensions(&p).0, 44);
        assert_eq!(p.x, if side < 0 { -1920 } else { -44 });
        switch(&mut p, false);
        assert_eq!(dimensions(&p), (76, 76));
        assert_eq!(p.x, if side < 0 { -1920 } else { -76 });
    }
}
#[test]
fn swaps_in_scrolled_chain() {
    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let s = Route {
            inner: Default::default(),
            manual: false,
            band: 0.,
            rings: 1,
            center: (-400, 300),
            line: (dx * 76, dy * 76),
            hit: 44,
            radius: 0.,
            angle: 0.,
            step: 0.,
            count: 3,
            offset: 2,
        };
        let mut g = crate::glide::Glide::default();
        let at = s.slot(-400 + dx * 228, 300 + dy * 228).unwrap();
        assert_eq!(at, 4);
        assert_eq!(s.slot(-400 + dy * 100, 300 + dx * 100), None);
        g.update(crate::glide::Mode::Hold(2, at), 5, 5, 0);
        assert_eq!(g.cells, [0, 1, 4, 3, 2]);
    }
}
pub fn logo() -> &'static Vec<u32> {
    static LOGO: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();
    LOGO.get_or_init(|| logo_at(76))
}
/// The launcher artwork scaled from its full resolution source.
pub fn logo_at(n: usize) -> Vec<u32> {
    crate::raster::scale_frame(source(), 1024, 1024, n, n)
}
fn source() -> &'static [u32] {
    static SOURCE: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();
    let src = SOURCE.get_or_init(|| {
        include_bytes!("win/GameLaunchers.bgra")
            .chunks_exact(4)
            .map(|b| {
                let a = b[3] as u32;
                let c = |i: usize| (b[i] as u32 * a + 127) / 255;
                a << 24 | c(2) << 16 | c(1) << 8 | c(0)
            })
            .collect::<Vec<_>>()
    });
    src
}
pub fn game_pixels(w: usize, h: usize) -> Vec<u32> {
    static TRIM: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();
    let src = TRIM.get_or_init(|| {
        source()
            .chunks_exact(1024)
            .skip(189)
            .take(649)
            .flat_map(|r| r[66..959].iter().copied())
            .collect()
    });
    crate::raster::scale_frame(src, 893, 649, w, h)
}

#[test]
fn visible_game_folder() {
    let small = crate::raster::scale_frame(logo(), 76, 76, 40, 40);
    for pixels in [logo().as_slice(), small.as_slice()] {
        assert!(pixels.iter().filter(|v| *v >> 24 > 200).count() > pixels.len() / 3);
        assert!(pixels.iter().any(|v| v & 255 > 200 && v >> 24 > 200));
        assert_eq!(pixels[0], 0);
    }
}
#[test]
fn reorder_chain_then_reload() {
    use crate::glide::{Glide, Mode};
    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let mut p = crate::Panel::default();
        p.extra.chain = true;
        p.extra.edge_gap = 37;
        p.radius = 22;
        p.pins = ["A", "B", "C", "D", "E"]
            .map(std::path::PathBuf::from)
            .to_vec();
        let strip = Route {
            inner: Default::default(),
            manual: false,
            band: 0.,
            rings: 1,
            center: (-300, 400),
            line: (dx * 76, dy * 76),
            hit: 44,
            radius: 0.,
            angle: 0.,
            step: 0.,
            count: 3,
            offset: 1,
        };
        let mut g = Glide::default();
        for i in 1..=3 {
            let dest = strip.slot(-300 + dx * 76 * i, 400 + dy * 76 * i).unwrap();
            g.update(Mode::Hold(1, dest), 5, 5, i as u64 * 20);
        }
        p.order = g.order(&p.items().0);
        g.settle();
        let mut loaded: crate::Panel =
            serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        loaded.normalize();
        assert_eq!(
            loaded.items().0,
            ["A", "C", "D", "B", "E"].map(std::path::PathBuf::from)
        );
        assert_eq!((loaded.extra.edge_gap, loaded.radius), (37, 22));
    }
}

/// What a dragged icon is over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    /// Another icon, which it swaps places with.
    Item(usize),
    /// A free place: a ring (0 is the outer ring) and an angle in degrees.
    Seat(u8, f32),
}
/// An extra ring inside the main one. Items continue in order after the outer ring.
#[derive(Clone, Copy, Default)]
pub struct Ring {
    pub radius: f32,
    pub count: i32,
    pub angle: f32,
    pub step: f32,
}
#[derive(Clone, Copy)]
pub struct Route {
    pub inner: [Ring; 2],
    /// Arranged by hand (see `rings`): icon positions come from the table set by `arranged`.
    pub manual: bool,
    /// Half the distance between neighbouring icons when arranged by hand.
    pub band: f32,
    /// Rings drawn when arranged by hand.
    pub rings: u8,
    pub center: (i32, i32),
    pub count: i32,
    pub offset: usize,
    pub line: (i32, i32),
    pub hit: i32,
    pub radius: f32,
    pub angle: f32,
    pub step: f32,
}
/// Positions for the layout arranged by hand. Only one chain is open at a time, and `Route`
/// is a small `Copy` value, so the positions live here rather than in it.
#[derive(Default)]
struct Table {
    items: Vec<(i32, i32, u8)>,
    spots: Vec<crate::rings::Spot>,
    grips: [(i32, i32); 3],
}
thread_local! {
    static TABLE: std::cell::RefCell<Table> = std::cell::RefCell::new(Table::default());
}
impl Route {
    /// A route for icons arranged by hand. `seats` has one seat per file, in order (see
    /// `rings::settle`). `lifted` is an icon being dragged, whose neighbours are free to land on.
    pub fn arranged(
        geo: &crate::rings::Geometry,
        files: &[std::path::PathBuf],
        seats: &[crate::rings::Seat],
        lifted: Option<usize>,
    ) -> Self {
        let items = seats
            .iter()
            .map(|s| {
                let p = geo.point(s.ring as usize, s.angle);
                (p.0, p.1, s.ring)
            })
            .collect();
        let table = Table {
            items,
            spots: crate::rings::spots(geo, files, seats, lifted),
            grips: geo.grips(),
        };
        TABLE.with(|t| *t.borrow_mut() = table);
        Route {
            inner: Default::default(),
            manual: true,
            band: geo.pitch() / 2.,
            rings: geo.rings as u8,
            center: geo.center,
            count: files.len() as i32,
            offset: 0,
            line: (0, 0),
            hit: geo.size / 2 + 6,
            radius: geo.radius as f32,
            angle: 0.,
            step: geo.pitch(),
        }
    }
    /// For each ring, how many icons are on it and how many places it has in all.
    pub fn ring_fill(self) -> Vec<(usize, usize)> {
        TABLE.with(|t| {
            let t = t.borrow();
            (0..self.rings)
                .map(|k| {
                    let on = t.items.iter().filter(|i| i.2 == k).count();
                    let free = t.spots.iter().filter(|s| s.ring == k).count();
                    (on, on + free)
                })
                .collect()
        })
    }
    /// Items on the outer ring. `count` covers every ring.
    pub fn first(self) -> i32 {
        self.count - self.inner[0].count - self.inner[1].count
    }
    pub fn point(self, i: f32) -> (i32, i32) {
        if self.manual {
            return TABLE.with(|t| {
                let t = t.borrow();
                let at = |k: usize| t.items.get(k).map_or(self.center, |v| (v.0, v.1));
                let (lo, hi) = (i.floor().max(0.) as usize, i.ceil().max(0.) as usize);
                let (a, b, f) = (at(lo), at(hi), i - i.floor());
                (
                    a.0 + ((b.0 - a.0) as f32 * f).round() as i32,
                    a.1 + ((b.1 - a.1) as f32 * f).round() as i32,
                )
            });
        }
        let outer = self.first() as f32;
        if i >= outer {
            let second = outer + self.inner[0].count as f32;
            let (ring, local) = if i >= second && self.inner[1].count > 0 {
                (self.inner[1], i - second)
            } else {
                (self.inner[0], i - outer)
            };
            if ring.count > 0 {
                let t = ring.angle + ring.step * local;
                return (
                    self.center.0 + (ring.radius * t.cos()).round() as i32,
                    self.center.1 + (ring.radius * t.sin()).round() as i32,
                );
            }
        }
        let t = self.angle + self.step * i;
        (
            self.center.0 + ((i + 1.) * self.line.0 as f32 + self.radius * t.cos()).round() as i32,
            self.center.1 + ((i + 1.) * self.line.1 as f32 + self.radius * t.sin()).round() as i32,
        )
    }
    /// Free places an icon can be dropped on, as (x, y, ring).
    pub fn ghosts(self) -> Vec<(i32, i32, usize)> {
        if !self.manual {
            return vec![];
        }
        TABLE.with(|t| {
            t.borrow()
                .spots
                .iter()
                .map(|s| (s.x, s.y, s.ring as usize))
                .collect()
        })
    }
    // Gaps inside the manual layout are safe cancellation zones.
    pub fn inside_manual(self, x: i32, y: i32) -> bool {
        self.manual && ((x - self.center.0) as f32).hypot((y - self.center.1) as f32) <= self.radius + self.hit as f32
    }
    /// Where a dragged icon lands: the nearest icon or free place. When arranged by hand there
    /// are no dead zones near the chain.
    pub fn target(self, x: i32, y: i32) -> Option<Target> {
        if !self.manual {
            return self.slot(x, y).map(Target::Item);
        }
        let d2 = |u: i32, v: i32| (x - u).pow(2) + (y - v).pow(2);
        let reach = (self.band * 1.5) as i32;
        let mut best: Option<(i32, Target)> = None;
        let mut offer = |d: i32, t: Target| {
            if d <= reach * reach && best.is_none_or(|(b, _)| d < b) {
                best = Some((d, t))
            }
        };
        TABLE.with(|t| {
            let t = t.borrow();
            for (i, v) in t.items.iter().enumerate() {
                offer(d2(v.0, v.1), Target::Item(i));
            }
            for s in &t.spots {
                offer(d2(s.x, s.y), Target::Seat(s.ring, s.angle));
            }
        });
        best.map(|v| v.1)
    }
    /// Where the ring size, spacing and icon size grips sit.
    pub fn grips(self) -> [(i32, i32); 3] {
        TABLE.with(|t| t.borrow().grips)
    }
    pub fn slot(self, x: i32, y: i32) -> Option<usize> {
        if self.radius == 0. {
            let (u, v) = (x - self.center.0, y - self.center.1);
            let (d, cross, pitch) = if self.line.0 != 0 {
                (u * self.line.0.signum(), v.abs(), self.line.0.abs())
            } else {
                (v * self.line.1.signum(), u.abs(), self.line.1.abs())
            };
            if pitch == 0
                || cross > self.hit
                || d < pitch / 2
                || d >= pitch * self.count + pitch / 2
            {
                return None;
            }
            return Some(self.offset + ((d - pitch / 2) / pitch) as usize);
        }
        (0..self.count)
            .map(|i| {
                let (u, v) = self.point(i as f32);
                ((x - u).pow(2) + (y - v).pow(2), i)
            })
            .min()
            .filter(|(d, _)| *d <= self.hit * self.hit)
            .map(|(_, i)| self.offset + i as usize)
    }
    #[cfg(test)]
    pub fn ring(a: Box2, r: Box2, total: i32, names: bool) -> Option<Self> {
        Self::spaced(a, r, total, names, 0, 0)
    }
    #[cfg(test)]
    pub fn spaced(
        a: Box2,
        r: Box2,
        total: i32,
        names: bool,
        spacing: i16,
        distance: i16,
    ) -> Option<Self> {
        Self::sized(a, r, total, names, spacing, distance, 56)
    }
    pub fn sized(
        a: Box2,
        r: Box2,
        total: i32,
        names: bool,
        spacing: i16,
        distance: i16,
        size: i32,
    ) -> Option<Self> {
        let center = ((r.0 + r.2) / 2, (r.1 + r.3) / 2);
        let spacing = spacing.clamp(-40, 100);
        let distance = distance.clamp(-96, 320);
        let side = (size / 2 + 18).max(if names { 39 } else { 0 });
        let clearance = (side + distance.min(0) as i32).max(size / 2 + 2);
        let vertical = clearance + if names { 18 } else { 0 };
        let pad = if names { side + 18 } else { side };
        let pitch = ((if names { 131.0 } else { 84.0 })
            + (size - 56) as f32
            + spacing as f32
            + (distance.min(0) as f32 * 0.35))
            .max(if names {
                (size + 24).max(76) as f32
            } else {
                (size + 2) as f32
            });
        let fit = Fit {
            a,
            r,
            center,
            size,
            side,
            clearance,
            vertical,
            pad,
            pitch,
            spacing,
        };
        let mut best = None;
        let mut capacity = 0;
        let natural = if distance > 0 {
            Self::sized(a, r, total, names, spacing, 0, size)?.radius as i32
        } else {
            108 + spacing.min(100) as i32 / 2
        };
        let start = (natural + distance as i32).max(size / 2 + 4);
        for radius in (start..=840).step_by(6) {
            let Some(q) = fit.candidate(radius, total) else {
                continue;
            };
            if q.count <= capacity {
                continue;
            }
            capacity = q.count;
            best = Some(q);
            if capacity == total {
                break;
            }
        }
        if best.is_none() && distance > 0 {
            return Self::sized(a, r, total, names, spacing, 0, size);
        }
        best
    }
}
/// Everything needed to lay one ring of icons around the launcher.
struct Fit {
    a: Box2,
    r: Box2,
    center: (i32, i32),
    size: i32,
    side: i32,
    clearance: i32,
    vertical: i32,
    pad: i32,
    pitch: f32,
    spacing: i16,
}
impl Fit {
    /// The longest clear arc of a circle with this radius, filled with at most `total` items.
    fn candidate(&self, radius: i32, total: i32) -> Option<Route> {
        use std::f32::consts::{FRAC_PI_2, TAU};
        let (a, r) = (self.a, self.r);
        let mut q = Route {
            inner: Default::default(),
            manual: false,
            band: 0.,
            rings: 1,
            center: self.center,
            count: 1,
            offset: 0,
            line: (0, 0),
            hit: self.size / 2 + 16,
            radius: radius as f32,
            angle: -FRAC_PI_2,
            step: TAU / 360.,
        };
        let mut run = 0;
        let mut longest = 0;
        let mut start = 0;
        for k in 0..720 {
            let (x, y) = q.point((k % 360) as f32);
            if x >= a.0 + self.side
                && x <= a.2 - self.side
                && y >= a.1 + self.pad
                && y <= a.3 - self.pad
                && (x < r.0 - self.clearance
                    || x > r.2 + self.clearance
                    || y < r.1 - self.vertical
                    || y > r.3 + self.vertical)
            {
                run += 1;
                if run > longest {
                    longest = run;
                    start = k + 1 - run
                }
                if run == 360 {
                    break;
                }
            } else {
                run = 0
            }
        }
        if longest == 0 {
            return None;
        }
        let arc = (longest - 1) as f32 * q.step;
        let gap = 2. * (self.pitch / (2. * q.radius)).min(1.).asin();
        let full = longest == 360;
        let n = if self.pitch > 2. * q.radius {
            1
        } else {
            total.min(if full {
                (TAU / gap) as i32
            } else {
                1 + (arc / gap) as i32
            })
        };
        q.count = n;
        q.angle += start as f32 * q.step;
        if n == 1 && !full {
            q.angle += arc / 2.
        }
        if self.spacing != 0 && !full && n > 1 {
            q.angle += (arc - gap * (n - 1) as f32) * 0.5;
        }
        q.step = if full {
            TAU / n as f32
        } else if self.spacing != 0 {
            gap
        } else {
            arc / (n - 1).max(1) as f32
        };
        Some(q)
    }
}
/// Distance between icon centres in the automatic layout.
pub fn auto_pitch(names: bool, size: i32, spacing: i16, distance: i16) -> f32 {
    let (spacing, distance) = (spacing.clamp(-40, 100), distance.clamp(-96, 320));
    ((if names { 131.0 } else { 84.0 })
        + (size - 56) as f32
        + spacing as f32
        + (distance.min(0) as f32 * 0.35))
        .max(if names {
            (size + 24).max(76) as f32
        } else {
            (size + 2) as f32
        })
}
impl Route {
    /// Like `sized`, but items that do not fit on the outer ring continue on up to two
    /// rings inside it. Rings use the same icon size, spacing and distance, and sit one
    /// icon pitch apart. A single ring keeps today's behavior.
    pub fn layered(
        a: Box2,
        r: Box2,
        total: i32,
        names: bool,
        spacing: i16,
        distance: i16,
        size: i32,
        rings: u8,
    ) -> Option<Self> {
        let rings = rings.clamp(1, 3) as usize;
        if rings == 1 {
            return Self::sized(a, r, total, names, spacing, distance, size);
        }
        let (spacing, distance) = (spacing.clamp(-40, 100), distance.clamp(-96, 320));
        let base = Self::sized(a, r, 1, names, spacing, distance, size)?;
        // Reuse the geometry of a one-item layout for clearance, then search rings.
        let center = base.center;
        let side = (size / 2 + 18).max(if names { 39 } else { 0 });
        let clearance = (side + distance.min(0) as i32).max(size / 2 + 2);
        let fit = Fit {
            a,
            r,
            center,
            size,
            side,
            clearance,
            vertical: clearance + if names { 18 } else { 0 },
            pad: if names { side + 18 } else { side },
            pitch: ((if names { 131.0 } else { 84.0 })
                + (size - 56) as f32
                + spacing as f32
                + (distance.min(0) as f32 * 0.35))
                .max(if names {
                    (size + 24).max(76) as f32
                } else {
                    (size + 2) as f32
                }),
            spacing,
        };
        let step = fit.pitch.round() as i32;
        let natural = if distance > 0 {
            Self::layered(a, r, total, names, spacing, 0, size, rings as u8)?.radius as i32
        } else {
            108 + spacing.min(100) as i32 / 2
        };
        let start = (natural + distance as i32).max(size / 2 + 4);
        let mut best: Option<(Self, i32)> = None;
        for radius in (start..=840).step_by(6) {
            let mut main: Option<Self> = None;
            let mut inner = [Ring::default(); 2];
            let mut used = 0;
            for k in 0..rings {
                let ring_radius = radius - k as i32 * step;
                if ring_radius < size / 2 + 4 || used >= total {
                    break;
                }
                let Some(q) = fit.candidate(ring_radius, total - used) else {
                    continue;
                };
                match &mut main {
                    None => main = Some(q),
                    Some(_) => {
                        inner[if inner[0].count == 0 { 0 } else { 1 }] = Ring {
                            radius: q.radius,
                            count: q.count,
                            angle: q.angle,
                            step: q.step,
                        }
                    }
                }
                used += q.count;
            }
            let Some(mut route) = main else { continue };
            route.inner = inner;
            route.count = used;
            if best.as_ref().is_none_or(|(_, n)| used > *n) {
                best = Some((route, used));
            }
            if used >= total {
                break;
            }
        }
        best.map(|v| v.0)
    }
}
#[test]
fn inner_rings_continue_the_chain() {
    let a = Box2(0, 0, 1920, 1080);
    let r = Box2(910, 490, 1010, 590);
    let one = Route::layered(a, r, 40, false, 0, 0, 56, 1).unwrap();
    let three = Route::layered(a, r, 40, false, 0, 0, 56, 3).unwrap();
    assert_eq!(three.count, 40);
    assert!(three.inner[0].count > 0 && three.first() < 40);
    assert!(three.radius < one.radius, "inner rings avoid growing the outer ring");
    // One shared pitch between rings, and never overlapping icons.
    let pts: Vec<_> = (0..three.count).map(|i| three.point(i as f32)).collect();
    for i in 0..pts.len() {
        for j in i + 1..pts.len() {
            let d = (((pts[i].0 - pts[j].0).pow(2) + (pts[i].1 - pts[j].1).pow(2)) as f32).sqrt();
            assert!(d >= 54., "{i} and {j} overlap: {d}");
        }
        assert_eq!(three.slot(pts[i].0, pts[i].1), Some(i));
        assert!(pts[i].0 > 28 && pts[i].0 < 1892 && pts[i].1 > 28 && pts[i].1 < 1052);
    }
    assert!((three.radius - three.inner[0].radius - 84.).abs() < 6.5);
}
#[test]
fn rings_only_when_needed() {
    let a = Box2(0, 0, 1920, 1080);
    let r = Box2(910, 490, 1010, 590);
    for count in [3, 8, 12] {
        let plain = Route::sized(a, r, count, false, 0, 0, 56).unwrap();
        let rings = Route::layered(a, r, count, false, 0, 0, 56, 3).unwrap();
        assert_eq!((rings.count, rings.radius), (plain.count, plain.radius));
        assert_eq!(rings.inner[0].count, 0);
    }
    let same = Route::layered(a, r, 40, false, 20, 30, 56, 1).unwrap();
    let old = Route::sized(a, r, 40, false, 20, 30, 56).unwrap();
    assert_eq!((same.count, same.radius), (old.count, old.radius));
}
#[test]
fn rings_share_spacing_and_distance() {
    let a = Box2(0, 0, 1920, 1080);
    let r = Box2(910, 490, 1010, 590);
    let near = Route::layered(a, r, 40, false, 0, 0, 56, 3).unwrap();
    let wide = Route::layered(a, r, 40, false, 40, 0, 56, 3).unwrap();
    let far = Route::layered(a, r, 40, false, 0, 60, 56, 3).unwrap();
    assert!(wide.radius - wide.inner[0].radius > near.radius - near.inner[0].radius);
    assert!(far.radius > near.radius);
    for q in [near, wide, far] {
        assert_eq!(q.count, 40);
    }
}
#[test]
fn radial_hits_and_bounds() {
    let a = Box2(-1920, 0, 0, 1080);
    for r in [
        Box2(-988, 488, -912, 564),
        Box2(-1952, -32, -1876, 44),
        Box2(-76, 1004, 0, 1080),
        Box2(-1920, 40, -1876, 500),
    ] {
        let mut q = Route::ring(a, r, 8, true).unwrap();
        q.offset = 4;
        assert_eq!(q.count, 8);
        for i in 0..q.count {
            let (x, y) = q.point(i as f32);
            assert_eq!(q.slot(x, y), Some(4 + i as usize));
            assert!(x >= -1874 && x <= -46 && y >= 62 && y <= 1018)
        }
    }
}
#[test]
fn even_circle() {
    let q = Route::ring(Box2(0, 0, 1920, 1080), Box2(920, 500, 1000, 580), 6, true).unwrap();
    assert_eq!(q.point(0.), q.point(6.));
    assert_eq!(q.slot(960, 540), None);
}
#[test]
fn gaming_frame() {
    let mut p = crate::Panel::default();
    p.extra.chain = true;
    p.extra.gaming = true;
    let (w, h) = dimensions(&p);
    assert_eq!((w, h), (288, 209));
    let v = game_pixels(w as usize, h as usize);
    assert_eq!(v.len(), (w * h) as usize);
    for edge in [
        v[..w as usize].to_vec(),
        v[v.len() - w as usize..].to_vec(),
        v.iter().step_by(w as usize).copied().collect(),
        v.iter()
            .skip(w as usize - 1)
            .step_by(w as usize)
            .copied()
            .collect(),
    ] {
        assert!(edge.iter().any(|x| x >> 24 > 20))
    }
    p.extra.edge_gap = -64;
    assert_eq!(effective_gap(&p), -64);
    resize(&mut p, 48, 48);
    assert_eq!(effective_gap(&p), -15);
    p.x = 1920 - 48;
    p.y = 1080 - 35;
    reset_icon(&mut p, Box2(0, 0, 1920, 1080));
    assert_eq!((p.x + w, p.y + h), (1920, 1080));
}
#[test]
fn adjustable_chain() {
    let a = Box2(0, 0, 1920, 1080);
    let r = Box2(910, 490, 1010, 590);
    for count in [2, 6, 12] {
        let normal = Route::ring(a, r, count, false).unwrap();
        let wider = Route::spaced(a, r, count, false, 40, 0).unwrap();
        let further = Route::spaced(a, r, count, false, 40, 70).unwrap();
        assert!(wider.radius > normal.radius);
        assert_eq!(further.radius, wider.radius + 70.);
        assert_eq!(further.count, count);
        for i in 0..count {
            let (x, y) = further.point(i as f32);
            assert_eq!(further.slot(x, y), Some(i as usize))
        }
    }
}
#[test]
fn settings_survive() {
    let mut p = crate::Panel::default();
    p.extra.radial_gap = 22;
    p.extra.radial_distance = 78;
    p.extra.radial_rings = 3;
    for name in ["Wii", "GameCube"] {
        p.extra.systems.push((
            name.into(),
            "Dolphin.exe".into(),
            format!("{name}.ico").into(),
        ))
    }
    let back: crate::Panel = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    assert_eq!(back, p);
}
/// How many rings the Daisy Chain may use. Zero (older layouts) means one.
pub fn rings(p: &crate::Panel) -> u8 {
    p.extra.radial_rings.clamp(1, 3)
}
pub fn radial_size(p: &crate::Panel) -> i32 {
    match p.extra.radial_size {
        0 => 56,
        n => n.clamp(32, 128) as i32,
    }
}
pub fn emulator_pixels(n: usize) -> Vec<u32> {
    static ART: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();
    let art = ART.get_or_init(|| {
        include_bytes!("win/Emulator.bgra")
            .chunks_exact(4)
            .map(|b| {
                let a = b[3] as u32;
                let c = |i: usize| (b[i] as u32 * a + 127) / 255;
                a << 24 | c(2) << 16 | c(1) << 8 | c(0)
            })
            .collect()
    });
    crate::raster::scale_frame(art, 690, 690, n, n)
}
#[test]
fn size_and_hits() {
    let a = Box2(0, 0, 1920, 1080);
    for n in [32, 56, 96, 128] {
        for r in [Box2(0, 0, 124, 124), Box2(900, 480, 1024, 604)] {
            let q = Route::sized(a, r, 10, true, 0, 0, n).unwrap();
            for i in 0..q.count {
                let (x, y) = q.point(i as f32);
                assert_eq!(q.slot(x + n / 2, y), Some(i as usize));
                assert!(y > n / 2 + 20 && x > n / 2)
            }
        }
    }
    let icon = emulator_pixels(124);
    assert_eq!(icon.len(), 124 * 124);
    assert!(icon[62 * 124 + 62] >> 24 > 200);
    assert!(icon[0] >> 24 < 15);
}

#[test]
fn tighter_layout() {
    let a = Box2(0, 0, 1920, 1080);
    let r = Box2(920, 500, 1000, 580);
    let normal = Route::sized(a, r, 4, false, 0, 0, 56).unwrap();
    let compact = Route::sized(a, r, 4, false, -20, -35, 56).unwrap();
    assert!(compact.radius < normal.radius);
    assert_eq!(compact.count, 4);
    let edge = Box2(0, 380, 90, 470);
    let near = Route::sized(a, edge, 5, false, -30, -96, 56).unwrap();
    let wide = Route::sized(a, edge, 5, false, 0, 0, 56).unwrap();
    let chord = |q: Route| 2. * q.radius * (q.step / 2.).sin();
    assert!(chord(near) < chord(wide));
    for i in 0..near.count {
        let (x, y) = near.point(i as f32);
        assert_eq!(near.slot(x, y), Some(i as usize));
    }
    let mut p = crate::Panel::default();
    p.extra.radial_distance = -96;
    p.extra.radial_gap = -40;
    let mut decoded: crate::Panel =
        serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    decoded.normalize();
    assert_eq!(decoded.extra, p.extra)
}

// Keep the hit cells stable when the artwork is inset.
pub fn artwork_size(p: &crate::Panel) -> i32 {
    radial_size(p) - 2 * i32::from(p.extra.chain_padding.min(12))
}

impl Route {
    // The first center is measured from the launcher. Subsequent centers use
    // the pitch, so changing spacing never shifts the first item.
    pub fn straight(
        area: Box2,
        origin: (i32, i32),
        dir: (i32, i32),
        total: i32,
        size: i32,
        names: bool,
        spacing: i16,
        distance: i16,
    ) -> Self {
        let (x, y) = origin;
        let (dx, dy) = dir;
        let room = match (dx, dy) {
            (1, _) => area.2 - x,
            (-1, _) => x - area.0,
            (_, 1) => area.3 - y,
            _ => y - area.1,
        };
        let label = if names && dy != 0 { 32 } else { 0 };
        let pitch = (size + 20 + label + i32::from(spacing.clamp(-40, 100))).max(if names {
            (size + 24).max(76)
        } else {
            size * 3 / 4
        });
        let margin = size / 2 + 16 + if names && dy != 0 { 22 } else { 0 };
        let first = (48 + size / 2 + label + i32::from(distance.clamp(-96, 320)))
            .clamp(39, (room - margin).max(39));
        let count = (1 + (room - margin - first).max(0) / pitch).min(total);
        Self {
            inner: Default::default(),
            manual: false,
            band: 0.,
            rings: 1,
            center: (x + dx * (first - pitch), y + dy * (first - pitch)),
            count,
            offset: 0,
            line: (dx * pitch, dy * pitch),
            hit: size / 2 + 18,
            radius: 0.,
            angle: 0.,
            step: 0.,
        }
    }
}
#[test]
fn straight_chain_adjustments() {
    let a = Box2(-900, -900, 900, 900);
    for (dx, dy) in [(1, 0), (-1, 0), (0, -1), (0, 1)] {
        let make = |gap, dist| Route::straight(a, (0, 0), (dx, dy), 20, 56, false, gap, dist);
        assert_eq!(make(0, 0).point(0.), (76 * dx, 76 * dy));
        assert_eq!(make(25, 0).point(0.), (76 * dx, 76 * dy));
        assert_eq!(make(25, 20).point(1.), (197 * dx, 197 * dy));
        for r in [make(-40, -96), make(100, 320), make(0, 0)] {
            for i in 0..r.count {
                let (x, y) = r.point(i as f32);
                assert_eq!(r.slot(x, y), Some(i as usize));
                assert!(x.abs() <= 856 && y.abs() <= 856);
            }
        }
    }
}
#[test]
fn chain_padding_survives_reload() {
    let mut p = crate::Panel::default();
    p.extra.chain = true;
    p.extra.chain_padding = 8;
    p.extra.radial_size = 80;
    let mut q: crate::Panel = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    q.normalize();
    assert_eq!(artwork_size(&q), 64);
    assert_eq!(radial_size(&q), 80);
}
#[cfg(test)]
mod by_hand {
    use super::*;
    use crate::rings::{self, Geometry, Seat};
    use std::path::PathBuf;
    fn geo(rings: usize) -> Geometry {
        Geometry {
            center: (960, 540),
            hub: Box2(910, 490, 1010, 590),
            area: Box2(0, 0, 1920, 1080),
            names: false,
            size: 56,
            gap: 12,
            radius: 260,
            rings,
        }
    }
    fn files(n: usize) -> Vec<PathBuf> {
        (0..n).map(|i| PathBuf::from(format!("app{i}"))).collect()
    }
    #[test]
    fn center_miss_stays_in_chain_but_desktop_remains_reachable() {
        let (g, f) = (geo(3), files(3));
        let r = Route::arranged(&g, &f, &rings::settle(&g, &f, &[]), Some(0));
        assert!(r.target(960, 540).is_none());
        assert!(r.inside_manual(960, 540));
        assert!(!r.inside_manual(1300, 540));
    }
    #[test]
    fn icons_sit_exactly_where_their_seats_say() {
        let (g, f) = (geo(3), files(9));
        let seats = rings::settle(&g, &f, &[]);
        let r = Route::arranged(&g, &f, &seats, None);
        assert!(r.manual);
        for (i, s) in seats.iter().enumerate() {
            assert_eq!(r.point(i as f32), g.point(s.ring as usize, s.angle));
            // Each icon is found where it is, and nothing is in two places.
            assert_eq!(r.slot(r.point(i as f32).0, r.point(i as f32).1), Some(i));
        }
    }
    #[test]
    fn the_outer_ring_shows_places_too() {
        let (g, f) = (geo(3), files(4));
        let seats = rings::settle(&g, &f, &[]);
        let r = Route::arranged(&g, &f, &seats, None);
        let ghosts = r.ghosts();
        for ring in 0..3 {
            assert!(ghosts.iter().any(|v| v.2 == ring), "no places on ring {ring}");
        }
        let fill = r.ring_fill();
        assert_eq!(fill.len(), 3);
        assert_eq!(fill[0].0, 4);
        assert_eq!(fill.iter().map(|v| v.0).sum::<usize>(), 4);
        // Every ring reports a total at least as big as what is on it.
        assert!(fill.iter().all(|v| v.1 >= v.0 && v.1 > 0));
    }
    #[test]
    fn dropping_picks_a_free_place_or_swaps() {
        let (g, f) = (geo(2), files(3));
        let seats = rings::settle(&g, &f, &[]);
        let r = Route::arranged(&g, &f, &seats, Some(0));
        // Over another icon: swap with it.
        let (x, y) = r.point(1.);
        assert_eq!(r.target(x, y), Some(Target::Item(1)));
        // The place the carried icon left is free again.
        let (x, y) = r.point(0.);
        assert!(matches!(r.target(x, y), Some(Target::Item(0) | Target::Seat(0, _))));
        // Over an empty place on the inner ring: that place.
        let g1 = r.ghosts().into_iter().find(|v| v.2 == 1).unwrap();
        assert!(matches!(r.target(g1.0, g1.1), Some(Target::Seat(1, _))));
        // Far from everything: nothing.
        assert_eq!(r.target(5, 5), None);
    }
    #[test]
    fn automatic_layout_has_no_places() {
        let a = Box2(0, 0, 1920, 1080);
        let r = Route::sized(a, Box2(910, 490, 1010, 590), 6, false, 0, 0, 56).unwrap();
        assert!(!r.manual && r.ghosts().is_empty());
        assert_eq!(r.target(r.point(2.).0, r.point(2.).1), Some(Target::Item(2)));
    }
    #[test]
    fn pitch_matches_the_automatic_layout() {
        for (names, size, spacing, distance) in [(false, 56, 0, 0), (true, 56, 10, -40), (false, 96, 30, 0)] {
            let a = Box2(0, 0, 3840, 2160);
            let r = Route::sized(a, Box2(1870, 1030, 1970, 1130), 14, names, spacing, distance, size).unwrap();
            let pitch = auto_pitch(names, size, spacing, distance);
            // Icons on the outer ring are one pitch apart, give or take rounding.
            let (p, q) = (r.point(0.), r.point(1.));
            let d = (((p.0 - q.0).pow(2) + (p.1 - q.1).pow(2)) as f32).sqrt();
            assert!(d >= pitch - 1. && d < pitch * 1.5, "{d} vs {pitch}");
        }
    }
    #[test]
    fn seats_survive_a_save_and_reload() {
        let mut p = crate::Panel::default();
        p.extra.ring_manual = true;
        p.extra.ring_seats = vec![Seat { path: "app".into(), ring: 2, angle: 33.5 }];
        let q: crate::Panel = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert!(q.extra.ring_manual);
        assert_eq!(q.extra.ring_seats, p.extra.ring_seats);
    }
}
