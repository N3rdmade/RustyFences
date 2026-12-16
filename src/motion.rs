use super::HEADER;
pub const SNAP: i32 = 14;
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Box2(pub i32, pub i32, pub i32, pub i32);
fn near(a: i32, b: i32, c: i32, d: i32) -> bool {
    a <= d + SNAP && c <= b + SNAP
}
fn consider(best: &mut i32, delta: i32) {
    if delta.abs() <= SNAP && delta.abs() < best.abs() {
        *best = delta
    }
}
// Compute both axes against the original proposal so corners line up in one move.
pub fn snap(r: Box2, work: Box2, others: &[Box2], resize: bool) -> Box2 {
    let Box2(x, y, u, v) = r;
    let (mut dx, mut dy) = (SNAP + 1, SNAP + 1);
    if !resize {
        consider(&mut dx, work.0 - x);
        consider(&mut dy, work.1 - y)
    }
    consider(&mut dx, work.2 - u);
    consider(&mut dy, work.3 - v);
    for &Box2(a, b, c, d) in others {
        if near(y, v, b, d) {
            for edge in [a, c] {
                consider(&mut dx, edge - u);
                if !resize {
                    consider(&mut dx, edge - x)
                }
            }
        }
        if near(x, u, a, c) {
            for edge in [b, d] {
                consider(&mut dy, edge - v);
                if !resize {
                    consider(&mut dy, edge - y)
                }
            }
        }
    }
    if dx > SNAP || resize && u + dx - x < 255 {
        dx = 0
    }
    if dy > SNAP || resize && v + dy - y < 164 {
        dy = 0
    }
    if resize {
        Box2(x, y, u + dx, v + dy)
    } else {
        Box2(x + dx, y + dy, u + dx, v + dy)
    }
}
// Maintain the resting title position while keeping a bottom-edge panel accessible.
pub fn top(rest: i32, height: i32, work: Box2) -> i32 {
    rest.min(work.3 - height).max(work.1)
}
pub fn rest_y(r: Box2, work: Box2) -> i32 {
    if r.3 == work.3 {
        work.3 - HEADER
    } else {
        r.1
    }
}
#[derive(Default)]
pub struct Roll {
    pub open: bool,
    pending: Option<u64>,
    start: u64,
    from: i32,
    pub height: i32,
}
impl Roll {
    pub fn new(height: i32) -> Self {
        Self {
            height,
            open: height > HEADER,
            ..Self::default()
        }
    }
    #[cfg(test)]
    pub fn step(&mut self, now: u64, inside: bool, full: i32, paused: bool) -> bool {
        self.timed(now, inside, full, paused, [120, 320, 160])
    }
    pub fn timed(
        &mut self,
        now: u64,
        inside: bool,
        full: i32,
        paused: bool,
        timing: [u64; 3],
    ) -> bool {
        if paused {
            self.pending = None;
            self.from = self.height;
            self.start = now;
            return false;
        }
        if self.open == inside {
            self.pending = None
        } else if inside && self.height > HEADER
            || now.saturating_sub(*self.pending.get_or_insert(now))
                >= if inside { timing[0] } else { timing[1] }
        {
            self.open = inside;
            self.pending = None;
            self.from = self.height;
            self.start = now;
        }
        let end = if self.open { full } else { HEADER };
        if self.height != end {
            let t = (now.saturating_sub(self.start) as f64 / timing[2].max(1) as f64).min(1.);
            self.height =
                self.from + ((end - self.from) as f64 * t * t * (3. - 2. * t)).round() as i32;
        }
        self.pending.is_some() || self.height != end
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const W: Box2 = Box2(0, 0, 1920, 1040);
    #[test]
    fn corners() {
        for x in [-9, 7, 1514, 1528] {
            for y in [-10, 6, 834, 853] {
                let r = snap(Box2(x, y, x + 400, y + 200), W, &[], false);
                assert_eq!(r.0, if x < 100 { 0 } else { 1520 });
                assert_eq!(r.1, if y < 100 { 0 } else { 840 });
                assert_eq!((r.2 - r.0, r.3 - r.1), (400, 200));
            }
        }
    }
    #[test]
    fn secondary() {
        assert_eq!(
            snap(
                Box2(-1912, -295, -1512, -95),
                Box2(-1920, -300, 0, 780),
                &[],
                false
            ),
            Box2(-1920, -300, -1520, -100)
        )
    }
    #[test]
    fn neighbors() {
        let other = [Box2(600, 400, 1000, 600)];
        for (x, y, tx, ty) in [
            (192, 394, 200, 400),
            (1005, 407, 1000, 400),
            (606, 206, 600, 200),
            (597, 601, 600, 600),
        ] {
            assert_eq!(
                snap(Box2(x, y, x + 400, y + 200), W, &other, false),
                Box2(tx, ty, tx + 400, ty + 200)
            )
        }
        let r = Box2(192, 100, 592, 300);
        assert_eq!(snap(r, W, &other, false), r);
    }
    #[test]
    fn resize() {
        assert_eq!(
            snap(
                Box2(200, 400, 593, 594),
                W,
                &[Box2(600, 400, 1000, 600)],
                true
            ),
            Box2(200, 400, 600, 600)
        )
    }
    #[test]
    fn lower_edge() {
        let y = rest_y(Box2(400, 740, 800, 1040), W);
        assert_eq!(top(y, HEADER, W), 996);
        assert_eq!(top(y, 300, W), 740)
    }
    #[test]
    fn auto_roll() {
        let mut r = Roll::new(HEADER);
        for (time, inside) in [(0, true), (90, false), (110, true), (229, true)] {
            r.step(time, inside, 300, false);
            assert_eq!(r.height, HEADER)
        }
        r.step(230, true, 300, false);
        r.step(310, true, 300, false);
        assert_eq!(r.height, 172);
        r.step(390, true, 300, false);
        assert_eq!(r.height, 300);
        r.step(400, false, 300, false);
        r.step(680, true, 300, false);
        r.step(800, false, 300, false);
        r.step(1200, false, 300, true);
        assert_eq!(r.height, 300);
        r.step(1300, false, 300, false);
        r.step(1620, false, 300, false);
        r.step(1780, false, 300, false);
        assert_eq!(r.height, HEADER);
    }
}

#[test]
fn mid_collapse_return() {
    let mut r = Roll::new(300);
    r.step(0, false, 300, false);
    r.step(320, false, 300, false);
    r.step(400, false, 300, false);
    assert_eq!(r.height, 172);
    r.step(403, true, 300, false);
    assert_eq!(r.height, 172);
    r.step(563, true, 300, false);
    assert_eq!(r.height, 300);
}

// Persist the last usable monitor rectangle so edge attachments survive restarts.
pub fn follow(r: Box2, old: Box2, new: Box2) -> (i32, i32) {
    let width = r.2 - r.0;
    let height = r.3 - r.1;
    let x = if r.0 == old.0 {
        new.0
    } else if r.2 == old.2 {
        new.2 - width
    } else {
        r.0
    };
    let y = if r.1 == old.1 {
        new.1
    } else if r.3 == old.3 {
        new.3 - height
    } else {
        r.1
    };
    (
        x.clamp(new.0, (new.2 - width).max(new.0)),
        y.clamp(new.1, (new.3 - height).max(new.1)),
    )
}
#[test]
fn taskbar_moves() {
    let a = Box2(0, 0, 1920, 1040);
    let b = Box2(0, 40, 1920, 1080);
    assert_eq!(follow(Box2(0, 0, 420, 44), a, b), (0, 40));
    assert_eq!(follow(Box2(1500, 996, 1920, 1040), a, b), (1500, 1036));
    assert_eq!(follow(Box2(1500, 704, 1920, 1040), a, b), (1500, 744));
    assert_eq!(follow(Box2(100, 200, 520, 244), a, b), (100, 200));
}
#[test]
fn lost_monitor() {
    assert_eq!(
        follow(
            Box2(-1900, -250, -1480, -206),
            Box2(-1920, -300, 0, 780),
            Box2(0, 0, 1600, 900)
        ),
        (0, 0)
    );
}
#[test]
fn custom_times() {
    let mut roll = Roll::new(HEADER);
    let times = [240, 500, 300];
    for t in [0, 239, 240] {
        roll.timed(t, true, 244, false, times);
        assert_eq!(roll.height, HEADER)
    }
    roll.timed(390, true, 244, false, times);
    assert_eq!(roll.height, 144);
    roll.timed(540, true, 244, false, times);
    assert_eq!(roll.height, 244);
    for t in [550, 1049, 1050] {
        roll.timed(t, false, 244, false, times);
        assert_eq!(roll.height, 244)
    }
    roll.timed(1350, false, 244, false, times);
    assert_eq!(roll.height, HEADER);
}

pub fn desktop_box((x, y): (i32, i32), (u, v): (i32, i32), a: Box2) -> Option<Box2> {
    let r = Box2(x.min(u), y.min(v), x.max(u), y.max(v));
    (r.0 >= a.0 && r.1 >= a.1 && r.2 <= a.2 && r.3 <= a.3 && r.2 - r.0 >= 12 && r.3 - r.1 >= 12)
        .then_some(r)
}
#[test]
fn desktop_box_directions() {
    let a = Box2(-1920, 0, 0, 1080);
    for (x, u) in [(-700, -100), (-100, -700)] {
        for (y, v) in [(200, 600), (600, 200)] {
            assert_eq!(
                desktop_box((x, y), (u, v), a),
                Some(Box2(-700, 200, -100, 600))
            );
        }
    }
    assert!(desktop_box((-100, 200), (-50, 220), a).is_some());
    assert!(desktop_box((-100, 200), (-88, 212), a).is_some());
    assert!(desktop_box((-100, 200), (-89, 211), a).is_none());
    assert!(desktop_box((-500, 200), (100, 700), a).is_none());
}

// Remember the last unambiguous pointer contact. Grazing a corner with the
// window rectangle alone should preserve the edge we approached along.
#[derive(Default, Clone, Copy)]
pub struct DockIntent {
    area: Option<Box2>,
    rail: Option<i32>,
    touch: Option<i32>,
}
impl DockIntent {
    pub fn start(&mut self, r: Box2, a: Box2, side: i32) {
        *self = Self {
            area: Some(a),
            rail: if side != 0 {
                Some(side)
            } else if r.1 == a.1 || r.3 == a.3 {
                Some(0)
            } else {
                None
            },
            touch: None,
        };
    }
    pub fn track(&mut self, r: Box2, a: Box2, x: i32, y: i32) -> Box2 {
        if self.area != Some(a) {
            *self = Self {
                area: Some(a),
                ..Default::default()
            }
        }
        let mut b = r;
        let left = (x - a.0).abs() <= 5;
        let right = (x - (a.2 - 1)).abs() <= 5;
        let top = (y - a.1).abs() <= 5;
        let bottom = (y - (a.3 - 1)).abs() <= 5;
        let vertical = left || right;
        let horizontal = top || bottom;
        if vertical {
            b.0 = if left { a.0 } else { a.2 - (r.2 - r.0) };
            b.2 = b.0 + r.2 - r.0;
        }
        if horizontal {
            b.1 = if top { a.1 } else { a.3 - (r.3 - r.1) };
            b.3 = b.1 + r.3 - r.1;
        }
        let side = if b.0 == a.0 {
            -1
        } else if b.2 == a.2 {
            1
        } else {
            0
        };
        let flat = b.1 == a.1 || b.3 == a.3;
        if horizontal != vertical {
            self.touch = Some(if horizontal { 0 } else { side });
        }
        if self
            .touch
            .is_some_and(|s| if s == 0 { !flat } else { s != side })
        {
            self.touch = None;
        }
        match (flat, side != 0) {
            (true, false) => self.rail = Some(0),
            (false, true) => self.rail = Some(side),
            (false, false) => self.rail = None,
            _ => {}
        }
        b
    }
    pub fn resolve(self, r: Box2, a: Box2) -> i32 {
        let side = if r.0 == a.0 {
            -1
        } else if r.2 == a.2 {
            1
        } else {
            0
        };
        if side != 0 && (r.1 == a.1 || r.3 == a.3) {
            if self.touch.or(self.rail) == Some(side) {
                side
            } else {
                0
            }
        } else {
            side
        }
    }
}
#[test]
fn corner_follows_last_pointer_edge() {
    for a in [Box2(0, 0, 1920, 1080), Box2(-1920, -200, 0, 880)] {
        for s in [-1, 1] {
            let mut d = DockIntent::default();
            let x = if s < 0 { a.0 } else { a.2 - 400 };
            let edge = if s < 0 { x } else { a.2 - 1 };
            let y = a.1;
            let top = Box2(a.0 + 600, y, a.0 + 1000, y + 244);
            let corner = Box2(x, y, x + 400, y + 244);
            d.start(top, a, 0);
            d.track(top, a, a.0 + 800, y + 19);
            d.track(corner, a, x + 130, y + 19);
            assert_eq!(d.resolve(corner, a), 0);
            d.track(corner, a, edge, y + 17);
            assert_eq!(d.resolve(corner, a), s);
            d.track(corner, a, edge, y);
            assert_eq!(d.resolve(corner, a), s);
            d.track(corner, a, x + 30, y);
            assert_eq!(d.resolve(corner, a), 0);
            let side = Box2(x, y + 200, x + 400, y + 444);
            d.start(side, a, s);
            d.track(corner, a, x + 20, y + 19);
            assert_eq!(d.resolve(corner, a), s);
            assert_eq!(d.resolve(side, a), s);
            assert_eq!(d.resolve(top, a), 0);
        }
    }
}
pub fn inset(a: Box2, gap: i16) -> Box2 {
    let g = (gap.clamp(-64, 96) as i32)
        .min(((a.2 - a.0 - 255) / 2).max(0))
        .min(((a.3 - a.1 - 164) / 2).max(0));
    Box2(a.0 + g, a.1 + g, a.2 - g, a.3 - g)
}
#[test]
fn gap_follows_edges() {
    let a = Box2(-1920, -80, 0, 1000);
    for n in -64..=96 {
        let b = inset(a, n);
        let g = n as i32;
        assert_eq!(
            follow(Box2(-1920, -80, -1620, 120), a, b),
            (-1920 + g, -80 + g)
        );
        assert_eq!(follow(Box2(-300, 800, 0, 1000), a, b), (-300 - g, 800 - g));
        assert_eq!(follow(Box2(-900, 300, -600, 500), a, b), (-900, 300));
    }
}
pub fn gap_anchor(pos: i32, size: i32, lo: i32, hi: i32) -> i32 {
    let start = (pos - lo).abs();
    let end = (pos + size - hi).abs();
    if start.min(end) > SNAP {
        pos
    } else if start <= end {
        lo
    } else {
        hi - size
    }
}
#[test]
fn close_to_edge() {
    assert_eq!(gap_anchor(8, 150, 0, 1920), 0);
    assert_eq!(gap_anchor(1765, 150, 0, 1920), 1770);
    assert_eq!(gap_anchor(950, 150, 0, 1920), 950);
    assert_eq!(gap_anchor(-1930, 150, -1930, 10), -1930);
}
