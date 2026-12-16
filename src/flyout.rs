pub const WIDTH: i32 = 256;
pub struct Entry {
    pub id: i32,
    pub name: String,
    pub checked: bool,
    pub top: i32,
    pub bottom: i32,
}
#[derive(Default)]
pub struct Menu {
    pub rows: Vec<Entry>,
    pub height: i32,
}
impl Menu {
    pub fn new() -> Self {
        let mut m = Self::default();
        m.add(13, "RustyFences settings…", false);
        m.divider();
        m
    }
    pub fn add(&mut self, id: i32, name: impl Into<String>, checked: bool) {
        self.rows.push(Entry {
            id,
            name: name.into(),
            checked,
            top: 0,
            bottom: 0,
        })
    }
    pub fn divider(&mut self) {
        self.add(0, "", false)
    }
    pub fn layout(&mut self, available: i32) {
        let count = self.rows.iter().filter(|v| v.id != 0).count() as i32;
        let divs = self.rows.len() as i32 - count;
        let row = ((available - 22 - divs * 9) / count).clamp(22, 30);
        let mut y = 7;
        for e in &mut self.rows {
            e.top = y;
            y += match e.id {
                0 => 9,
                13 => row + 8,
                8001 | 8002 | 8004 | 8005 | 8006 | 8007 => 44,
                _ => row,
            };
            e.bottom = y;
        }
        self.height = y + 7;
    }
    pub fn hit(&self, x: i32, y: i32) -> i32 {
        if !(5..WIDTH - 5).contains(&x) {
            return 0;
        }
        self.rows
            .iter()
            .find(|e| y >= e.top && y < e.bottom)
            .map_or(0, |v| v.id)
    }
    pub fn step(&self, active: i32, delta: i32) -> i32 {
        let n = self.rows.len() as i32;
        let mut i = self
            .rows
            .iter()
            .position(|e| e.id == active && active != 0)
            .map(|v| v as i32)
            .unwrap_or(if delta > 0 { -1 } else { 0 });
        for _ in 0..n {
            i = (i + delta).rem_euclid(n);
            let id = self.rows[i as usize].id;
            if id != 0 {
                return id;
            }
        }
        0
    }
}
// Two separable box passes soften the desktop without retaining an unblurred copy.
pub fn frost(data: &mut [u32], w: usize) {
    let h = data.len() / w;
    let mut tmp = vec![0; data.len()];
    fn pass(src: &[u32], dst: &mut [u32], n: usize, lines: usize, stride: usize, offset: usize) {
        for line in 0..lines {
            let base = line * offset;
            let mut sum = [0i32; 3];
            for i in 0..n + 10 {
                for (j, sign) in [(i as i32, 1), (i as i32 - 21, -1)] {
                    if j >= 0 && j < n as i32 {
                        let pixel = src[base + j as usize * stride];
                        for c in 0..3 {
                            sum[c] += sign * ((pixel >> (8 * c)) & 255) as i32;
                        }
                    }
                }
                if i >= 10 {
                    let count = ((i + 1).min(n) - (i + 1).saturating_sub(21)) as i32;
                    let val = |c: usize| (sum[c] / count) as u32;
                    dst[base + (i - 10) * stride] = val(0) | (val(1) << 8) | (val(2) << 16);
                }
            }
        }
    }
    for _ in 0..2 {
        pass(data, &mut tmp, w, h, 1, w);
        pass(&tmp, data, h, w, w, 1);
    }
    for pix in data {
        let mix = |s: u32| (((*pix >> s) & 255) * 21 + ((0x111824u32 >> s) & 255) * 79) / 100;
        *pix = mix(0) | (mix(8) << 8) | (mix(16) << 16);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_and_navigation() {
        let mut m = Menu::new();
        m.add(10, "Open", false);
        m.add(12, "Exit", false);
        m.layout(700);
        assert_eq!(m.hit(30, 15), 13);
        assert_eq!(m.hit(10, m.rows[1].top), 0);
        assert_eq!(m.step(13, 1), 10);
        assert_eq!(m.step(10, -1), 13);
        assert_eq!(m.step(13, -1), 12);
        assert_eq!(m.step(12, 1), 13);
    }
    #[test]
    fn large_menu() {
        let mut m = Menu::new();
        for i in 1..=19 {
            m.add(i + 20, "Action", true);
        }
        m.divider();
        m.divider();
        m.divider();
        m.layout(600);
        assert!(m.height <= 600);
        for e in &m.rows {
            assert_eq!(m.hit(20, e.bottom - 1), e.id);
        }
    }
    #[test]
    fn tint_contrast() {
        for color in [0xffffff, 0, 0x774433] {
            let mut pixels = vec![color; WIDTH as usize * 103];
            frost(&mut pixels, WIDTH as usize);
            assert!(pixels.iter().all(|&v| v == pixels[0] && v <= 0x454b53));
        }
    }
}
#[test]
fn slider_hit_areas() {
    let mut menu = Menu::new();
    menu.add(8001, "Edge gap", false);
    menu.add(8002, "Corners", false);
    menu.add(8006, "Icon size", false);
    menu.add(8004, "Extra icon spacing", false);
    menu.add(8005, "Extra distance", false);
    menu.add(3, "Rename", false);
    menu.layout(1080);
    for row in &menu.rows[2..7] {
        assert_eq!(row.bottom - row.top, 44);
        for x in [20, 128, 236] {
            assert_eq!(menu.hit(x, row.top + 32), row.id);
        }
    }
}
