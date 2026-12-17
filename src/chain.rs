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

#[derive(Clone, Copy)]
pub struct Route {
    pub center: (i32, i32),
    pub count: i32,
    pub offset: usize,
    pub line: (i32, i32),
    pub hit: i32,
    pub radius: f32,
    pub angle: f32,
    pub step: f32,
}
impl Route {
    pub fn point(self, i: f32) -> (i32, i32) {
        let t = self.angle + self.step * i;
        (
            self.center.0 + ((i + 1.) * self.line.0 as f32 + self.radius * t.cos()).round() as i32,
            self.center.1 + ((i + 1.) * self.line.1 as f32 + self.radius * t.sin()).round() as i32,
        )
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
        use std::f32::consts::{FRAC_PI_2, TAU};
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
        let mut best = None;
        let mut capacity = 0;
        let natural = if distance > 0 {
            Self::sized(a, r, total, names, spacing, 0, size)?.radius as i32
        } else {
            108 + spacing.min(100) as i32 / 2
        };
        let start = (natural + distance as i32).max(size / 2 + 4);
        for radius in (start..=840).step_by(6) {
            let mut q = Self {
                center,
                count: 1,
                offset: 0,
                line: (0, 0),
                hit: size / 2 + 16,
                radius: radius as f32,
                angle: -FRAC_PI_2,
                step: TAU / 360.,
            };
            let mut run = 0;
            let mut longest = 0;
            let mut start = 0;
            for k in 0..720 {
                let (x, y) = q.point((k % 360) as f32);
                if x >= a.0 + side
                    && x <= a.2 - side
                    && y >= a.1 + pad
                    && y <= a.3 - pad
                    && (x < r.0 - clearance
                        || x > r.2 + clearance
                        || y < r.1 - vertical
                        || y > r.3 + vertical)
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
                continue;
            }
            let arc = (longest - 1) as f32 * q.step;
            let gap = 2. * (pitch / (2. * q.radius)).min(1.).asin();
            let full = longest == 360;
            let n = if pitch > 2. * q.radius {
                1
            } else {
                total.min(if full {
                    (TAU / gap) as i32
                } else {
                    1 + (arc / gap) as i32
                })
            };
            if n <= capacity {
                continue;
            }
            q.count = n;
            q.angle += start as f32 * q.step;
            if n == 1 && !full {
                q.angle += arc / 2.
            }
            if spacing != 0 && !full && n > 1 {
                q.angle += (arc - gap * (n - 1) as f32) * 0.5;
            }
            q.step = if full {
                TAU / n as f32
            } else {
                if spacing != 0 {
                    gap
                } else {
                    arc / (n - 1).max(1) as f32
                }
            };
            best = Some(q);
            capacity = n;
            if n == total {
                break;
            }
        }
        if best.is_none() && distance > 0 {
            return Self::sized(a, r, total, names, spacing, 0, size);
        }
        best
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
