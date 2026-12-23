#[path = "games.rs"]
pub(super) mod games;
pub(super) use games::collect_steam;
use super::*;
use std::cell::Cell;
pub const CREATE: u32 = WM_APP + 141;
thread_local! {static START:Cell<Option<(i32,i32)>>=const{Cell::new(None)};static END:Cell<(i32,i32)>=const{Cell::new((0,0))};}
unsafe extern "system" fn overlay(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps = zeroed();
            let dc = BeginPaint(h, &mut ps);
            let mut bounds = zeroed();
            GetClientRect(h, &mut bounds);
            fill(dc, bounds, 0x0c1420);
            label(
                dc,
                "Drag to draw your new fence. Icons inside the box go into it     •     Esc to cancel",
                rect(0, 12, bounds.right, 56),
                0xffffff,
                true,
                true,
            );
            if let Some((a, b)) = START.with(Cell::get) {
                let (x, y) = END.with(Cell::get);
                let mut r = rect(a.min(x), b.min(y), a.max(x), b.max(y));
                fill(dc, r, 0x3172ac);
                let brush = CreateSolidBrush(rgb(0xacf4ff));
                FrameRect(dc, &r, brush);
                InflateRect(&mut r, -1, -1);
                FrameRect(dc, &r, brush);
                DeleteObject(brush);
                label(
                    dc,
                    &format!("{} × {}", (x - a).abs().max(255), (y - b).abs().max(164)),
                    r,
                    0xffffff,
                    true,
                    true,
                );
            }
            EndPaint(h, &ps);
        }
        _ => return DefWindowProcW(h, msg, w, l),
    }
    0
}
unsafe fn draw(pt: POINT) -> Option<Box2> {
    let area = work(&rect(pt.x, pt.y, pt.x + 1, pt.y + 1));
    let class = wide("RustyFencesDrawing");
    let mut wc: WNDCLASSW = zeroed();
    wc.lpfnWndProc = Some(overlay);
    wc.hInstance = GetModuleHandleW(null());
    wc.lpszClassName = class.as_ptr();
    wc.hCursor = LoadCursorW(nil(), IDC_CROSS);
    RegisterClassW(&wc);
    START.with(|c| c.set(None));
    let h = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        class.as_ptr(),
        null(),
        WS_POPUP,
        area.0,
        area.1,
        area.2 - area.0,
        area.3 - area.1,
        nil(),
        nil(),
        wc.hInstance,
        nil(),
    );
    if h.is_null() {
        return None;
    }
    SetLayeredWindowAttributes(h, 0, 132, LWA_ALPHA);
    ShowWindow(h, SW_SHOW);
    SetForegroundWindow(h);
    SetFocus(h);
    SetCapture(h);
    let mut msg: MSG = zeroed();
    let result = loop {
        if GetCapture() != h || GetForegroundWindow() != h {
            break None;
        }
        let ok = GetMessageW(&mut msg, nil(), 0, 0);
        if ok <= 0 {
            if ok == 0 {
                PostQuitMessage(msg.wParam as i32)
            }
            break None;
        }
        let x = msg.pt.x.clamp(area.0, area.2) - area.0;
        let y = msg.pt.y.clamp(area.1, area.3) - area.1;
        match msg.message {
            WM_LBUTTONDOWN => {
                START.with(|c| c.set(Some((x, y))));
                END.with(|c| c.set((x, y)));
            }
            WM_MOUSEMOVE => {
                if START.with(Cell::get).is_some() {
                    END.with(|c| c.set((x, y)));
                    InvalidateRect(h, null(), 0);
                }
            }
            WM_LBUTTONUP => {
                if let Some((a, b)) = START.with(Cell::get) {
                    if (x - a).abs() < 8 || (y - b).abs() < 8 {
                        START.with(|c| c.set(None));
                        continue;
                    }
                    break Some(Box2(
                        a.min(x) + area.0,
                        b.min(y) + area.1,
                        a.max(x) + area.0,
                        b.max(y) + area.1,
                    ));
                }
            }
            WM_RBUTTONDOWN | WM_CANCELMODE | WM_CLOSE => break None,
            WM_KEYDOWN if msg.wParam == VK_ESCAPE as usize => break None,
            _ => {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    };
    if GetCapture() == h {
        ReleaseCapture();
    }
    DestroyWindow(h);
    result
}
pub unsafe fn create_at(h: HWND, draw_first: bool) {
    let mut pt = zeroed();
    GetCursorPos(&mut pt);
    let mut bounds = None;
    if draw_first {
        let Some(r) = draw(pt) else { return };
        bounds = Some(r);
    }
    picker(h, pt, bounds);
}
unsafe fn picker(h: HWND, pt: POINT, bounds: Option<Box2>) {
    let draw_first = bounds.is_some();
    // Ask before the menu or the new fence covers the desktop icons.
    let enclosed = bounds.map(|b| desktop_icons::inside(b)).unwrap_or_default();
    let mut menu = flyout::Menu::default();
    menu.add_icon(100, "Rusty•Fence", false, "fence");
    menu.add_icon(103, "Rusty•Gate…", false, "gate");
    menu.add_icon(101, "Rusty•Monitor", false, "monitor");
    menu.add_icon(102, "Rusty•Chain", false, "chain");
    menu.add_icon(106, "Rusty•Steam", false, "steam-menu");
    menu.add_icon(108, "Rusty•Gamepad", false, "games");
    menu.add_icon(107, "Rusty•Loot", false, "gift");
    menu.divider();
    menu.add_icon(109, "Experimental  ›", false, "flask");
    if !draw_first {
        menu.divider();
        menu.add(104, "Draw a fence…", false);
    }
    let choice = match tools::popup(h, menu) {
        109 => {
            let mut experimental = flyout::Menu::default();
            experimental.add_icon(105, "Rusty•Launchers", false, "games");
            tools::popup(h, experimental)
        }
        id => id,
    };
    if choice == 104 {
        create_at(h, true);
        return;
    }
    if !matches!(choice, 105 | 106 | 107 | 108) && !(100..=103).contains(&choice) {
        return;
    }
    let mut p = Panel::default();
    if !h.is_null() {
        state(h, |s| {
            p.copy_style(&s.p);
            p.extra.disable_draw = s.p.extra.disable_draw;
            p.extra.peek = s.p.extra.peek;
            p.opt.delay = s.p.opt.delay;
            p.opt.close = s.p.opt.close;
            p.opt.speed = s.p.opt.speed;
        });
    }
    p.title = "Rusty•Fence".into();
    p.x = pt.x;
    p.y = pt.y;
    if choice == 103 {
        let Some(folder) = choose(h) else { return };
        p.title = folder
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if p.title.is_empty() {
            p.title = "Rusty•Gate".into();
        }
        p.folder = Some(folder);
    } else if matches!(choice, 102 | 105 | 106) {
        p.extra.gaming = choice == 105;
        p.title = if choice == 106 {
            let Some(icon) = games::steam_icon(h) else { return };
            p.extra.trigger = Some(icon);
            p.extra.steam = true;
            p.extra.chain_bar = false;
            p.extra.locked = false;
            "Rusty•Steam"
        } else if choice == 105 {
            "Rusty•Launchers"
        } else {
            "Rusty•Chain"
        }
        .into();
        if p.extra.gaming && !games::choose_games(h, &mut p) {
            return;
        }
        p.extra.chain = true;
        p.size = 64;
        p.extra.acrylic = false;
    } else if choice == 108 {
        p.title = "Rusty•Gamepad".into();
        p.w=472; p.h=525; p.size=96;
        p.rolled=false; p.hover=false;
        p.extra.library=Some(super::shelf::catalog());
    } else if choice == 107 {
        p.extra.kind = crate::loot::KIND;
        p.title = "Rusty•Loot".into();
        // Use the same inherited style as a regular fence.
        p.w = 410; p.h = 802; p.hover = false; p.rolled = false;
    } else if choice > 100 {
        p.extra.kind = (choice - 100) as u8;
        p.title = "Rusty•Monitor".into();
        p.w = 450;
        p.h = 550;
        p.hover = false;
        p.rolled = false;
        if !p.panel.glass {
            p.body_transparency = Some(9);
            p.opt.follow_alpha = false;
        }
    }
    if let Some(Box2(x, y, u, v)) = bounds {
        p.x = x;
        p.y = y;
        p.w = (u - x).max(255);
        p.h = (v - y).max(164);
        p.hover = false;
        p.rolled = false;
    }
    let a = work(&rect(p.x, p.y, p.x + 1, p.y + 1));
    if p.extra.chain {
        if let Some(Box2(x, y, u, v)) = bounds {
            if !p.extra.gaming {
                chain::resize(&mut p, (u - x).min(v - y), (u - x).min(v - y))
            } else if u - x > 288 {
                chain::resize(&mut p, u - x, 0)
            }
        }
        let (n, b) = chain::dimensions(&p);
        if let Some(Box2(x, y, u, v)) = bounds {
            p.x = if a.2 - u < 16 { a.2 - n } else { x };
            p.y = if a.3 - v < 16 { a.3 - b } else { y };
        }
        p.x = p.x.clamp(a.0, (a.2 - n).max(a.0));
        p.y = p.y.clamp(a.1, (a.3 - b).max(a.1));
        if choice == 106 {
            let Some(panel) = create_handle(p) else { return };
            if persist_except(&[]) {
                collect_steam(panel);
            }
        } else {
            create(p);
            save();
        }
        return;
    }
    p.w = p.w.min(a.2 - a.0);
    p.h = p.h.min(a.3 - a.1);
    p.x = p.x.min(a.2 - p.w).max(a.0);
    p.y = p.y.min(a.3 - p.h).max(a.1);
    let inside = POINT {
        x: p.x + p.w / 2,
        y: p.y + HEADER + 24,
    };
    let plain = matches!(choice,100|108) && p.folder.is_none() && p.extra.kind == 0;
    let Some(fence) = create_handle(p) else { return };
    save();
    // The icons the box was drawn around go in as if they had been dropped on the new fence.
    if plain && !enclosed.is_empty() {
        drops::apply_drop(fence, inside, enclosed, None);
    }
}
pub unsafe fn dispatch(draw: bool) {
    dispatch_box(draw, None)
}
pub unsafe fn dispatch_box(draw: bool, bounds: Option<Box2>) {
    let h = WINDOWS.with(|v| {
        let a = v.borrow();
        if a.iter()
            .any(|(_, s)| s.busy || !s.edit.is_null() || s.saved_style.is_some())
        {
            return nil();
        }
        a.first().map_or(nil(), |e| e.0)
    });
    if !h.is_null() {
        tools::reveal();
        state(h, |s| s.busy = true);
        if let Some(r) = bounds {
            picker(h, POINT { x: r.0, y: r.1 }, Some(r))
        } else {
            create_at(h, draw);
        }
        state(h, |s| s.busy = false);
    }
}

