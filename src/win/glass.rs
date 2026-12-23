use super::*;
use crate::flyout::{slider, Menu, WIDTH as W};
const END: u32 = WM_APP + 82;
struct Popup {
    owner: HWND,
    menu: Menu,
    backdrop: HBITMAP,
    hot: i32,
    pressed: i32,
}
unsafe fn background(x: i32, y: i32, h: i32) -> HBITMAP {
    let screen = GetDC(nil());
    if screen.is_null() {
        return nil();
    }
    let mut info: BITMAPINFO = zeroed();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = W;
    info.bmiHeader.biHeight = -h;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut bits = nil();
    let bmp = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, nil(), 0);
    if !bmp.is_null() {
        let dc = CreateCompatibleDC(screen);
        let prev = SelectObject(dc, bmp);
        let ok = BitBlt(dc, 0, 0, W, h, screen, x, y, SRCCOPY | CAPTUREBLT);
        GdiFlush();
        SelectObject(dc, prev);
        DeleteDC(dc);
        let data = std::slice::from_raw_parts_mut(bits as *mut u32, (W * h) as usize);
        if ok != 0 {
            flyout::frost(data, W as usize);
        } else {
            data.fill(0x172331);
        }
    }
    ReleaseDC(nil(), screen);
    bmp
}
unsafe fn draw(h: HWND, p: &Popup) {
    let mut ps = zeroed();
    let out = BeginPaint(h, &mut ps);
    let ht = p.menu.height;
    let dc = CreateCompatibleDC(out);
    let mut bits = nil();
    let bmp = if p.menu.rows.iter().any(|e|e.icon.is_some()) {
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = W;
        info.bmiHeader.biHeight = -ht;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        CreateDIBSection(out, &info, DIB_RGB_COLORS, &mut bits, nil(), 0)
    } else {
        CreateCompatibleBitmap(out, W, ht)
    };
    if bmp.is_null() {
        DeleteDC(dc);
        EndPaint(h, &ps);
        return;
    }
    let old = SelectObject(dc, bmp);
    if !p.backdrop.is_null() {
        let src = CreateCompatibleDC(out);
        let prev = SelectObject(src, p.backdrop);
        BitBlt(dc, 0, 0, W, ht, src, 0, 0, SRCCOPY);
        SelectObject(src, prev);
        DeleteDC(src);
    } else {
        fill(dc, rect(0, 0, W, ht), 0x172331);
    }
    for (inset, color) in [(0, 0x070c13), (1, 0x0c121b), (2, 0x42505e)] {
        let d = 24 - 2 * inset;
        let r = CreateRoundRectRgn(inset, inset, W + 1 - inset, ht + 1 - inset, d, d);
        let brush = CreateSolidBrush(rgb(color));
        FrameRgn(dc, r, brush, 1, 1);
        DeleteObject(brush);
        DeleteObject(r);
    }
    let accent = 0xaaddff;
    for e in &p.menu.rows {
        let (t, b) = (e.top, e.bottom);
        if e.id == 0 {
            fill(dc, rect(16, t + 4, W - 16, t + 5), 0x526070);
            continue;
        }
        if slider(e.id) {
            let (value, max) = geometry(p.owner, e.id);
            let px = if e.id == 8010 {
                items::SIZES[value as usize]
            } else {
                value
            };
            if e.id == p.hot {
                fill(dc, rect(7, t, W - 7, b), 0x23384c);
            }
            label(
                dc,
                &e.name,
                rect(17, t, W - 78, t + 23),
                0xeaf4ff,
                false,
                false,
            );
            label(
                dc,
                &if e.id == 8011 {
                    px.to_string()
                } else {
                    format!("{px} px")
                },
                rect(W - 77, t, W - 9, t + 23),
                accent,
                false,
                true,
            );
            let min = minimum(e.id);
            let pos = 20 + (value - min) * (W - 40) / (max - min);
            fill(dc, rect(20, t + 30, W - 20, t + 33), 0x526070);
            fill(dc, rect(20, t + 30, pos, t + 33), accent);
            if min < 0 {
                let zero = 20 + (W - 40) * (-min) / (max - min);
                fill(dc, rect(zero, t + 26, zero + 2, t + 37), 0xffffff);
            }
            let brush = CreateSolidBrush(accent.swap_bytes() >> 8);
            let prev = SelectObject(dc, brush);
            Ellipse(dc, pos - 7, t + 24, pos + 8, t + 39);
            SelectObject(dc, prev);
            DeleteObject(brush);
            continue;
        }
        let settings = e.id == 13;
        let danger = matches!(e.id, 9 | 11 | 12);
        if e.id == p.hot || settings {
            let c = if p.hot != e.id {
                0x23384c
            } else if danger {
                0x693940
            } else {
                0x345674
            };
            let brush = CreateSolidBrush(rgb(c));
            let prev = SelectObject(dc, brush);
            let pen = SelectObject(dc, GetStockObject(NULL_PEN));
            RoundRect(dc, 7, t, W - 6, b, 14, 14);
            SelectObject(dc, prev);
            SelectObject(dc, pen);
            DeleteObject(brush);
        }
        let glyph = if e.checked {
            "✓"
        } else {
            match e.id {
                13 => "⚙",
                8 => "+",
                19 => "↶",
                _ => "",
            }
        };
        if let Some(key) = e.icon {
            let canvas=loot_widget::Canvas{bits:bits.cast(),w:W,h:ht};
            canvas.icon(key,15,(t+b)/2-9,18,if e.checked{0xa3fbd1}else{0xe3f4ff});
        }
        if e.icon.is_some() && e.checked {
            label(dc, "✓", rect(W-34,t,W-10,b), 0xa3fbd1, true, true);
        } else if !glyph.is_empty() {
            label(dc, glyph, rect(9, t, 40, b), accent, true, true);
        }
        let color = if settings {
            0xe3f4ff
        } else if matches!(e.id, 9 | 11) {
            0xffc1bd
        } else {
            0xf5f8ff
        };
        if let Some(name) = e.name.strip_suffix("  ›") {
            label(dc, name, rect(42, t, W - 34, b), color, false, false);
            label(dc, "›", rect(W - 34, t, W - 10, b), accent, true, true);
        } else {
            let pad=if e.icon.is_some() && e.checked {34} else {12};
            label(dc, &e.name, rect(42, t, W - pad, b), color, settings, false);
        }
        if e.id == 3 {
            label(dc, "F2", rect(W - 52, t, W - 14, b), 0xc5d6e6, false, true);
        }
    }
    BitBlt(out, 0, 0, W, ht, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    EndPaint(h, &ps);
}
fn minimum(id: i32) -> i32 {
    match id {
        8001 => -64,
        8004 => -40,
        8005 => -96,
        8006 => 32,
        8007 => 68,
        8009 => -4,
        8011 => 1,
        8012 => 24,
        8013 => rings::MIN_GAP,
        _ => 0,
    }
}
unsafe fn geometry(owner: HWND, id: i32) -> (i32, i32) {
    state(owner, |s| {
        if id == 8010 {
            (
                items::SIZES
                    .iter()
                    .position(|v| *v == s.p.size)
                    .unwrap_or(2) as i32,
                items::SIZES.len() as i32 - 1,
            )
        } else if id == 8009 {
            (s.p.opt.spacing, 20)
        } else if id == 8012 {
            (launcher::hand_settings(s).0, 840)
        } else if id == 8013 {
            (launcher::hand_settings(s).1, 160)
        } else if id == 8011 {
            (chain::rings(&s.p) as i32, 3)
        } else if id == 8008 {
            (s.p.extra.chain_padding as i32, 12)
        } else if id == 8007 {
            (dashboard::size(&s.p), 200)
        } else if id == 8006 {
            (chain::radial_size(&s.p), 128)
        } else if id == 8004 {
            (s.p.extra.radial_gap as i32, 100)
        } else if id == 8005 {
            (s.p.extra.radial_distance as i32, 320)
        } else if id == 8001 {
            (s.p.extra.edge_gap as i32, 96)
        } else {
            (s.p.radius, 22)
        }
    })
}
unsafe fn slide(h: HWND, owner: HWND, id: i32, x: i32, step: i32) {
    let (old, max) = geometry(owner, id);
    let min = minimum(id);
    let value = if step == 0 {
        min + ((x - 20).clamp(0, W - 40) * (max - min) + (W - 40) / 2) / (W - 40)
    } else {
        (old + step).clamp(min, max)
    };
    if value == old {
        return;
    }
    let mut r = zeroed();
    GetWindowRect(owner, &mut r);
    let raw = work(&r);
    state(owner, |s| {
        if id == 8010 || id == 8009 {
            if id == 8010 {
                s.p.size = items::SIZES[value as usize]
            } else {
                s.p.opt.spacing = value;
            }
            s.scroll = s.scroll.min(s.p.max_scroll(s.files.len()));
            s.glide = Default::default();
            s.hot = -1;
        } else if id == 8011 {
            s.p.extra.radial_rings = value as u8
        } else if id == 8008 {
            s.p.extra.chain_padding = value as u8
        } else if id == 8007 {
            s.p.extra.graph_size = value as u16
        } else if id == 8006 {
            s.p.extra.radial_size = launcher::limit_setting(s, &r, id, value) as u16
        } else if id == 8012 {
            s.p.extra.ring_radius = launcher::limit_setting(s, &r, id, value) as u16
        } else if id == 8013 {
            s.p.extra.ring_gap = launcher::limit_setting(s, &r, id, value) as u16
        } else if id == 8004 {
            s.p.extra.radial_gap = value as i16
        } else if id == 8005 {
            s.p.extra.radial_distance = value as i16
        } else if id == 8001 {
            adjust_gap(&mut s.p, raw, value as i16)
        } else {
            s.p.radius = value
        }
    });
    apply(owner);
    InvalidateRect(h, null(), 0);
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *mut Popup;
    if ptr.is_null() {
        return DefWindowProcW(h, msg, w, l);
    }
    let finish = |id: i32| {
        PostMessageW(h, END, id as usize, 0);
    };
    let x = l as i16 as i32;
    let y = (l >> 16) as i16 as i32;
    match msg {
        WM_PAINT => draw(h, &*ptr),
        WM_ERASEBKGND => return 1,
        WM_MOUSEMOVE if slider((*ptr).pressed) => slide(h, (*ptr).owner, (*ptr).pressed, x, 0),
        WM_MOUSEMOVE => {
            let id = (*ptr).menu.hit(x, y);
            if id != (*ptr).hot {
                (*ptr).hot = id;
                InvalidateRect(h, null(), 0);
            }
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
            (*ptr).pressed = (*ptr).menu.hit(x, y);
            if slider((*ptr).pressed) {
                slide(h, (*ptr).owner, (*ptr).pressed, x, 0);
                return 0;
            }
            if x < 0 || x >= W || y < 0 || y >= (*ptr).menu.height {
                finish(0);
            }
        }
        WM_LBUTTONUP | WM_RBUTTONUP => {
            let id = (*ptr).menu.hit(x, y);
            if slider((*ptr).pressed) {
                slide(h, (*ptr).owner, (*ptr).pressed, x, 0);
                (*ptr).pressed = 0;
                return 0;
            }
            if id != 0 && id == (*ptr).pressed {
                finish(id);
            }
            (*ptr).pressed = 0;
        }
        WM_MOUSEWHEEL => {
            let mut pt = POINT { x, y };
            ScreenToClient(h, &mut pt);
            let id = (*ptr).menu.hit(pt.x, pt.y);
            if slider(id) {
                (*ptr).hot = id;
                slide(
                    h,
                    (*ptr).owner,
                    id,
                    0,
                    if (w >> 16) as i16 > 0 { 1 } else { -1 },
                );
            }
        }
        WM_KEYDOWN => {
            let key = w as u16;
            let menu = &(*ptr).menu;
            match key {
                VK_LEFT | VK_RIGHT if slider((*ptr).hot) => slide(
                    h,
                    (*ptr).owner,
                    (*ptr).hot,
                    0,
                    if key == VK_LEFT { -1 } else { 1 },
                ),
                VK_ESCAPE => finish(0),
                VK_RETURN | VK_SPACE if !slider((*ptr).hot) => finish((*ptr).hot),
                VK_F2 => finish(3),
                VK_UP | VK_DOWN | VK_HOME | VK_END => {
                    let start = if matches!(key, VK_HOME | VK_END) {
                        0
                    } else {
                        (*ptr).hot
                    };
                    (*ptr).hot =
                        menu.step(start, if matches!(key, VK_UP | VK_END) { -1 } else { 1 });
                    InvalidateRect(h, null(), 0);
                }
                _ => {}
            }
        }
        WM_CAPTURECHANGED | WM_CANCELMODE | WM_KILLFOCUS | WM_CLOSE => finish(0),
        WM_ACTIVATE if w & 65535 == 0 => finish(0),
        _ => return DefWindowProcW(h, msg, w, l),
    }
    0
}
unsafe fn native(owner: HWND, pt: POINT, m: &Menu) -> i32 {
    let popup = CreatePopupMenu();
    for e in &m.rows {
        let flags = if e.id == 0 {
            MF_SEPARATOR
        } else if e.checked {
            MF_CHECKED
        } else {
            0
        };
        AppendMenuW(popup, flags, e.id as usize, wide(&e.name).as_ptr());
    }
    SetMenuDefaultItem(popup, 13, 0);
    let id = TrackPopupMenu(
        popup,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        pt.x,
        pt.y,
        0,
        owner,
        null(),
    );
    DestroyMenu(popup);
    if slider(id) {
        let (current, max) = geometry(owner, id);
        let min = minimum(id);
        let name = &m.rows.iter().find(|e| e.id == id).unwrap().name;
        let (hint, px) = if id == 8010 {
            (
                "32, 48, 64, 96, 128".to_string(),
                items::SIZES[current as usize],
            )
        } else {
            (format!("{min} to {max}"), current)
        };
        let unit = if id == 8011 { "" } else { " px" };
        if let Some(n) = tools::input(owner, &format!("{name} ({hint}{unit})"), &px.to_string(), &[])
            .and_then(|v| v.trim().parse::<i32>().ok())
        {
            let value = if id == 8010 {
                items::SIZES
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, v)| v.abs_diff(n))
                    .unwrap()
                    .0 as i32
            } else {
                n.clamp(min, max)
            };
            if value != current {
                slide(owner, owner, id, 0, value - current);
            }
        }
        return 0;
    }
    id
}
pub unsafe fn show(owner: HWND, pt: POINT, mut menu: Menu) -> i32 {
    let area = work(&rect(pt.x, pt.y, pt.x + 1, pt.y + 1));
    menu.layout(area.3 - area.1);
    let ht = menu.height;
    let mut reader = 0i32;
    SystemParametersInfoW(SPI_GETSCREENREADER, 0, (&mut reader as *mut i32).cast(), 0);
    if reader != 0 || area.3 - area.1 < ht || area.2 - area.0 < W {
        return native(owner, pt, &menu);
    }
    let x = pt.x.clamp(area.0, area.2 - W);
    let y = pt.y.clamp(area.1, area.3 - ht);
    let class = wide("RustyFencesContextMenu");
    let mut wc: WNDCLASSW = zeroed();
    wc.lpfnWndProc = Some(proc);
    wc.hInstance = GetModuleHandleW(null());
    wc.hCursor = LoadCursorW(nil(), IDC_ARROW);
    wc.lpszClassName = class.as_ptr();
    RegisterClassW(&wc);
    let h = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        class.as_ptr(),
        wide("RustyFences").as_ptr(),
        WS_POPUP,
        x,
        y,
        W,
        ht,
        owner,
        nil(),
        wc.hInstance,
        nil(),
    );
    if h.is_null() {
        return native(owner, pt, &menu);
    }
    let mut popup = Popup {
        owner,
        menu,
        backdrop: background(x, y, ht),
        hot: 0,
        pressed: 0,
    };
    SetWindowLongPtrW(h, GWLP_USERDATA, &mut popup as *mut Popup as isize);
    let r = CreateRoundRectRgn(0, 0, W + 1, ht + 1, 24, 24);
    if SetWindowRgn(h, r, 0) == 0 {
        DeleteObject(r);
    }
    ShowWindow(h, SW_SHOW);
    SetForegroundWindow(h);
    SetFocus(h);
    SetCapture(h);
    UpdateWindow(h);
    let mut msg: MSG = zeroed();
    // A desktop replacement may retain foreground activation, limiting
    // capture to the popup's client area. Also check outside presses.
    let timer = SetTimer(h, 67, 16, None);
    let down = || {
        [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON]
            .iter()
            .any(|&key| GetAsyncKeyState(key as i32) < 0)
    };
    let mut held = down();
    let id = loop {
        if GetCapture() != h {
            break 0;
        }
        let ok = GetMessageW(&mut msg, nil(), 0, 0);
        if ok <= 0 {
            if ok == 0 {
                PostQuitMessage(msg.wParam as i32);
            }
            break 0;
        }
        if msg.hwnd == h && msg.message == WM_TIMER && msg.wParam == 67 {
            let pressed = down();
            if pressed && !held {
                let mut cursor = zeroed();
                GetCursorPos(&mut cursor);
                let mut bounds = zeroed();
                GetWindowRect(h, &mut bounds);
                if PtInRect(&bounds, cursor) == 0 {
                    break 0;
                }
            }
            held = pressed;
            continue;
        }
        if matches!(
            msg.message,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_NCLBUTTONDOWN | WM_NCRBUTTONDOWN
        ) {
            held = true;
            let mut bounds = zeroed();
            GetWindowRect(h, &mut bounds);
            if msg.hwnd != h || PtInRect(&bounds, msg.pt) == 0 {
                break 0;
            }
        }
        if matches!(msg.message, WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP) {
            held = false;
        }
        if msg.hwnd == h && msg.message == END {
            break msg.wParam as i32;
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    };
    if timer != 0 {
        KillTimer(h, timer);
    }
    SetWindowLongPtrW(h, GWLP_USERDATA, 0);
    if GetCapture() == h {
        ReleaseCapture();
    }
    DestroyWindow(h);
    if !popup.backdrop.is_null() {
        DeleteObject(popup.backdrop);
    }
    id
}
