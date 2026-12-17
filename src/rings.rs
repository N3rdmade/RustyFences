//! Daisy Chain rings arranged by hand.
//!
//! Nothing here fits, shrinks or rearranges anything by itself. The layout is a plain function
//! of what the user set: where the outer ring is, how far apart the rings are, how big the icons
//! are, and the ring and angle each icon was put at. Icons only move when the user moves them.
//! Changing the size or spacing is allowed only while every icon still fits (see `fits`).
use crate::motion::Box2;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Where one icon sits: a ring (0 is the outermost) and an angle in degrees, 0 being to the
/// right and 90 straight down.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seat {
    pub path: PathBuf,
    pub ring: u8,
    pub angle: f32,
}
/// A free place on a ring that an icon can be dropped on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub x: i32,
    pub y: i32,
    pub ring: u8,
    pub angle: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Geometry {
    pub center: (i32, i32),
    /// The launcher icon in the middle, which icons keep clear of.
    pub hub: Box2,
    /// The screen area icons must stay inside.
    pub area: Box2,
    pub names: bool,
    /// Width of one icon cell.
    pub size: i32,
    /// Space between the edges of neighbouring icons.
    pub gap: i32,
    /// Radius of the outer ring.
    pub radius: i32,
    pub rings: usize,
}
pub const DEFAULT_RADIUS: i32 = 150;
pub const MIN_GAP: i32 = 2;
impl Geometry {
    /// Centre to centre distance between neighbours, on a ring and between rings.
    pub fn pitch(&self) -> f32 {
        let touching = if self.names {
            (self.size + 24).max(76)
        } else {
            self.size + MIN_GAP
        };
        (self.size + self.gap).max(touching) as f32
    }
    pub fn ring_radius(&self, ring: usize) -> f32 {
        self.radius as f32 - ring as f32 * self.pitch()
    }
    pub fn point(&self, ring: usize, angle: f32) -> (i32, i32) {
        let (t, r) = (angle.to_radians(), self.ring_radius(ring));
        (
            self.center.0 + (r * t.cos()).round() as i32,
            self.center.1 + (r * t.sin()).round() as i32,
        )
    }
    /// Whether an icon may be centred here: on screen, and clear of the middle icon.
    pub fn usable(&self, x: i32, y: i32) -> bool {
        let edge = self.size / 2 + 4;
        let label = if self.names { 18 } else { 0 };
        let (a, h) = (self.area, self.hub);
        x >= a.0 + edge
            && x <= a.2 - edge
            && y >= a.1 + edge + label
            && y <= a.3 - edge - label
            && !(x > h.0 - edge && x < h.2 + edge && y > h.1 - edge - label && y < h.3 + edge + label)
    }
    /// Evenly spaced places around a ring.
    pub fn slots(&self, ring: usize) -> usize {
        let r = self.ring_radius(ring);
        if r < (self.size / 2 + 4) as f32 {
            return 0;
        }
        ((std::f32::consts::TAU * r / self.pitch()).floor() as usize).max(1)
    }
    pub fn slot_angle(&self, ring: usize, slot: usize) -> f32 {
        -90. + 360. * slot as f32 / self.slots(ring).max(1) as f32
    }
    fn apart(&self, a: (i32, i32), b: (i32, i32)) -> bool {
        (((a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)) as f32).sqrt() >= self.size as f32 - 1.
    }
    // Empty rings need a landing place too. Checking occupied seats alone
    // allows the inner radius to cross zero and mirror saved angles.
    fn reachable(&self) -> bool {
        (0..self.rings).rev().all(|r| {
            (0..self.slots(r)).any(|i| {
                let (x, y) = self.point(r, self.slot_angle(r, i));
                self.usable(x, y)
            })
        })
    }
    /// Where the three grips sit, just outside the outer ring and kept on screen.
    /// In order: ring size, spacing, icon size.
    pub fn grips(&self) -> [(i32, i32); 3] {
        let out = self.radius as f32 + self.pitch() / 2. + 18.;
        let a = self.area;
        let at = |deg: f32| {
            let t = deg.to_radians();
            (
                (self.center.0 + (out * t.cos()).round() as i32).clamp(a.0 + 16, (a.2 - 16).max(a.0 + 16)),
                (self.center.1 + (out * t.sin()).round() as i32).clamp(a.1 + 16, (a.3 - 16).max(a.1 + 16)),
            )
        };
        // At a screen edge, rotate the whole control group toward open space.
        // Prefer the usual right-hand position on ties.
        let mut best = [at(-40.), at(40.), at(0.)];
        let mut score = -1.;
        for axis in [0., 180., 90., -90., 45., -45., 135., -135.] {
            let group = [at(axis - 40.), at(axis + 40.), at(axis)];
            let mut clearance = out;
            for (i, &(x, y)) in group.iter().enumerate() {
                let distance = |(u, v): (i32, i32)| ((x - u) as f32).hypot((y - v) as f32);
                clearance = clearance.min(distance(self.center));
                for &other in &group[..i] {
                    clearance = clearance.min(distance(other) * 1.5);
                }
            }
            if clearance > score {
                best = group;
                score = clearance;
            }
        }
        best
    }
}
fn seat_of<'a>(seats: &'a [Seat], path: &Path) -> Option<&'a Seat> {
    seats.iter().find(|s| s.path == path)
}
/// A seat for every icon, in the order of `files`. Seats that are still valid are kept exactly as
/// they are. Only icons with no seat yet (new ones), or whose ring no longer exists or whose
/// place is now blocked, are given the first free place, outer ring first.
pub fn settle(geo: &Geometry, files: &[PathBuf], seats: &[Seat]) -> Vec<Seat> {
    let mut out: Vec<Option<Seat>> = vec![None; files.len()];
    let mut taken: Vec<(i32, i32)> = vec![];
    for (i, path) in files.iter().enumerate() {
        let Some(seat) = seat_of(seats, path) else { continue };
        if seat.ring as usize >= geo.rings || geo.slots(seat.ring as usize) == 0 {
            continue;
        }
        let p = geo.point(seat.ring as usize, seat.angle);
        if geo.usable(p.0, p.1) && taken.iter().all(|&q| geo.apart(p, q)) {
            taken.push(p);
            out[i] = Some(seat.clone());
        }
    }
    for (i, path) in files.iter().enumerate() {
        if out[i].is_some() {
            continue;
        }
        let free = (0..geo.rings).find_map(|ring| {
            (0..geo.slots(ring)).find_map(|slot| {
                let angle = geo.slot_angle(ring, slot);
                let p = geo.point(ring, angle);
                (geo.usable(p.0, p.1) && taken.iter().all(|&q| geo.apart(p, q)))
                    .then_some((ring as u8, angle, p))
            })
        });
        // Every place is taken: stack it on the first place rather than lose it.
        let (ring, angle, p) = free.unwrap_or((0, -90., geo.point(0, -90.)));
        taken.push(p);
        out[i] = Some(Seat {
            path: path.clone(),
            ring,
            angle,
        });
    }
    out.into_iter().flatten().collect()
}
/// When an icon was added to a layout that has no free place left, the smallest larger ring size
/// with room for everyone. `None` when everything already fits (nothing moves), or when no larger
/// size would help (the icon then shares a place rather than being lost).
pub fn room_for(geo: &Geometry, files: &[PathBuf], seats: &[Seat]) -> Option<i32> {
    let ok = |radius: i32| {
        let g = Geometry { radius, ..*geo };
        g.reachable() && fits(&g, files, &settle(&g, files, seats))
    };
    if ok(geo.radius) {
        return None;
    }
    (geo.radius + 4..=840).step_by(4).find(|r| ok(*r))
}
/// Free places an icon can be dropped on, on every ring. `lifted` is an icon being dragged, which
/// does not block the places around it.
pub fn spots(geo: &Geometry, files: &[PathBuf], seats: &[Seat], lifted: Option<usize>) -> Vec<Spot> {
    let others: Vec<(i32, i32)> = files
        .iter()
        .enumerate()
        .filter(|(i, _)| Some(*i) != lifted)
        .filter_map(|(_, f)| seat_of(seats, f))
        .map(|s| geo.point(s.ring as usize, s.angle))
        .collect();
    let mut out = vec![];
    for ring in 0..geo.rings {
        for slot in 0..geo.slots(ring) {
            let angle = geo.slot_angle(ring, slot);
            let (x, y) = geo.point(ring, angle);
            if geo.usable(x, y) && others.iter().all(|&q| geo.apart((x, y), q)) {
                out.push(Spot {
                    x,
                    y,
                    ring: ring as u8,
                    angle,
                })
            }
        }
    }
    out
}
/// Whether every icon is where it was put, on screen, clear of the middle and of each other.
pub fn fits(geo: &Geometry, files: &[PathBuf], seats: &[Seat]) -> bool {
    if !geo.reachable() {
        return false;
    }
    let mut placed: Vec<(i32, i32)> = vec![];
    for f in files {
        let Some(s) = seat_of(seats, f) else { return false };
        if s.ring as usize >= geo.rings {
            return false;
        }
        let p = geo.point(s.ring as usize, s.angle);
        if !geo.usable(p.0, p.1) || !placed.iter().all(|&q| geo.apart(p, q)) {
            return false;
        }
        placed.push(p);
    }
    true
}
/// Moves from `from` towards `want` one step at a time, stopping before the first value `ok`
/// refuses. Dragging past the limit holds there.
pub fn toward(from: i32, want: i32, ok: impl Fn(i32) -> bool) -> i32 {
    let step = if want > from { 1 } else { -1 };
    let mut v = from;
    while v != want && ok(v + step) {
        v += step
    }
    v
}
/// Puts `path` on a ring at an angle, replacing any seat it had.
pub fn put(seats: &mut Vec<Seat>, path: &Path, ring: u8, angle: f32) {
    if let Some(seat) = seats.iter_mut().find(|s| s.path == path) {
        seat.ring = ring;
        seat.angle = angle;
        return;
    }
    seats.push(Seat {
        path: path.to_owned(),
        ring,
        angle,
    });
}
/// Swaps the places of two icons.
pub fn swap(seats: &mut [Seat], a: &Path, b: &Path) {
    let (Some(i), Some(j)) = (
        seats.iter().position(|s| s.path == a),
        seats.iter().position(|s| s.path == b),
    ) else {
        return;
    };
    let (ring, angle) = (seats[i].ring, seats[i].angle);
    (seats[i].ring, seats[i].angle) = (seats[j].ring, seats[j].angle);
    (seats[j].ring, seats[j].angle) = (ring, angle);
}
/// Seats that reproduce positions the automatic layout chose, so switching to hand arrangement
/// moves nothing. `points` are icon centres and `ring_of` says which ring each is on.
pub fn adopt(center: (i32, i32), files: &[PathBuf], points: &[(i32, i32)], ring_of: &[u8]) -> Vec<Seat> {
    files
        .iter()
        .zip(points)
        .zip(ring_of)
        .map(|((path, p), ring)| Seat {
            path: path.clone(),
            ring: *ring,
            angle: ((p.1 - center.1) as f32).atan2((p.0 - center.0) as f32).to_degrees(),
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    fn geo() -> Geometry {
        Geometry {
            center: (960, 540),
            hub: Box2(910, 490, 1010, 590),
            area: Box2(0, 0, 1920, 1080),
            names: false,
            size: 56,
            gap: 12,
            radius: 230,
            rings: 3,
        }
    }
    fn names(n: usize) -> Vec<PathBuf> {
        (0..n).map(|i| PathBuf::from(format!("app{i}"))).collect()
    }
    #[test]
    fn corner_handles_clear_the_ring_and_each_other() {
        for center in [(50, 50), (1870, 50), (50, 1030), (1870, 1030)] {
            let g = Geometry { center, ..geo() };
            let handles = g.grips();
            for (i, &(x, y)) in handles.iter().enumerate() {
                assert!((x - center.0).pow(2) + (y - center.1).pow(2) > (g.radius + 32).pow(2));
                for &(u, v) in &handles[..i] {
                    assert!((x - u).pow(2) + (y - v).pow(2) > 32 * 32);
                }
            }
        }
    }
    #[test]
    fn empty_inner_ring_survives_resize_and_drop() {
        let g = Geometry { radius: 135, ..geo() };
        let files = names(2);
        let mut seats = settle(&g, &files, &[]);
        assert!(!fits(&g, &files, &seats));
        let radius = room_for(&g, &files, &seats).unwrap();
        let fixed = Geometry { radius, ..g };
        let inner = spots(&fixed, &files, &seats, Some(0))
            .into_iter().find(|p| p.ring == 2).unwrap();
        put(&mut seats, &files[0], inner.ring, inner.angle);
        assert_eq!(settle(&fixed, &files, &seats), seats);
        assert!(fits(&fixed, &files, &seats));
        assert!(!fits(&Geometry { gap: 100, ..fixed }, &files, &seats));
    }
    #[test]
    fn new_icons_fill_the_outer_ring_first() {
        let g = geo();
        let files = names(5);
        let seats = settle(&g, &files, &[]);
        assert_eq!(seats.len(), 5);
        assert!(seats.iter().all(|s| s.ring == 0));
        assert!(fits(&g, &files, &seats));
        // The same layout comes back every time.
        assert_eq!(settle(&g, &files, &seats), seats);
    }
    #[test]
    fn nothing_moves_unless_it_has_to() {
        let g = geo();
        let files = names(6);
        let mut seats = settle(&g, &files, &[]);
        // Put one icon on the inner ring, then add and remove icons.
        put(&mut seats, Path::new("app2"), 2, 10.);
        let before: Vec<_> = seats.iter().map(|s| (s.path.clone(), s.ring, s.angle)).collect();
        let mut more = files.clone();
        more.push(PathBuf::from("new"));
        more.remove(0);
        let after = settle(&g, &more, &seats);
        for s in &after {
            if let Some(old) = before.iter().find(|b| b.0 == s.path) {
                assert_eq!((s.ring, s.angle), (old.1, old.2), "{:?} moved", s.path);
            }
        }
        assert_eq!(after.len(), 6);
    }
    #[test]
    fn resizing_never_rearranges() {
        let mut g = geo();
        let files = names(12);
        let seats = settle(&g, &files, &[]);
        let angles: Vec<_> = seats.iter().map(|s| (s.ring, s.angle)).collect();
        for radius in [400, 300, 200, 160] {
            g.radius = radius;
            if fits(&g, &files, &seats) {
                // Same ring, same angle: only the distance from the middle changed.
                assert_eq!(seats.iter().map(|s| (s.ring, s.angle)).collect::<Vec<_>>(), angles);
            }
        }
        // 12 icons cannot be squeezed closer than they fit.
        g.radius = 230;
        assert!(fits(&g, &files, &seats));
        g.radius = 60;
        assert!(!fits(&g, &files, &seats));
        let held = toward(230, 20, |v| fits(&Geometry { radius: v, ..g }, &files, &seats));
        assert!(held > 60 && held < 230);
        assert!(!fits(&Geometry { radius: held - 1, ..g }, &files, &seats));
    }
    #[test]
    fn places_are_even_and_never_overlap() {
        let g = geo();
        for ring in 0..3 {
            let n = g.slots(ring);
            assert!(n > 0);
            let pts: Vec<_> = (0..n).map(|j| g.point(ring, g.slot_angle(ring, j))).collect();
            for i in 0..n {
                for j in i + 1..n {
                    assert!(g.apart(pts[i], pts[j]), "ring {ring}: {i} and {j}");
                }
            }
        }
        // Between rings too.
        let files = vec![];
        let free = spots(&g, &files, &[], None);
        for (i, a) in free.iter().enumerate() {
            for b in &free[i + 1..] {
                assert!(g.apart((a.x, a.y), (b.x, b.y)), "{a:?} and {b:?}");
            }
        }
        // Every ring offers places, including the outer one.
        for ring in 0..3 {
            assert!(free.iter().any(|s| s.ring == ring), "ring {ring} has no places");
        }
        // Nothing is offered on top of the middle icon or off screen.
        assert!(free.iter().all(|s| g.usable(s.x, s.y)));
    }
    #[test]
    fn taken_places_are_not_offered() {
        let g = geo();
        let files = names(4);
        let seats = settle(&g, &files, &[]);
        let free = spots(&g, &files, &seats, None);
        for s in &seats {
            let p = g.point(s.ring as usize, s.angle);
            assert!(free.iter().all(|f| g.apart(p, (f.x, f.y))));
        }
        // While one is held, the places around it open up.
        let held = spots(&g, &files, &seats, Some(0));
        assert!(held.len() > free.len());
    }
    #[test]
    fn icons_swap_and_move() {
        let g = geo();
        let files = names(3);
        let mut seats = settle(&g, &files, &[]);
        let (a, b) = (seats[0].clone(), seats[1].clone());
        swap(&mut seats, Path::new("app0"), Path::new("app1"));
        assert_eq!((seats[0].ring, seats[0].angle), (b.ring, b.angle));
        assert_eq!((seats[1].ring, seats[1].angle), (a.ring, a.angle));
        put(&mut seats, Path::new("app2"), 1, 45.);
        assert_eq!(seat_of(&seats, Path::new("app2")).map(|s| (s.ring, s.angle)), Some((1, 45.)));
        assert!(fits(&g, &files, &seats));
    }
    #[test]
    fn a_removed_ring_reseats_only_its_icons() {
        let mut g = geo();
        let files = names(4);
        let mut seats = settle(&g, &files, &[]);
        put(&mut seats, Path::new("app3"), 2, 0.);
        g.rings = 2;
        let after = settle(&g, &files, &seats);
        for i in 0..3 {
            assert_eq!(after[i], seats[i]);
        }
        assert!(after[3].ring < 2);
    }
    #[test]
    fn adopting_an_automatic_layout_keeps_positions() {
        let g = geo();
        let files = names(3);
        let points = [(960, 310), (1190, 540), (960, 770)];
        let seats = adopt(g.center, &files, &points, &[0, 0, 0]);
        let g = Geometry { radius: 230, ..g };
        for (s, p) in seats.iter().zip(points) {
            let q = g.point(s.ring as usize, s.angle);
            assert!((q.0 - p.0).abs() <= 1 && (q.1 - p.1).abs() <= 1, "{q:?} vs {p:?}");
        }
    }
    #[test]
    fn names_leave_room_for_labels() {
        let mut g = geo();
        let plain = g.pitch();
        g.names = true;
        assert!(g.pitch() >= 76. && g.pitch() > plain);
    }
    #[test]
    fn seats_survive_saving() {
        let seats = vec![Seat {
            path: "C:/Games/Ascension.lnk".into(),
            ring: 1,
            angle: -37.5,
        }];
        let back: Vec<Seat> = serde_json::from_slice(&serde_json::to_vec(&seats).unwrap()).unwrap();
        assert_eq!(back, seats);
    }
    #[test]
    fn a_full_layout_grows_instead_of_stacking() {
        let g = Geometry { radius: 150, rings: 1, names: true, ..geo() };
        let files = names(8);
        let seats = settle(&g, &files, &[]);
        assert!(fits(&g, &files, &seats));
        assert_eq!(room_for(&g, &files, &seats), None);
        // One more icon than the ring holds.
        let mut more = files.clone();
        for i in 8..30 {
            more.push(PathBuf::from(format!("extra{i}")));
        }
        let radius = room_for(&g, &more, &seats).expect("a larger ring has room");
        assert!(radius > 150);
        let bigger = Geometry { radius, ..g };
        let after = settle(&bigger, &more, &seats);
        assert!(fits(&bigger, &more, &after));
        // The icons that were already placed keep their seats.
        for s in &seats {
            assert!(after.iter().any(|a| a.path == s.path && a.ring == s.ring && a.angle == s.angle));
        }
        // Nothing larger helps: leave it alone.
        let tiny = Geometry { rings: 1, area: Box2(900, 480, 1020, 600), ..g };
        assert_eq!(room_for(&tiny, &more, &settle(&tiny, &files, &[])), None);
    }
}
