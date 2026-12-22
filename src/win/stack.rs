use super::*;
// The header is composited in a horizontal scratch strip. Undo its
// eventual rotation here so glyphs stay upright on both edges.
unsafe fn vertical(dc: HDC, p: &Panel, c: style::Colors) {
    let w = p.title_width();
    let saved = SaveDC(dc);
    IntersectClipRect(dc, 0, 0, w, HEADER);
    SetGraphicsMode(dc, GM_ADVANCED as i32);
    let left = p.panel.side < 0;
    let k = if left { 1.0 } else { -1.0 };
    let transform = XFORM {
        eM11: 0.,
        eM12: k,
        eM21: -k,
        eM22: 0.,
        eDx: if left { w as f32 } else { 0. },
        eDy: if left { 0. } else { HEADER as f32 },
    };
    SetWorldTransform(dc, &transform);
    let n = p.tab_count() as i32;
    let slots = n.min((w / 88).max(2));
    let first = (p.panel.active as i32 - slots / 2).clamp(0, n - slots);
    let arrows = n == 1 && !p.extra.tabs.is_empty();
    if arrows {
        label(dc, "▲", rect(0, 0, HEADER, 36), c.accent, true, true);
        label(dc, "▼", rect(0, w - 36, HEADER, w), c.accent, true, true);
    }
    for j in 0..slots {
        let idx = (first + j) as usize;
        let active = idx == p.panel.active;
        let margin = if arrows { 39 } else { 6 };
        let top = j * w / slots
            + if p.extra.chain && p.extra.gaming {
                44
            } else {
                margin
            };
        let bottom = (j + 1) * w / slots - margin;
        if active && n > 1 {
            fill(dc, rect(3, top, 5, bottom), c.accent);
        }
        let mut letters: Vec<char> = p.tab_name(idx).trim().chars().collect();
        let (size, step, count) = p.panel.lettering(bottom - top, letters.len() as i32);
        if count <= 0 {
            continue;
        }
        if letters.len() > count as usize {
            letters.truncate(count as usize);
            letters[count as usize - 1] = '…';
        }
        let font = CreateFontW(
            -size,
            0,
            0,
            0,
            if active { 600 } else { 400 },
            0,
            0,
            0,
            1,
            0,
            0,
            4,
            0,
            wide(fonts::name(&p.panel.title_font)).as_ptr(),
        );
        let old = SelectObject(dc, font);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, rgb(if active { p.title_color(c) } else { c.fg }));
        let mut y = (top + bottom - count * step) / 2;
        for ch in letters {
            let glyph = wide(ch.to_string());
            DrawTextW(
                dc,
                glyph.as_ptr(),
                glyph.len() as i32 - 1,
                &mut rect(0, y - 4, HEADER, y + step + 4),
                DT_SINGLELINE | DT_CENTER | DT_VCENTER | DT_NOPREFIX,
            );
            y += step;
        }
        SelectObject(dc, old);
        DeleteObject(font);
    }
    RestoreDC(dc, saved);
}
pub unsafe fn header(dc: HDC, p: &Panel, c: style::Colors) {
    if p.panel.side != 0 {
        return vertical(dc, p, c);
    }
    let w = p.title_width();
    let color = p.title_color(c);
    if p.extra.chain && p.extra.gaming {
        let saved = SaveDC(dc);
        SetViewportOrgEx(dc, 42, 0, nil());
        draw_title(dc, &p.title, w - 42, color, p.centered, &p.panel.title_font);
        RestoreDC(dc, saved);
        return;
    }
    if p.tab_count() > 1 {
        let n = p.tab_count() as i32;
        let slots = n.min((w / 88).max(2));
        let first = (p.panel.active as i32 - slots / 2).clamp(0, n - slots);
        for j in 0..slots {
            let i = (first + j) as usize;
            let selected = i == p.panel.active;
            let x = j * w / slots;
            let r = (j + 1) * w / slots;
            if selected {
                fill(dc, rect(x + 10, HEADER - 4, r - 10, HEADER - 2), c.accent);
            }
            font_label(
                dc,
                p.tab_name(i),
                rect(x + 5, 0, r - 5, HEADER - 2),
                if selected { color } else { c.fg },
                selected,
                true,
                &p.panel.title_font,
            );
        }
    } else if p.extra.tabs.is_empty() {
        draw_title(dc, &p.title, w, color, p.centered, &p.panel.title_font);
    } else {
        let title = format!(
            "{}   ·   {}",
            p.title,
            p.folder
                .as_ref()
                .and_then(|f| f.file_name())
                .unwrap_or_default()
                .to_string_lossy()
        );
        label(dc, "‹", rect(0, 0, 40, HEADER), c.accent, true, true);
        label(dc, "›", rect(w - 40, 0, w, HEADER), c.accent, true, true);
        let saved = SaveDC(dc);
        SetViewportOrgEx(dc, 34, 0, nil());
        draw_title(
            dc,
            &title,
            (w - 68).max(50),
            color,
            p.centered,
            &p.panel.title_font,
        );
        RestoreDC(dc, saved);
    }
}
pub unsafe fn activate(h: HWND, i: usize) {
    state(h, |s| {
        let current = s.p.panel.active;
        if i == current || i >= s.p.tab_count() {
            return;
        }
        s.inactive
            .resize_with(s.p.panel.pages.len(), Default::default);
        s.widget.pause();
        let next = s.inactive.remove(i - usize::from(i > current));
        s.inactive.insert(
            current - usize::from(current > i),
            std::mem::replace(&mut s.widget, next),
        );
        s.p.extra.view.scroll = s.scroll;
        s.p.switch(i);
        s.tone_start = 0;
        s.undo = None;
        s.scroll = s.p.extra.view.scroll.max(0);
        s.refresh();
    });
    apply(h);
    save()
}
pub unsafe fn hit(h: HWND, x: i32) -> bool {
    let next = state(h, |s| {
        let p = &s.p;
        let n = p.tab_count() as i32;
        let w = p.title_width();
        if n <= 1 || x < 0 || x >= w {
            return None;
        }
        let slots = n.min((w / 88).max(2));
        let first = (p.panel.active as i32 - slots / 2).clamp(0, n - slots);
        let i = (first + x * slots / w) as usize;
        (i != p.panel.active).then_some(i)
    });
    if let Some(i) = next {
        activate(h, i);
        true
    } else {
        false
    }
}
pub unsafe fn try_merge(h: HWND, old: &Panel) -> bool {
    if old.extra.locked || GetAsyncKeyState(VK_SHIFT as i32) < 0 {
        return false;
    }
    let mut pt = zeroed();
    GetCursorPos(&mut pt);
    let mut target = nil();
    let mut k = GetTopWindow(nil());
    while !k.is_null() {
        if k != h
            && IsWindowVisible(k) != 0
            && WINDOWS.with(|v| {
                v.borrow()
                    .iter()
                    .any(|(w, s)| *w == k && !s.p.extra.locked && !s.p.extra.chain && !s.busy)
            })
        {
            let mut r = zeroed();
            GetWindowRect(k, &mut r);
            if pt.x > r.left + 9 && pt.x < r.right - 9 && pt.y > r.top + 6 && pt.y < r.bottom - 6 {
                target = k;
                break;
            }
        }
        k = GetWindow(k, GW_HWNDNEXT);
    }
    if target.is_null() {
        return false;
    }
    let source = state(h, |s| s.snapshot(true));
    let name = state(target, |s| s.p.title.clone());
    if !tools::confirm(h,&format!("Combine “{}” with “{}” as tabs?\n\nYou can detach the active tab from the right-click menu.",source.title,name)){return false}
    let source_widgets = state(h, |s| {
        s.inactive
            .resize_with(s.p.panel.pages.len(), Default::default);
        let mut v = std::mem::take(&mut s.inactive);
        v.insert(s.p.panel.active, std::mem::take(&mut s.widget));
        v
    });
    let index = state(target, |s| {
        let i = s.p.tab_count() + source.panel.active;
        s.inactive
            .resize_with(s.p.panel.pages.len(), Default::default);
        s.inactive.extend(source_widgets);
        s.p.combine(source);
        i
    });
    DestroyWindow(h);
    activate(target, index);
    true
}
pub unsafe fn handle(h: HWND, id: i32) {
    if id == 54 {
        let page = state(h, |s| {
            let idx = s.p.panel.active;
            s.inactive
                .resize_with(s.p.panel.pages.len(), Default::default);
            s.p.extra.view = s.widget.view(s.scroll);
            let p = s.p.detach();
            if p.is_some() {
                s.widget = s.inactive.remove(idx.saturating_sub(1));
                s.scroll = s.p.extra.view.scroll.max(0);
            }
            s.tone_start = 0;
            s.undo = None;
            s.refresh();
            p
        });
        if let Some(p) = page {
            create(p)
        }
    } else {
        let mut m = flyout::Menu::default();
        state(h, |s| {
            for i in 0..s.p.tab_count() {
                m.add(200 + i as i32, s.p.tab_name(i), i == s.p.panel.active);
            }
        });
        let i = tools::popup(h, m);
        if i >= 200 {
            activate(h, (i - 200) as usize);
        }
    }
}
pub unsafe fn coords(h: HWND, x: i32, y: i32) -> (i32, i32) {
    let mut r = zeroed();
    GetClientRect(h, &mut r);
    state(h, |s| s.p.logical(x, y, r.right, r.bottom, s.up_now))
}
pub unsafe fn side_image(
    dc: HDC,
    src: &[u32],
    stride: i32,
    w: i32,
    b: i32,
    side: i32,
    logo: bool,
    radius: i32,
) -> (HDC, HBITMAP, HGDIOBJ) {
    let mut info: BITMAPINFO = zeroed();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -b;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut buf = nil();
    let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut buf, nil(), 0);
    if bmp.is_null() {
        return (nil(), nil(), nil());
    }
    let dest = CreateCompatibleDC(dc);
    let prev = SelectObject(dest, bmp);
    layout::side_pixels(
        src,
        stride,
        b,
        w,
        side,
        std::slice::from_raw_parts_mut(buf.cast(), (w * b) as usize),
    );
    if logo {
        launcher::badge(
            std::slice::from_raw_parts_mut(buf.cast(), (w * b) as usize),
            w,
        );
    }
    raster::corners(
        std::slice::from_raw_parts_mut(buf.cast(), (w * b) as usize),
        w,
        b,
        radius,
    );
    (dest, bmp, prev)
}
