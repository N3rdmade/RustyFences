// Reconstruct foreground alpha from two GDI passes. GDI text and legacy
// Windows icons do not consistently write the alpha byte of a 32-bit DIB.
pub fn over(black: u32, white: u32, background: u32, opacity: u32) -> u32 {
    let dark = black & 0xffffff;
    let light = white & 0xffffff;
    if dark == light {
        return 0xff000000 | dark;
    }
    let chan = |v: u32, n: u32| (v >> n) & 255;
    let gap = |n| chan(light, n).saturating_sub(chan(dark, n));
    let remaining = gap(0).min(gap(8)).min(gap(16));
    let behind = (remaining * opacity + 127) / 255;
    let alpha = 255 - remaining + behind;
    let mix = |n| (chan(dark, n) + (chan(background, n) * behind + 127) / 255).min(alpha);
    (alpha << 24) | (mix(16) << 16) | (mix(8) << 8) | mix(0)
}
pub fn opacity(t: u8) -> u32 {
    255 - (t.min(100) as u32 * 255 + 50) / 100
}
pub fn title_bounds(w: i32) -> (i32, i32) {
    let inset = (w / 18).clamp(10, 20);
    (inset, w - inset)
}
pub fn title_size() -> i32 {
    TITLE_SIZE
}
const TITLE_SIZE: i32 = 18;
pub fn fit_title(w: i32, mut width: impl FnMut(i32) -> i32) -> i32 {
    let (l, r) = title_bounds(w);
    (11..=title_size())
        .rev()
        .find(|n| width(*n) <= r - l)
        .unwrap_or(11)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_color() {
        for color in [0, 0xffffff, 0x15cb54, 0xdf0315, 0x5181e9] {
            for t in 0..=95 {
                assert_eq!(over(color, color, 0x121824, opacity(t)), 0xff000000 | color)
            }
        }
    }
    #[test]
    fn separate_layers() {
        assert_eq!(over(0, 0xffffff, 0, opacity(0)), 0xff000000);
        assert_eq!(over(0, 0xffffff, 0, opacity(80)), 0x33000000);
        assert_eq!(over(0, 0xffffff, 0x224466, opacity(0)), 0xff224466);
        assert_eq!(over(0x800000, 0xff7f7f, 0, 0), 0x80800000);
    }
    #[test]
    fn title_center() {
        for w in 255..900 {
            let (a, b) = title_bounds(w);
            assert_eq!(a + b, w);
            assert!(b - a >= w - 40);
            assert!(fit_title(w, |n| n * 9) * 9 <= b - a)
        }
    }
}
pub fn finish(
    p: &mut super::Panel,
    scroll: &mut i32,
    before: super::Panel,
    original_scroll: i32,
    commit: bool,
) {
    if !commit {
        *p = before;
        *scroll = original_scroll;
    }
}
#[test]
fn save_or_cancel() {
    let original = super::Panel::default();
    let mut p = original.clone();
    p.theme = 4;
    p.black_body = true;
    p.centered = true;
    p.body_transparency = Some(57);
    p.transparency = 85;
    p.radius = 16;
    p.size = 56;
    let mut scroll = 0;
    let edited = p.clone();
    finish(&mut p, &mut scroll, original.clone(), 96, true);
    assert_eq!(p, edited);
    finish(&mut p, &mut scroll, original.clone(), 96, false);
    assert_eq!(p, original);
    assert_eq!(scroll, 96);
}

#[test]
fn scales() {
    assert_eq!(fit_title(255, |n| n * 9), 18);
    assert_eq!(fit_title(420, |n| n * 9), 18);
    assert_eq!(fit_title(255, |n| n * 18), 12);
    assert_eq!(fit_title(900, |n| n * 9), 18);
    assert_eq!(fit_title(255, |n| n * 55), 11);
}

// Scale both antialiasing passes before reconstructing the title's coverage.
pub fn title_layer(black: u32, white: u32, bar: u32, alpha: u32, fade: u8) -> u32 {
    if fade == 0 || (black & 0xffffff == 0 && white & 0xffffff == 0xffffff) {
        return over(black, white, bar, alpha);
    }
    let scale = 100 - fade.min(100) as u32;
    let dim = |c: u32| {
        let channel = |i: u32| (((c >> i) & 255) * scale + 50) / 100;
        channel(16) << 16 | channel(8) << 8 | channel(0)
    };
    over(dim(black), !dim(!white), bar, alpha)
}
#[test]
fn name_fades_over_bar() {
    for t in 0..=95 {
        let a = opacity(t);
        assert_eq!(
            title_layer(0xff00ff, 0xff00ff, 0x123456, a, 100),
            over(0, 0xffffff, 0x123456, a)
        );
        assert_eq!(
            title_layer(0, 0xffffff, 0x123456, a, 50),
            over(0, 0xffffff, 0x123456, a)
        );
    }
    assert_eq!(title_layer(0xffffff, 0xffffff, 0, 255, 50), 0xff808080);
    assert_eq!(title_layer(0, 0, 0xffffff, 255, 50), 0xff7f7f7f);
}
#[test]
fn no_background() {
    assert_eq!(over(0, 0xffffff, 0x556677, opacity(100)), 0);
    assert_eq!(over(0x123456, 0x123456, 0, opacity(100)), 0xff123456);
    assert!(opacity(99) > 0);
}

/// Picks dark or light glass from nearby brightness samples (0 to 255). The
/// median ignores a few stray dark or bright pixels, and the two thresholds
/// stop it flickering on mid tones.
pub fn light_backdrop(samples: &mut [u32], was_light: bool) -> bool {
    if samples.is_empty() {
        return was_light;
    }
    samples.sort_unstable();
    let middle = samples[samples.len() / 2];
    if was_light {
        middle >= 115
    } else {
        middle > 135
    }
}
#[test]
fn backdrop_tone() {
    assert!(light_backdrop(&mut [240, 240, 240, 10, 10], false));
    assert!(!light_backdrop(&mut [20, 20, 20, 255, 255], true));
    assert!(light_backdrop(&mut [125], true));
    assert!(!light_backdrop(&mut [125], false));
    assert!(light_backdrop(&mut [], true));
}
