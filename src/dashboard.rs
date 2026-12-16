use super::{Panel, HEADER};
pub fn size(p: &Panel) -> i32 {
    match p.extra.graph_size {
        0 => match p.extra.graph {
            7 => 80,
            8 => 96,
            5 | 6 => 150,
            _ => 100,
        },
        v => v.clamp(68, 200) as i32,
    }
}
pub fn dial(p: &Panel) -> (i32, i32, i32) {
    let r = (p.w.min(p.h - HEADER).min(size(p) * 3) / 2 - 5).max(1);
    (p.w / 2, HEADER + (p.h - HEADER) / 2, r)
}
pub fn slots(p: &Panel, n: usize) -> Vec<(i32, i32, i32)> {
    if n == 0 {
        return vec![];
    }
    if p.extra.graph == 8 {
        let (x, y, r) = dial(p);
        let d = r * 39 / 100;
        let a = (d - 3).max(1);
        return [(x, y - d), (x - d, y), (x + d, y), (x, y + d)]
            .into_iter()
            .take(n.min(4))
            .map(|(u, v)| {
                // Keep diagonal neighbours separated.
                (
                    x + (u - x) * 14 / 10,
                    y + (v - y) * 14 / 10,
                    a.min(r * 36 / 100),
                )
            })
            .collect();
    }
    let step = (size(p) + 8).min(p.w).min(p.h - HEADER).max(1);
    let cols = (p.w / step).max(1).min(n as i32);
    let radius = ((step - 8) / 2).max(1);
    (0..n as i32)
        .map(|j| {
            (
                (2 * (j % cols) + 1) * p.w / (2 * cols),
                HEADER + step / 2 + j / cols * step,
                radius,
            )
        })
        .collect()
}
pub fn order(keys: &[String], saved: &[String]) -> Vec<usize> {
    let mut idx: Vec<_> = (0..keys.len()).collect();
    idx.sort_by_key(|&i| {
        saved
            .iter()
            .position(|k| k == &keys[i])
            .unwrap_or(usize::MAX)
    });
    idx
}
#[test]
fn placement() {
    let mut p = Panel::default();
    p.w = 410;
    p.h = 350;
    p.extra.graph = 8;
    for scale in [68, 96, 200] {
        p.extra.graph_size = scale;
        let (x, y, r) = dial(&p);
        let v = slots(&p, 9);
        assert_eq!(v.len(), 4);
        for (i, &(u, w, a)) in v.iter().enumerate() {
            assert!((u - x).abs() + (w - y).abs() + a < r);
            for &(j, k, b) in &v[..i] {
                assert!((j - u).pow(2) + (k - w).pow(2) >= (a + b).pow(2));
            }
        }
    }
    p.extra.graph_size = 0;
    p.extra.graph = 7;
    assert_eq!(slots(&p, 4)[3].1, HEADER + 44);
}
#[test]
fn saved_order() {
    let keys = ["CPU", "RAM", "C:"].map(String::from);
    assert_eq!(
        order(&keys, &["RAM".into(), "GPU".into(), "CPU".into()]),
        [1, 0, 2]
    );
}
