use super::*;
pub const DURATION: u64 = 145;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Home,
    Hold(usize, usize),
    /// The item is held over an empty place on another ring. Nothing else moves.
    Lift(usize),
    Gap(usize, Option<usize>),
    Away(usize),
}
impl Default for Mode {
    fn default() -> Self {
        Self::Home
    }
}
type Pos = (f32, f32);
fn point(slot: usize, cols: usize) -> Pos {
    ((slot % cols) as f32, (slot / cols) as f32)
}
#[derive(Default)]
pub struct Glide {
    pub mode: Mode,
    pub cells: Vec<usize>, // original index -> preview cell
    from: Vec<Pos>,
    start: u64,
    cols: usize,
}
impl Glide {
    pub fn hidden(&self, i: usize) -> bool {
        match self.mode {
            Mode::Hold(k, _) | Mode::Lift(k) | Mode::Away(k) | Mode::Gap(_, Some(k)) => i == k,
            _ => false,
        }
    }
    pub fn at(&self, i: usize, t: u64, cols: usize) -> Pos {
        if self.cols != cols || i >= self.cells.len() {
            return point(i, cols);
        }
        let end = point(self.cells[i], cols);
        let dt = t.saturating_sub(self.start);
        if dt >= DURATION {
            return end;
        }
        let a = self.from[i];
        let f = 1. - (1. - dt as f32 / DURATION as f32).powi(3);
        (a.0 + (end.0 - a.0) * f, a.1 + (end.1 - a.1) * f)
    }
    pub fn update(&mut self, next: Mode, n: usize, cols: usize, t: u64) -> bool {
        if next == self.mode && self.cells.len() == n && self.cols == cols {
            return false;
        }
        let from = (0..n).map(|i| self.at(i, t, cols)).collect();
        let mut cells: Vec<usize> = (0..n).collect();
        match next {
            Mode::Home => {}
            Mode::Hold(src, to) if src < n && to < n => {
                if matches!(self.mode,Mode::Hold(old,_) if old==src) && self.cells.len() == n {
                    cells.clone_from(&self.cells);
                }
                let other = cells.iter().position(|&v| v == to).unwrap();
                cells.swap(src, other);
            }
            Mode::Gap(to, existing) => {
                for (i, cell) in cells.iter_mut().enumerate() {
                    if existing == Some(i) {
                        *cell = to;
                        continue;
                    }
                    if existing.is_some_and(|k| k < i) {
                        *cell -= 1
                    }
                    if *cell >= to {
                        *cell += 1
                    }
                }
            }
            Mode::Lift(src) if src < n => {}
            Mode::Away(src) => {
                for cell in cells.iter_mut().skip(src + 1) {
                    *cell -= 1
                }
            }
            _ => return false,
        }
        *self = Self {
            mode: next,
            cells,
            from,
            start: t,
            cols,
        };
        true
    }
    // Keep neighbors moving if the mouse was released mid-transition.
    pub fn settle(&mut self) {
        if matches!(self.mode, Mode::Lift(_)) {
            self.cells = (0..self.cells.len()).collect();
            self.mode = Mode::Home;
        }
        if let Mode::Hold(src, _) = self.mode {
            let mut starts = self.from.clone();
            for (i, &to) in self.cells.iter().enumerate() {
                starts[to] = if i == src {
                    point(to, self.cols)
                } else {
                    self.from[i]
                };
            }
            self.from = starts;
            self.cells = (0..self.cells.len()).collect();
            self.mode = Mode::Home;
        }
    }
    pub fn expired(&self, t: u64) -> bool {
        t.saturating_sub(self.start) >= DURATION
    }
    pub fn order(&self, files: &[PathBuf]) -> Vec<PathBuf> {
        let mut result = files.to_vec();
        if matches!(self.mode, Mode::Hold(..)) && self.cells.len() == files.len() {
            for (i, slot) in self.cells.iter().enumerate() {
                result[*slot] = files[i].clone()
            }
        }
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lifted_item_leaves_the_rest_in_place() {
        let mut g = Glide::default();
        g.update(Mode::Lift(2), 6, 6, 0);
        assert!(g.hidden(2) && !g.hidden(3));
        assert_eq!(g.cells, [0, 1, 2, 3, 4, 5]);
        let files = ["a", "b", "c", "d", "e", "f"].map(PathBuf::from);
        assert_eq!(g.order(&files), files);
        g.settle();
        assert_eq!(g.mode, Mode::Home);
    }
    #[test]
    fn directions() {
        for (dst, expected) in [(1, (1., 1.)), (3, (1., 1.)), (5, (1., 1.)), (7, (1., 1.))] {
            let mut g = Glide::default();
            g.update(Mode::Hold(4, dst), 9, 3, 100);
            assert!(g.hidden(4));
            assert_eq!(g.at(dst, 100, 3), point(dst, 3));
            assert_ne!(g.at(dst, 165, 3), expected);
            assert_eq!(g.at(dst, 245, 3), expected);
            g.update(Mode::Home, 9, 3, 246);
            assert_eq!(g.at(dst, 410, 3), point(dst, 3));
        }
    }
    #[test]
    fn retarget() {
        let mut g = Glide::default();
        g.update(Mode::Hold(0, 1), 4, 2, 0);
        let pos = g.at(1, 50, 2);
        g.update(Mode::Hold(0, 3), 4, 2, 50);
        assert_eq!(pos, g.at(1, 50, 2));
        assert_eq!(
            g.order(&["a", "b", "c", "d"].map(PathBuf::from)),
            ["b", "d", "c", "a"].map(PathBuf::from)
        );
        g.update(Mode::Hold(0, 1), 4, 2, 51);
        g.update(Mode::Hold(0, 0), 4, 2, 52);
        assert_eq!(g.cells, [0, 1, 2, 3]);
    }
    #[test]
    fn cross_panel() {
        let mut g = Glide::default();
        g.update(Mode::Gap(1, None), 4, 2, 0);
        assert_eq!(g.cells, [0, 2, 3, 4]);
        g.update(Mode::Gap(2, Some(0)), 4, 2, 50);
        assert_eq!(g.cells, [2, 0, 1, 3]);
        assert!(g.hidden(0));
        g.update(Mode::Away(1), 4, 2, 100);
        assert_eq!(g.cells, [0, 1, 1, 2]);
    }
}

#[test]
fn release_during_slide() {
    let mut g = Glide::default();
    g.update(Mode::Hold(0, 3), 6, 3, 0);
    let pos = g.at(3, 32, 3);
    g.settle();
    assert_eq!(pos, g.at(0, 32, 3));
    assert_eq!(g.at(3, 32, 3), (0., 1.));
    assert_eq!(g.at(0, 160, 3), (0., 0.));
}
