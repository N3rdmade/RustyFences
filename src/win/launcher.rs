use super::*;
unsafe fn frame(h: HWND, w: i32, b: i32, draw: impl FnOnce(HDC, &mut [u32])) {
    let mut info: BITMAPINFO = zeroed();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -b;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let dc = CreateCompatibleDC(nil());
    let mut ptr = nil();
    let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut ptr, nil(), 0);
    if !bmp.is_null() {
        let old = SelectObject(dc, bmp);
        let data = std::slice::from_raw_parts_mut(ptr.cast(), (w * b) as usize);
        data.fill(0u32);
        draw(dc, data);
        let blend = BLENDFUNCTION {
            BlendOp: 0,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: 1,
        };
        UpdateLayeredWindow(
            h,
            nil(),
            null(),
            &SIZE { cx: w, cy: b },
            dc,
            &POINT { x: 0, y: 0 },
            0,
            &blend,
            ULW_ALPHA,
        );
        SelectObject(dc, old);
        DeleteObject(bmp);
    }
    DeleteDC(dc);
}
use crate::chain::logo;
pub fn badge(data: &mut [u32], w: i32) {
    static MINI: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();
    let thumb = MINI.get_or_init(|| raster::scale_frame(logo(), 76, 76, 40, 40));
    for (k, p) in thumb.iter().enumerate() {
        if let Some(d) = data.get_mut((2 + k / 40) * w as usize + 2 + k % 40) {
            *d = raster::composite(*p, *d)
        }
    }
}
pub unsafe fn paint(h: HWND) {
    let mut ps = zeroed();
    BeginPaint(h, &mut ps);
    let mut r = zeroed();
    GetClientRect(h, &mut r);
    let n = r.right.clamp(chain::ICON_MIN, chain::ICON_MAX);
    if state(h, |s| {
        !s.p.extra.gaming
            && !s.p.extra.systems.is_empty()
            && s.p.extra.trigger.as_ref().is_none_or(|p| p.is_dir())
    }) {
        let pixels = chain::emulator_pixels(n as usize);
        frame(h, n, n, |_, data| {
            for (d, p) in data.iter_mut().zip(pixels) {
                *d = p.max(0x01000000)
            }
        });
        EndPaint(h, &ps);
        return;
    }
    if state(h, |s| s.p.extra.gaming) {
        let b = r.bottom.max(1);
        let pixels = crate::chain::game_pixels(n as usize, b as usize);
        frame(h, n, b, |_, data| {
            for (d, p) in data.iter_mut().zip(&pixels) {
                *d = (*p).max(0x01000000)
            }
        });
        EndPaint(h, &ps);
        return;
    }
    let path = state(h, |s| {
        s.p.extra
            .trigger
            .clone()
            .filter(|p| p.exists())
            .or(s.p.folder.clone())
    })
    .unwrap_or_else(|| config().parent().unwrap().to_owned());
    let art = n;
    let pad = (n - art) / 2;
    let icon = icons::Icon::load(&path, art);
    frame(h, n, n, |dc, data| {
        data.fill(0x01000000);
        icon.stamp(dc, data, n, pad, pad, art);
    });
    EndPaint(h, &ps);
}
unsafe extern "system" fn strip_proc(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        WM_NCHITTEST => HTCLIENT as isize,
        WM_ERASEBKGND => 1,
        _ => DefWindowProcW(h, msg, w, l),
    }
}
pub unsafe fn open(h: HWND, folder: Option<PathBuf>) {
    let mut r = zeroed();
    GetWindowRect(h, &mut r);
    let mut pt = zeroed();
    GetCursorPos(&mut pt);
    let embedded = folder.is_some();
    let (x, y, dx, dy, _) = if embedded {
        let a = work(&rect(pt.x, pt.y, pt.x + 1, pt.y + 1));
        let (dx, dy, cap) = chain::direction(a, pt.x, pt.y);
        (pt.x, pt.y, dx, dy, cap)
    } else {
        {
            let a = work(&r);
            let side = state(h, |s| s.p.panel.side);
            if side == 0 {
                chain::bar_route(a, bx(r))
            } else {
                let x = if side < 0 { r.right - 38 } else { r.left + 38 };
                let d = if side < 0 {
                    a.2 - r.right
                } else {
                    r.left - a.0
                };
                (x, (r.top + r.bottom) / 2, -side, 0, ((d - 8) / 76).max(1))
            }
        }
    };
    let mut files = if let Some(dir) = folder {
        let mut p = Panel::default();
        p.folder = Some(dir);
        p.items().0
    } else {
        state(h, |s| s.files.clone())
    };
    if files.is_empty() {
        alert(
            h,
            "No items yet. Drop shortcuts on the launcher or choose a folder in Settings.",
        );
        return;
    }
    let a = work(&rect(x, y, x + 1, y + 1));

    let (names, above, daisy, face, fg) = state(h, |s| {
        (
            !embedded && s.p.extra.chain_names,
            s.p.extra.names_above,
            !embedded && s.p.extra.daisy,
            s.p.panel.icon_font.clone(),
            s.p.colors(sync::current()).fg,
        )
    });
    let (requested, base, g, d, rings) = if embedded {
        (56, 56, 0, 0, 1)
    } else {
        state(h, |s| {
            (
                chain::radial_size(&s.p),
                chain::artwork_size(&s.p),
                s.p.extra.radial_gap,
                s.p.extra.radial_distance,
                chain::rings(&s.p),
            )
        })
    };
    let ring = if daisy {
        chain::Route::layered(
            work(&r),
            bx(r),
            files.len() as i32,
            names,
            g,
            d,
            requested,
            rings,
        )
    } else {
        None
    };
    let half = requested / 2 + 10;
    let margin = half + 7;
    let extra = if names { 22 } else { 0 };
    let x = if dy != 0 {
        x.clamp(a.0 + margin, (a.2 - margin).max(a.0 + margin))
    } else {
        x
    };
    let y = if dx != 0 {
        let lo = a.1 + margin + if above { extra } else { 0 };
        let hi = a.3 - margin - if above { 0 } else { extra };
        y.clamp(lo, hi.max(lo))
    } else {
        y
    };
    let route = ring.unwrap_or_else(|| {
        chain::Route::straight(
            a,
            (x, y),
            (dx, dy),
            files.len() as i32,
            requested,
            names,
            g,
            d,
        )
    });
    let (x, y) = if ring.is_some() { route.center } else { (x, y) };
    let count = route.count;
    let last = route.point((count - 1) as f32);
    let len = (last.0 - x) * dx + (last.1 - y) * dy;
    let (mut left, mut top, mut right, mut bottom) = (x, y, x, y);
    for i in 0..count {
        let (u, v) = route.point(i as f32);
        left = left.min(u);
        top = top.min(v);
        right = right.max(u);
        bottom = bottom.max(v);
    }
    let mx = (half + 8).max(46);
    let my = half + 26;
    left -= mx;
    top -= my;
    let (w, b) = (right + mx - left, bottom + my - top);
    let class = wide("RustyFencesChainStrip");
    let mut wc: WNDCLASSW = zeroed();
    wc.lpfnWndProc = Some(strip_proc);
    wc.hInstance = GetModuleHandleW(null());
    wc.lpszClassName = class.as_ptr();
    wc.hCursor = LoadCursorW(nil(), IDC_ARROW);
    RegisterClassW(&wc);
    let pop = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        class.as_ptr(),
        null(),
        WS_POPUP,
        left,
        top,
        w,
        b,
        h,
        nil(),
        GetModuleHandleW(null()),
        nil(),
    );
    if pop.is_null() {
        return;
    }
    state(h, |s| s.busy = true);
    if !embedded {
        drops::register(pop, h);
    }
    let mut cache = HashMap::new();
    let mut idle = false;
    let mut offset = 0usize;
    ShowWindow(pop, SW_SHOWNOACTIVATE);
    let timer = SetTimer(pop, 1, 16, None);
    let tip = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
        wide("STATIC").as_ptr(),
        null(),
        WS_POPUP,
        0,
        0,
        174,
        28,
        pop,
        nil(),
        GetModuleHandleW(null()),
        nil(),
    );
    let mut prior = -1;
    let mut first = true;
    let mut start = GetTickCount64();
    let mut hot = -1;
    let mut since = start;
    let mut pressed = -1;
    let mut outside = 0;
    let mut pick = None;
    let mut context = None;
    let mut dragging = false;
    let mut msg: MSG = zeroed();
    while timer != 0 && IsWindow(h) != 0 {
        let ok = GetMessageW(&mut msg, nil(), 0, 0);
        if ok <= 0 {
            if ok == 0 {
                PostQuitMessage(msg.wParam as i32);
            }
            break;
        }
        if msg.hwnd == pop && matches!(msg.message, WM_DROPFILES | drops::RECEIVED) {
            drops::consume(
                h,
                pop,
                msg.message,
                msg.wParam,
                Some(chain::Route { offset, ..route }),
            );
            break;
        }
        if dragging {
            if GetCapture() != pop || GetAsyncKeyState(VK_ESCAPE as i32) < 0 {
                break;
            }
            if msg.hwnd == pop && msg.message == WM_LBUTTONUP {
                drag::update_at(h, msg.pt);
                if state(h, |s| s.press.as_ref().is_some_and(|p| !p.moving)) {
                    pt = msg.pt;
                    if state(h, |s| s.strip.and_then(|v| v.slot(pt.x, pt.y)))
                        == Some(offset + pressed as usize)
                    {
                        pick = Some(files[offset + pressed as usize].clone())
                    }
                    drag::finish(h, false);
                } else {
                    let reordered = state(h, |s| {
                        matches!(s.glide.mode, glide::Mode::Hold(..)) && s.press.is_some()
                    });
                    drag::finish(h, true);
                    if reordered {
                        files = state(h, |s| {
                            s.strip = None;
                            s.busy = true;
                            s.files.clone()
                        });
                        dragging = false;
                        pressed = -1;
                        hot = -1;
                        prior = -2;
                        idle = false;
                        cache.clear();
                        continue;
                    }
                }
                dragging = false;
                break;
            }
            if msg.hwnd == pop && msg.message == WM_MOUSEMOVE {
                drag::update_at(h, msg.pt);
                continue;
            }
            if msg.message == WM_RBUTTONDOWN {
                break;
            }
        }
        if msg.message == WM_KEYDOWN && msg.wParam == VK_ESCAPE as usize {
            break;
        }
        if msg.hwnd != pop
            && matches!(
                msg.message,
                WM_LBUTTONDOWN
                    | WM_RBUTTONDOWN
                    | WM_RBUTTONUP
                    | WM_HOTKEY
                    | WM_DROPFILES
                    | drops::RECEIVED
                    | WM_NCLBUTTONDOWN
                    | WM_CLOSE
                    | WM_LBUTTONDBLCLK
            )
        {
            PostMessageW(msg.hwnd, msg.message, msg.wParam, msg.lParam);
            break;
        }
        if msg.hwnd != pop && !(msg.message == WM_MOUSEWHEEL && msg.hwnd == h) {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            continue;
        }
        if msg.message == WM_TIMER {
            GetCursorPos(&mut pt);
        } else {
            pt = msg.pt;
        }
        let along = (pt.x - x) * dx + (pt.y - y) * dy;
        let across = ((pt.x - x) * dy - (pt.y - y) * dx).abs();
        let now = GetTickCount64();
        let next = route.slot(pt.x, pt.y).map_or(-1, |i| i as i32);
        let next = if first
            || next < 0
            || (chain::travel(next, now - start) - 76. * (next + 1) as f32).abs() > 22.
        {
            -1
        } else {
            next
        };
        if next != hot {
            idle = false;
            hot = next;
            since = now
        }
        match msg.message {
            WM_RBUTTONDOWN => {}
            WM_RBUTTONUP => {
                if hot >= 0 && (hot as usize + offset) < files.len() {
                    context = Some(offset as i32 + hot)
                }
                break;
            }
            WM_LBUTTONDOWN => {
                if hot < 0 {
                    break;
                }
                pressed = hot;
                if !embedded && !state(h, |s| s.p.extra.locked) {
                    let index = offset + hot as usize;
                    let path = files[index].clone();
                    let (art, n) = state(h, |s| {
                        (
                            s.p.extra
                                .art
                                .iter()
                                .find(|v| v.0 == path)
                                .map(|v| v.1.clone())
                                .unwrap_or_else(|| path.clone()),
                            base,
                        )
                    });
                    drag::begin_at(h, pop, path.clone(), index, msg.pt);
                    dragging = GetCapture() == pop;
                    if !dragging {
                        break;
                    }
                    let icon = icons::Icon::load(&art, n);
                    state(h, |s| {
                        s.strip = Some(chain::Route { offset, ..route });
                        s.icons.insert(path.clone(), icon);
                        s.glide = Default::default();
                    });

                    if dragging {
                        ShowWindow(tip, SW_HIDE);
                        idle = false;
                    }
                }
            }
            WM_LBUTTONUP => {
                if hot >= 0 && hot == pressed {
                    pick = Some(files[offset + hot as usize].clone());
                    break;
                }
                pressed = -1;
            }
            WM_MOUSEWHEEL if !dragging => {
                offset = (offset as i32 - if (msg.wParam >> 16) as i16 > 0 { 1 } else { -1 })
                    .clamp(0, files.len() as i32 - count) as usize;
                pressed = -1;
                idle = false;
                prior = -2;
                cache.clear();
            }
            WM_TIMER => {
                if GetAsyncKeyState(VK_ESCAPE as i32) < 0 {
                    break;
                }
                if !dragging
                    && (embedded || PtInRect(&r, pt) == 0)
                    && (if ring.is_some() {
                        (pt.x - x).pow(2) + (pt.y - y).pow(2)
                            > (route.radius as i32 + my + 4).pow(2)
                    } else {
                        across > my.max(70) || along < -49 || along > len + my.max(68)
                    })
                {
                    if outside == 0 {
                        outside = now
                    } else if now - outside > 285 {
                        break;
                    }
                } else {
                    outside = 0
                }
                for i in 0..count {
                    let k = offset + i as usize;
                    cache.entry(k).or_insert_with(|| {
                        let path = state(h, |s| {
                            s.p.extra
                                .art
                                .iter()
                                .find(|e| e.0 == files[k])
                                .map(|e| e.1.clone())
                        })
                        .unwrap_or_else(|| files[k].clone());
                        icons::Icon::load(&path, 0)
                    });
                }
                if first {
                    first = false;
                    start = GetTickCount64();
                    since = start;
                    continue;
                }
                let age = now - start;
                if embedded && !dragging && prior != hot && !tip.is_null() {
                    prior = hot;
                    if hot < 0 {
                        ShowWindow(tip, SW_HIDE);
                    } else {
                        let (cx, cy) = route.point(hot as f32);
                        let tx = if dx != 0 {
                            cx - 87
                        } else if cx - a.0 > 228 {
                            cx - 222
                        } else {
                            cx + 48
                        };
                        let ty = if dy != 0 {
                            cy - 14
                        } else if cy - a.1 > 80 {
                            cy - 76
                        } else {
                            cy + 48
                        };
                        SetWindowPos(
                            tip,
                            HWND_TOPMOST,
                            tx.clamp(a.0, (a.2 - 174).max(a.0)),
                            ty.clamp(a.1, (a.3 - 28).max(a.1)),
                            174,
                            28,
                            SWP_NOACTIVATE,
                        );
                        let path = &files[offset + hot as usize];
                        let name = state(h, |s| s.p.display_label(path, path.is_dir()));
                        frame(tip, 174, 28, |dc, data| {
                            fill(dc, rect(0, 0, 174, 28), 0x151820);
                            label(dc, &name, rect(9, 0, 165, 28), 0xffffff, false, true);
                            GdiFlush();
                            for (k, p) in data.iter_mut().enumerate() {
                                let x = k % 174;
                                let y = k / 174;
                                let u = 8usize.saturating_sub(x.min(173 - x));
                                let v = 8usize.saturating_sub(y.min(27 - y));
                                if u * u + v * v > 64 {
                                    *p = 0
                                } else {
                                    *p |= 0xff000000
                                }
                            }
                        });
                        ShowWindow(tip, SW_SHOWNOACTIVATE);
                    }
                }
                if dragging {
                    drag::update_at(h, pt);
                    if GetCapture() != pop {
                        break;
                    }
                }
                if idle && !dragging {
                    continue;
                }
                idle = hot < 0 && age > 450 + count as u64 * 38 && now - since > 120;
                frame(pop, w, b, |dc, data| {
                    for i in 0..count {
                        let (cx, cy) = route.point(i as f32);
                        for j in cy - top - half..cy - top + half {
                            let k = (j * w + cx - left - half) as usize;
                            data[k..k + (2 * half) as usize].fill(0x01000000);
                        }
                    }
                    for i in (0..count)
                        .filter(|i| *i != hot)
                        .chain((hot >= 0).then_some(hot))
                    {
                        let (cx, cy, ready) = if dragging
                            || state(h, |s| !s.glide.expired(now) && !s.glide.cells.is_empty())
                        {
                            let k = offset + i as usize;
                            let (hide, pos) = state(h, |s| {
                                (s.glide.hidden(k), s.glide.at(k, now, files.len()).0)
                            });
                            if hide {
                                continue;
                            }
                            let (cx, cy) = route.point(pos - offset as f32);
                            (cx, cy, true)
                        } else {
                            let (cx, cy) = route.point(i as f32);
                            let t =
                                (chain::travel(i, age) / (76. * (i + 1) as f32)).clamp(0., 1.04);
                            if t < 0.12 {
                                continue;
                            }
                            (
                                x + ((cx - x) as f32 * t).round() as i32,
                                y + ((cy - y) as f32 * t).round() as i32,
                                t >= 0.99,
                            )
                        };
                        let t = (now - since) as f32 / 1000.;
                        let n = if i == hot {
                            (base as f32 + 20. - 20. * (-10. * t).exp() * (21. * t).cos()
                                + 2. * (t * 5.).sin()) as i32
                        } else {
                            base
                        };
                        let u = cx - left - n / 2;
                        let v = cy - top - n / 2;
                        cache[&(offset + i as usize)].stamp(dc, data, w, u, v, n);
                        if names && ready {
                            let path = &files[offset + i as usize];
                            let title = state(h, |s| s.p.display_label(path, path.is_dir()));
                            let ty = cy - top + if above { -n / 2 - 21 } else { n / 2 + 1 };
                            caption(dc, data, w, cx - left, ty, &title, &face, fg);
                        }
                    }
                });
            }
            _ => {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
    if GetCapture() == pop {
        ReleaseCapture();
    }
    if !tip.is_null() {
        DestroyWindow(tip);
    }
    if !embedded {
        drops::revoke(pop);
    }
    DestroyWindow(pop);
    if IsWindow(h) == 0 {
        return;
    }
    if dragging {
        drag::finish(h, false);
    }
    state(h, |s| {
        s.strip = None;
        s.busy = false;
        s.glide = Default::default();
    });
    if let Some(i) = context {
        menu_for(h, i, files.get(i as usize).cloned());
        return;
    }
    if let Some(path) = pick {
        launch(h, path)
    }
}

unsafe fn caption(
    dc: HDC,
    data: &mut [u32],
    w: i32,
    x: i32,
    y: i32,
    name: &str,
    face: &str,
    fg: u32,
) {
    if x < 37 || x + 37 > w || y < 0 || (y + 20) * w > data.len() as i32 {
        return;
    }
    let r = rect(x - 36, y, x + 36, y + 20);
    fill(dc, r, 0);
    font_label(dc, name, r, 0xffffff, false, true, face);
    GdiFlush();
    let mut mask = [0u32; 1440];
    for j in 0..20 {
        for i in 0..72 {
            let p = data[((y + j) * w + x - 36 + i) as usize];
            mask[(j * 72 + i) as usize] = ((p & 255) + (p >> 8 & 255) + (p >> 16 & 255)) / 3;
        }
    }
    let shadow = if fg < 0x808080 { 0xffffff } else { 0 };
    for j in 0..20 {
        for i in 0..72 {
            let k = (j * 72 + i) as usize;
            let a = mask[k];
            let b = if j > 0 { mask[k - 72] * 4 / 5 } else { 0 };
            let ch = |shift: u32| {
                ((fg >> shift & 255) * a + (shadow >> shift & 255u32) * b * (255 - a) / 255) / 255
            };
            data[((y + j) * w + x - 36 + i) as usize] =
                ((a + b * (255 - a) / 255).max(1) << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0);
        }
    }
}
