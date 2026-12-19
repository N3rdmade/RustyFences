// SVG pictures as icons, drawn here so they need no shell handler. Shapes, paths, gradients and
// the like are drawn. Text, outside images and anything that reaches other files are left out.
use resvg::{tiny_skia, usvg};

/// The largest file read.
const LIMIT: usize = 1 << 20;

/// `data` drawn to fit a square of `side` pixels, as premultiplied 0xAARRGGBB pixels with its width
/// and height. Nothing for anything that is not a plain SVG picture.
pub fn render(data: &[u8], side: u32) -> Option<(Vec<u32>, usize, usize)> {
    if data.is_empty() || data.len() > LIMIT || !(8..=1024).contains(&side) {
        return None;
    }
    // A picture is drawn from its own bytes alone: no file or address it names is opened.
    let resolvers = usvg::Resolvers {
        image_href: usvg::ImageHrefResolver {
            resolve_string: Box::new(|_, _, _| None),
            ..Default::default()
        },
    };
    let tree = usvg::Tree::from_data(data, &usvg::Options::default(), &resolvers).ok()?;
    let size = tree.size();
    let (w, h) = (size.width(), size.height());
    if !(w.is_finite() && h.is_finite()) || w < 0.01 || h < 0.01 {
        return None;
    }
    let scale = side as f32 / w.max(h);
    let (pw, ph) = (((w * scale).ceil() as u32).max(1), ((h * scale).ceil() as u32).max(1));
    let (pw, ph) = (pw.min(side), ph.min(side));
    let mut map = tiny_skia::Pixmap::new(pw, ph)?;
    let fit = tiny_skia::Transform::from_scale(pw as f32 / w, ph as f32 / h);
    resvg::render(&tree, fit, &mut map.as_mut());
    let pixels = map
        .data()
        .chunks_exact(4)
        .map(|p| u32::from(p[3]) << 24 | u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2]))
        .collect();
    Some((pixels, pw as usize, ph as usize))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn draws_shapes_to_fit() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20">
            <rect width="40" height="20" fill="#ff0000"/></svg>"##;
        let (pixels, w, h) = render(svg, 64).unwrap();
        assert_eq!((w, h), (64, 32));
        assert_eq!(pixels.len(), 64 * 32);
        assert!(pixels.iter().all(|&c| c == 0xffff0000));
    }
    #[test]
    fn keeps_what_is_clear_clear() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10">
            <circle cx="5" cy="5" r="4" fill="#00ff00"/></svg>"##;
        let (pixels, w, h) = render(svg, 32).unwrap();
        assert_eq!((w, h), (32, 32));
        assert_eq!(pixels[0], 0);
        assert_eq!(pixels[16 * 32 + 16], 0xff00ff00);
    }
    #[test]
    fn refuses_what_is_not_a_picture() {
        assert!(render(b"", 64).is_none());
        assert!(render(b"<html><body>hello</body></html>", 64).is_none());
        assert!(render(b"not xml at all", 64).is_none());
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"/>"#;
        assert!(render(svg, 4).is_none());
        assert!(render(&vec![b' '; LIMIT + 1], 64).is_none());
    }
    #[test]
    fn does_not_read_other_files() {
        // A picture that points at a file draws without it: nothing is fetched.
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"
            width="8" height="8"><image xlink:href="C:/Windows/win.ini" width="8" height="8"/></svg>"##;
        if let Some((pixels, ..)) = render(svg, 16) {
            assert!(pixels.iter().all(|&c| c == 0));
        }
    }
}
