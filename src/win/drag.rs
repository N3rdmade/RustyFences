use super::*;
use std::path::Path;
use windows_sys::Win32::System::SystemInformation::GetTickCount64 as now;
pub struct Press {
    capture: HWND,
    path: PathBuf,
    origin: POINT,
    index: usize,
    pub moving: bool,
    badge: HWND,
    pub(super) target: HWND,
    slot: usize,
    /// What the item is held over, when rings are arranged by hand.
    pub over: Option<chain::Target>,
    last_scroll: u64,
    /// The program icon the item is held over with Ctrl down: the window and the icon.
    open_on: Option<(HWND, usize)>,
}
pub unsafe fn begin(h: HWND, path: PathBuf, index: usize) {
    let mut origin = zeroed();
    GetCursorPos(&mut origin);
    begin_at(h, h, path, index, origin);
}
pub unsafe fn begin_at(h: HWND, capture: HWND, path: PathBuf, index: usize, origin: POINT) {
    SetForegroundWindow(capture);
    SetFocus(capture);
    SetCapture(capture);
    if GetCapture() != capture {
        return;
    }
    state(h, |s| {
        s.busy = true;
        s.press = Some(Press {
            capture,
            path,
            origin,
            index,
            moving: false,
            badge: nil(),
            target: nil(),
            slot: 0,
            over: None,
            last_scroll: 0,
            open_on: None,
        });
    });
    if capture == h {
        SetTimer(h, 4, 32, None);
    }
}
use crate::glide::Mode;
pub(super) unsafe fn preview(h: HWND, mode: Mode) {
    if h.is_null() || IsWindow(h) == 0 {
        return;
    }
    if state(h, |s| {
        s.glide.update(
            mode,
            s.files.len(),
            if s.strip.is_some() {
                s.files.len().max(1)
            } else {
                s.p.cols() as usize
            },
            now(),
        )
    }) {
        InvalidateRect(h, null(), 0);
        SetTimer(h, 5, 16, None);
    }
}
unsafe fn floating_icon(h: HWND, pt: POINT, n: i32) -> HWND {
    let dc = CreateCompatibleDC(nil());
    let mut info: BITMAPINFO = zeroed();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = n;
    info.bmiHeader.biHeight = -n;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut ptr = nil();
    let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut ptr, nil(), 0);
    if bmp.is_null() {
        DeleteDC(dc);
        return nil();
    }
    let old = SelectObject(dc, bmp);
    let len = (n * n) as usize;
    state(h, |s| {
        let icon = s.press.as_ref().and_then(|d| s.icons.get(&d.path));
        let pixels = icon.and_then(|ic| ic.pixels()).and_then(|p| {
            if p.len() == len {
                return Some(p.to_vec());
            }
            // Icons are kept at their own size; scale one to the size of the chain's icons.
            let side = (p.len() as f64).sqrt() as usize;
            (side * side == p.len() && side > 0)
                .then(|| raster::scale_frame(p, side, side, n as usize, n as usize))
        });
        if let Some(pixels) = pixels {
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), ptr.cast::<u32>(), len);
        } else {
            let mut black = vec![];
            for color in [0, 0xffffff] {
                fill(dc, rect(0, 0, n, n), color);
                if !icon.is_some_and(|ic| ic.draw_legacy(dc, 0, 0, n)) {
                    label(dc, "◇", rect(0, 0, n, n), 0xffffff, true, true);
                }
                GdiFlush();
                let pixels = std::slice::from_raw_parts_mut(ptr.cast::<u32>(), len);
                if color == 0 {
                    black.extend_from_slice(pixels)
                } else {
                    for (i, p) in pixels.iter_mut().enumerate() {
                        *p = over(black[i], *p, 0, 0)
                    }
                }
            }
        }
    });
    let ghost = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_LAYERED,
        wide("STATIC").as_ptr(),
        null(),
        WS_POPUP,
        0,
        0,
        n,
        n,
        nil(),
        nil(),
        GetModuleHandleW(null()),
        nil(),
    );
    let blend = BLENDFUNCTION {
        BlendOp: 0,
        BlendFlags: 0,
        SourceConstantAlpha: 238,
        AlphaFormat: 1,
    };
    let ok = UpdateLayeredWindow(
        ghost,
        nil(),
        &POINT {
            x: pt.x - n / 2,
            y: pt.y - n / 2,
        },
        &SIZE { cx: n, cy: n },
        dc,
        &POINT { x: 0, y: 0 },
        0,
        &blend,
        ULW_ALPHA,
    );
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    if ok == 0 {
        DestroyWindow(ghost);
        return nil();
    }
    ghost
}
unsafe fn target(pt: POINT) -> HWND {
    let hit = WindowFromPoint(pt);
    WINDOWS.with(|v| {
        v.borrow()
            .iter()
            .find(|(k, s)| *k == hit && s.edit.is_null() && s.saved_style.is_none())
            .map_or(nil(), |(k, _)| *k)
    })
}
/// The program under the pointer, if the item being dragged would be opened with it when
/// dropped with Ctrl held: its place in `dest` and its path.
unsafe fn program_under(
    h: HWND,
    dest: HWND,
    pt: POINT,
    dragged: &Path,
    over: Option<chain::Target>,
) -> Option<(PathBuf, usize)> {
    if dest.is_null() || IsWindow(dest) == 0 {
        return None;
    }
    let mut q = pt;
    ScreenToClient(dest, &mut q);
    (q.x, q.y) = stack::coords(dest, q.x, q.y);
    let (path, index) = state(dest, |s| {
        if s.p.extra.kind != 0 {
            return None;
        }
        let index = if s.p.extra.chain {
            match over {
                Some(chain::Target::Item(i)) if dest == h => i,
                _ => return None,
            }
        } else {
            usize::try_from(s.hit(q.x, q.y)).ok()?
        };
        Some((s.files.get(index)?.clone(), index))
    })?;
    (path != dragged && open_with::accepts(&path)).then_some((path, index))
}
/// Lifts the icon an item is held over (and puts the last one down), like pointing at it.
unsafe fn point_at(h: HWND, now_on: Option<(HWND, usize)>) {
    let before = state(h, |s| s.press.as_ref().and_then(|d| d.open_on));
    if before == now_on {
        return;
    }
    if let Some((k, i)) = before.filter(|(k, _)| IsWindow(*k) != 0) {
        state(k, |s| {
            if s.hot == i as i32 {
                s.prev_hot = s.hot;
                s.hot = -1;
                s.hover_start = now();
            }
        });
        SetTimer(k, 3, 16, None);
        InvalidateRect(k, null(), 0);
    }
    if let Some((k, i)) = now_on {
        state(k, |s| {
            s.prev_hot = s.hot;
            s.hot = i as i32;
            s.hover_start = now();
        });
        SetTimer(k, 3, 16, None);
        InvalidateRect(k, null(), 0);
    }
    state(h, |s| {
        if let Some(d) = s.press.as_mut() {
            d.open_on = now_on;
        }
    });
}
pub unsafe fn update(h: HWND) {
    let mut pt = zeroed();
    GetCursorPos(&mut pt);
    update_at(h, pt);
}
pub unsafe fn update_at(h: HWND, pt: POINT) {
    if GetAsyncKeyState(VK_ESCAPE as i32) < 0
        || state(h, |s| {
            s.press.as_ref().is_some_and(|d| d.capture != GetCapture())
        })
    {
        finish(h, false);
        return;
    }
    let Some((origin, active, mut badge, prev, last)) = state(h, |s| {
        s.press
            .as_ref()
            .map(|d| (d.origin, d.moving, d.badge, d.target, d.last_scroll))
    }) else {
        return;
    };
    if !active
        && (pt.x - origin.x).abs() < GetSystemMetrics(SM_CXDRAG).max(5)
        && (pt.y - origin.y).abs() < GetSystemMetrics(SM_CYDRAG).max(5)
    {
        return;
    }
    if state(h, |s| s.p.extra.locked) {
        finish(h, false);
        return;
    }
    let (n, index, path) = state(h, |s| {
        let d = s.press.as_ref().unwrap();
        (
            if s.strip.is_some() {
                // Match the icons in the chain.
                chain::artwork_size(&s.p).max(12)
            } else {
                s.p.size
            },
            d.index,
            d.path.clone(),
        )
    });
    if !active {
        badge = floating_icon(h, pt, n);
        if badge.is_null() {
            finish(h, false);
            return;
        }
    }
    let strip = state(h, |s| s.strip);
    let over = strip.and_then(|v| v.target(pt.x, pt.y));
    let on_strip = match over {
        Some(chain::Target::Item(i)) => Some(i),
        _ => None,
    };
    let by_hand = strip.is_some_and(|v| v.manual);
    let mut dest = if over.is_some() || strip.is_some_and(|r| r.inside_manual(pt.x, pt.y)) {
        h
    } else if WindowFromPoint(pt) == badge {
        // Some shells include click-through windows when hit-testing.
        ShowWindow(badge, SW_HIDE);
        target(pt)
    } else {
        target(pt)
    };
    // A missed DaisyChain drop cancels unless Shift explicitly requests removal.
    if dest.is_null() && strip.is_some_and(|r| r.radius > 0.) && GetAsyncKeyState(VK_SHIFT as i32) >= 0 {
        dest = h;
    }
    if !dest.is_null() && dest != h {
        hover(dest)
    }
    if prev != dest { shelf::end_hover(prev,false); }
    shelf::hover_tab(dest,pt);
    if prev != dest && prev != h {
        preview(prev, Mode::Home)
    }
    // With Ctrl down over a program, the item is not going to be placed: it will be opened
    // with the program. Nothing moves out of the way, and the program lifts to show it.
    let program = if GetAsyncKeyState(VK_CONTROL as i32) < 0 {
        program_under(h, dest, pt, &path, over)
    } else {
        None
    };
    point_at(h, program.as_ref().map(|(_, i)| (dest, *i)));
    let t = now();
    let mut scrolled = false;
    let mut slot = 0;
    if program.is_some() {
        preview(h, Mode::Home);
        if dest != h {
            preview(dest, Mode::Home);
        }
    } else if dest != h {
        // Arranged by hand, the other icons stay where they are while one is carried away.
        preview(h, if by_hand { Mode::Lift(index) } else { Mode::Away(index) })
    }
    if !dest.is_null() && program.is_none() {
        let mut q = pt;
        ScreenToClient(dest, &mut q);
        (q.x, q.y) = stack::coords(dest, q.x, q.y);
        let mode = state(dest, |s| {
            let len = s.files.len();
            let old = if dest == h && s.p.extra.library.is_none() {
                Some(index)
            } else {
                s.files.iter().position(|v| *v == path)
            };
            if t.saturating_sub(last) > 105 && s.roll.height > s.p.grid_top() + 50 && q.y >= s.p.grid_top() {
                let step = if q.y >= s.roll.height - 18 {
                    1
                } else if q.y < s.p.grid_top() + 16 {
                    -1
                } else {
                    0
                };
                let next = (s.scroll + step * 32)
                    .clamp(0, s.p.max_scroll(len + usize::from(old.is_none())));
                scrolled = next != s.scroll;
                s.scroll = next;
            }
            let cell = if dest == h && strip.is_some() {
                on_strip.unwrap_or(index)
            } else if s.p.extra.chain {
                len
            } else {
                s.p.slot(q.x, q.y, s.scroll, len)
            };
            if dest == h && by_hand {
                Mode::Lift(index)
            } else if dest == h && old.is_some() {
                let to = cell.min(len.saturating_sub(1));
                Mode::Hold(old.unwrap(), to)
            } else {
                let gap = cell.min(len.saturating_sub(usize::from(old.is_some())));
                slot = gap + usize::from(old.is_some_and(|k| k < gap));
                Mode::Gap(gap, old)
            }
        });
        preview(dest, mode);
        if scrolled {
            InvalidateRect(dest, null(), 0);
        }
    }
    state(h, |s| {
        if let Some(d) = s.press.as_mut() {
            d.badge = badge;
            d.moving = true;
            d.target = dest;
            d.slot = slot;
            d.over = if by_hand { over } else { None };
            if scrolled {
                d.last_scroll = t
            }
        }
    });
    SetWindowPos(
        badge,
        HWND_TOPMOST,
        pt.x - n / 2,
        pt.y - n / 2,
        0,
        0,
        SWP_NOACTIVATE | SWP_NOSIZE | SWP_SHOWWINDOW,
    );
    SetCursor(LoadCursorW(
        nil(),
        if dest.is_null() {
            IDC_NO
        } else if program.is_some() {
            IDC_HAND
        } else {
            IDC_SIZEALL
        },
    ));
}
pub unsafe fn finish(h: HWND, commit: bool) {
    let Some(d) = state(h, |s| s.press.take()) else {
        return;
    };
    KillTimer(h, 4);
    if GetCapture() == d.capture {
        ReleaseCapture();
    }
    if !d.badge.is_null() {
        DestroyWindow(d.badge);
    }

    state(h, |s| {
        s.busy = false;
        s.hot = -1;
    });
    InvalidateRect(h, null(), 0);
    if let Some((k, i)) = d.open_on.filter(|(k, _)| IsWindow(*k) != 0) {
        state(k, |s| {
            if s.hot == i as i32 {
                s.hot = -1;
            }
        });
        InvalidateRect(k, null(), 0);
    }
    // Dropped on a program with Ctrl held: open the item with it, and change nothing else.
    if commit && d.moving && GetAsyncKeyState(VK_CONTROL as i32) < 0 {
        let mut pt = zeroed();
        GetCursorPos(&mut pt);
        let over = state(h, |s| s.strip).and_then(|r| r.target(pt.x, pt.y));
        if let Some((program, _)) = program_under(h, d.target, pt, &d.path, over) {
            preview(h, Mode::Home);
            if d.target != h {
                preview(d.target, Mode::Home);
            }
            shelf::end_hover(d.target,false);
            open_with::start(h, &program, &[d.path.clone()]);
            return;
        }
    }
    if !commit
        || (d.moving
            && !d.target.is_null()
            && IsWindow(d.target) != 0
            && state(d.target, |s| s.p.extra.kind != 0 || s.p.extra.locked))
        || (d.moving && !d.target.is_null() && IsWindow(d.target) == 0)
    {
        shelf::end_hover(d.target,false);
        if d.moving {
            preview(h, Mode::Home);
            if d.target != h {
                preview(d.target, Mode::Home)
            }
        }
        return;
    }
    if !d.moving {
        let mut pt = zeroed();
        GetCursorPos(&mut pt);
        if target(pt) == h {
            ScreenToClient(h, &mut pt);
            (pt.x, pt.y) = stack::coords(h, pt.x, pt.y);
            if state(h, |s| s.hit(pt.x, pt.y) == d.index as i32) {
                if d.path.is_dir() && state(h, |s| s.p.extra.expand_folders) {
                    launcher::open(h, Some(d.path))
                } else {
                    launch(h, d.path)
                }
            }
        }
        return;
    }
    shelf::end_hover(d.target,true);
    if !d.target.is_null() && state(d.target,|s|s.p.extra.library.is_some()){
        let mut pt=zeroed();GetCursorPos(&mut pt);ScreenToClient(d.target,&mut pt);
        let (x,y)=stack::coords(d.target,pt.x,pt.y);
        state(d.target,|s|shelf::landing(s,x,y));
        if d.target==h{
            state(h,|s|{
                let pos=s.p.slot(x,y,s.scroll,s.files.len());
                shelf::assign(&mut s.p,&d.path,None);
                let mut list=s.files.clone();
                list.retain(|path|*path!=d.path);
                list.insert(pos.min(list.len()),d.path.clone());
                s.p.set_visible_order(list.clone());
                s.files=list;
                s.glide=Default::default();
            });
            InvalidateRect(h,null(),0);
            save();
            return
        }
    }
    if d.target == h {
        state(h, |s| {
            if s.strip.is_some_and(|r| r.manual) {
                // Arranged by hand: only the icon's place changes, never the order or anyone else.
                let seats = &mut s.p.extra.ring_seats;
                match d.over {
                    Some(chain::Target::Item(j)) if j < s.files.len() => {
                        rings::swap(seats, &d.path, &s.files[j])
                    }
                    Some(chain::Target::Seat(ring, angle)) => rings::put(seats, &d.path, ring, angle),
                    _ => {}
                }
            } else {
                s.p.order = s.glide.order(&s.files);
                s.files = s.p.order.clone();
            }
            s.glide.settle();
        });
        save();
        return;
    }
    let (managed, label, art) = state(h, |s| {
        (
            s.p.extra.desktop_pins.contains(&d.path),
            s.p.extra.labels.iter().find(|v| v.0 == d.path).cloned(),
            s.p.extra.art.iter().find(|v| v.0 == d.path).cloned(),
        )
    });
    if d.target != h {
        state(h, |s| {
            if d.target.is_null() {
                s.undo = Some((d.path.clone(), d.index));
            }
            s.p.remove_item(&d.path);
            s.refresh();
        });
    }
    if !d.target.is_null() {
        let group=if state(d.target,|s|s.p.extra.library.is_some()){shelf::guess(&d.path)}else{None};
        state(d.target, |s| {
            shelf::assign(&mut s.p,&d.path,group);
            s.p.place_item(&s.files, &d.path, d.slot);
            if managed {
                if !s.p.pins.contains(&d.path) {
                    s.p.pins.push(d.path.clone());
                }
                if !s.p.extra.desktop_pins.contains(&d.path) {
                    s.p.extra.desktop_pins.push(d.path.clone())
                }
            }
            if let Some((k, v)) = label {
                s.p.set_label(&k, &v)
            }
            if let Some(pair) = art {
                s.p.extra.art.retain(|v| v.0 != d.path);
                s.p.extra.art.push(pair);
            }

            s.refresh();
        });
        InvalidateRect(d.target, null(), 0);
    }
    save()
}
