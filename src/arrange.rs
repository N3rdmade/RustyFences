use super::*;
use std::{collections::HashMap, path::Path};
impl Panel {
    pub fn ordered(&self, mut list: Vec<PathBuf>) -> Vec<PathBuf> {
        if !self.order.is_empty() {
            let ranks: HashMap<_, _> = self.order.iter().enumerate().map(|(i, k)| (k, i)).collect();
            list.sort_by_key(|k| ranks.get(k).copied().unwrap_or(usize::MAX));
        }
        list
    }
    pub fn remove_item(&mut self, path: &Path) {
        self.pins.retain(|p| p != path);
        self.order.retain(|p| p != path);
        if self.folder.is_some()
            && path.parent() == self.folder.as_deref()
            && !self.hidden.iter().any(|p| p == path)
        {
            self.hidden.push(path.to_owned())
        }
    }
    /// Puts the item at `from` at the end of Daisy Chain ring `ring` (0 is the outer ring).
    pub fn move_to_ring(&mut self, files: &[PathBuf], from: usize, ring: usize) {
        if from >= files.len() {
            return;
        }
        let (to, split) = crate::chain::move_to_ring(files.len(), self.extra.ring_split, from, ring);
        let mut order = files.to_vec();
        let item = order.remove(from);
        order.insert(to.min(order.len()), item);
        self.order = order;
        self.extra.ring_split = split;
    }
    pub fn place_item(&mut self, files: &[PathBuf], path: &Path, before: usize) {
        let mut order = files.to_vec();
        let mut index = before.min(order.len());
        if let Some(old) = order.iter().position(|k| k == path) {
            order.remove(old);
            if old < index {
                index -= 1
            }
        }
        order.insert(index, path.to_owned());
        self.order = order;
        self.hidden.retain(|p| p != path);
        if !self.pins.iter().any(|p| p == path)
            && (self.folder.is_none() || path.parent() != self.folder.as_deref())
        {
            self.pins.push(path.to_owned())
        }
    }
    pub fn slot(&self, x: i32, y: i32, scroll: i32, n: usize) -> usize {
        if y < HEADER {
            return n;
        }
        let cols = self.cols();
        let cell = (self.w - 20) / cols;
        let row = (y - HEADER - 8 + scroll).max(0) / self.row();
        let col = ((x - 10) / cell).clamp(0, cols - 1);
        ((row * cols + col) as usize).min(n)
    }
}
pub fn lift(ms: u64, enter: bool) -> i32 {
    let t = (ms as f64 / if enter { 160. } else { 120. }).min(1.);
    if enter {
        (5. * (1. - (1. - t).powi(3)) + 2.25 * (std::f64::consts::PI * t).sin()).round() as i32
    } else {
        (5. * (1. - t).powi(2)).round() as i32
    }
}
#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn arrange_and_move() {
        let mut a = Panel {
            pins: vec!["A".into(), "B".into(), "C".into()],
            ..Default::default()
        };
        a.place_item(&a.items().0, Path::new("A"), 3);
        assert_eq!(a.items().0, ["B", "C", "A"].map(PathBuf::from));
        a.place_item(&a.items().0, Path::new("C"), 0);
        let mut b = Panel::default();
        for _ in 0..2 {
            b.place_item(&b.items().0, Path::new("B"), 0);
        }
        a.remove_item(Path::new("B"));
        let restored: Panel = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
        assert_eq!(restored.items().0, ["C", "A"].map(PathBuf::from));
        assert_eq!(b.items().0, [PathBuf::from("B")]);
        b.remove_item(Path::new("B"));
        assert!(b.items().0.is_empty())
    }
    #[test]
    fn folder_move_keeps_original() {
        let d = std::env::temp_dir().join(format!("rf-drag-{}", std::process::id()));
        fs::create_dir(&d).unwrap();
        let f = d.join("game.lnk");
        fs::write(&f, b"unchanged").unwrap();
        let mut a = Panel {
            folder: Some(d.clone()),
            pins: vec!["App".into()],
            ..Default::default()
        };
        a.place_item(&a.items().0, &f, 0);
        assert_eq!(a.items().0[0], f);
        assert_eq!(a.pins.len(), 1);
        a.remove_item(&f);
        assert!(!a.items().0.contains(&f));
        assert_eq!(fs::read(&f).unwrap(), b"unchanged");
        a.place_item(&a.items().0, &f, 0);
        assert_eq!(a.items().0.len(), 2);
        assert!(a.hidden.is_empty());
        fs::remove_file(f).unwrap();
        fs::remove_dir(d).unwrap();
    }
    #[test]
    fn hover_and_slots() {
        let p = Panel::default();
        assert_eq!(p.slot(12, 70, 0, 8), 0);
        assert_eq!(p.slot(135, 70, 0, 8), 0);
        assert_eq!(p.slot(144, 70, 0, 8), 1);
        assert_eq!(p.slot(12, 70, p.row(), 8), p.cols() as usize);
        assert_eq!(p.slot(12, 20, 0, 8), 8);
        assert_eq!(lift(0, true), 0);
        assert!(lift(80, true) > 5);
        assert_eq!(lift(200, true), 5);
        assert_eq!(lift(120, false), 0)
    }
}

#[test]
fn drag_all_slots() {
    use std::path::PathBuf;
    let files: Vec<_> = (0..8).map(|i| PathBuf::from(i.to_string())).collect();
    for i in 0..files.len() {
        for slot in 0..=files.len() {
            let mut p = Panel {
                pins: files.clone(),
                ..Default::default()
            };
            p.place_item(&files, &files[i], slot);
            let mut expected = files.clone();
            let item = expected.remove(i);
            expected.insert(slot - usize::from(i < slot), item);
            assert_eq!(p.items().0, expected);
        }
    }
}

impl Panel {
    // Pin the shell's original paths, never the files that shortcuts point at.
    pub fn drop_paths(&mut self, files: &[PathBuf], paths: &[PathBuf], slot: usize) {
        let mut batch = Vec::new();
        for path in paths {
            if batch.contains(path) {
                continue;
            }
            self.hidden.retain(|p| p != path);
            if !self.pins.contains(path) {
                self.pins.push(path.clone());
            }
            batch.push(path.clone());
        }
        let mut order: Vec<_> = files
            .iter()
            .filter(|p| !batch.contains(p))
            .cloned()
            .collect();
        let at = slot.min(order.len());
        order.splice(at..at, batch);
        self.order = order;
    }
}
#[test]
fn shortcut_drops() {
    for chain in [false, true] {
        let mut p = Panel::default();
        p.extra.chain = chain;
        let [a, b, c, d] = ["A.LNK", "B.ink", "C.url", "D.lnk"].map(PathBuf::from);
        p.drop_paths(&[], &[a.clone(), c.clone()], 0);
        p.drop_paths(&p.items().0, &[b.clone(), d.clone(), b.clone()], 1);
        assert_eq!(p.items().0, [a.clone(), b.clone(), d.clone(), c.clone()]);
        p.drop_paths(&p.items().0, &[a.clone()], 3);
        assert_eq!(p.items().0, [b.clone(), d.clone(), c.clone(), a.clone()]);
        assert_eq!(p.pins.len(), 4);
        let mut copy: Panel = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert_eq!(copy.items().0, p.items().0);
        copy.remove_item(&a);
        assert!(!copy.items().0.contains(&a));
    }
}

#[test]
fn item_joins_another_ring() {
    let mut p = Panel::default();
    let files: Vec<PathBuf> = ["a", "b", "c", "d", "e"].iter().map(PathBuf::from).collect();
    p.move_to_ring(&files, 0, 1);
    assert_eq!(p.order, ["b", "c", "d", "e", "a"].map(PathBuf::from));
    assert_eq!(p.extra.ring_split, [1, 0]);
    let files = p.order.clone();
    p.move_to_ring(&files, 1, 2);
    assert_eq!(p.order, ["b", "d", "e", "a", "c"].map(PathBuf::from));
    assert_eq!(p.extra.ring_split, [1, 1]);
    // Back to the outer ring.
    let files = p.order.clone();
    p.move_to_ring(&files, 4, 0);
    assert_eq!(p.order, ["b", "d", "e", "c", "a"].map(PathBuf::from));
    assert_eq!(p.extra.ring_split, [1, 0]);
}
