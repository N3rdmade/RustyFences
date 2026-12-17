// A real, hit-testable window above the desktop during an external drag.
// The normal panel is per-pixel layered, including entirely transparent areas.
use super::*;
use std::cell::Cell;
thread_local! {
    static CURRENT: Cell<(HWND, HWND)> = const {Cell::new((nil(),nil()))};
}
pub fn over_panel(h: HWND) -> bool {
    CURRENT.with(|v| v.get().1 == h && !h.is_null())
}
pub fn owner(hit: HWND) -> Option<HWND> {
    CURRENT.with(|v| {
        let (proxy, h) = v.get();
        (!proxy.is_null() && hit == proxy).then_some(h)
    })
}
pub unsafe fn clear() {
    let (proxy, dest) = CURRENT.with(|v| v.replace((nil(), nil())));
    if !proxy.is_null() {
        if WINDOWS.with(|v| {
            v.try_borrow().is_ok_and(|w| {
                w.iter().any(|(h, s)| {
                    *h == dest && s.press.is_none() && matches!(s.glide.mode, glide::Mode::Gap(..))
                })
            })
        }) {
            drag::preview(dest, glide::Mode::Home);
        }
        ShowWindow(proxy, SW_HIDE);
        windows_sys::Win32::System::Ole::RevokeDragDrop(proxy);
        DestroyWindow(proxy);
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as isize,
        WM_PAINT => {
            let mut ps = zeroed();
            let dc = BeginPaint(h, &mut ps);
            let mut r = zeroed();
            GetClientRect(h, &mut r);
            // Zero alpha passes pointer hits through to the desktop.
            fill(dc, r, 0);
            EndPaint(h, &ps);
            0
        }
        WM_DROPFILES => {
            if let Some(dest) = owner(h) {
                drops::consume(dest, h, m, w, None)
            } else {
                DragFinish(w as HDROP)
            }
            0
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
pub unsafe fn show(dest: HWND, mut pt: POINT) {
    if !over_panel(dest) {
        clear();
    }
    if dest.is_null() {
        return;
    }
    let mut r = zeroed();
    if GetWindowRect(dest, &mut r) == 0 {
        clear();
        return;
    }
    let mut proxy = CURRENT.with(|v| v.get().0);
    if proxy.is_null() {
        let name = wide("RustyFencesDropSurface");
        let mut wc: WNDCLASSW = zeroed();
        wc.lpszClassName = name.as_ptr();
        wc.lpfnWndProc = Some(proc);
        wc.hInstance = GetModuleHandleW(null());
        RegisterClassW(&wc);
        proxy = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
            name.as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            nil(),
            nil(),
            wc.hInstance,
            nil(),
        );
        if proxy.is_null() {
            return;
        }
        if SetLayeredWindowAttributes(proxy, 0, 1, LWA_ALPHA) == 0 {
            DestroyWindow(proxy);
            return;
        }
        CURRENT.with(|v| v.set((proxy, dest)));
        drops::register_surface(proxy, dest);
    }
    ScreenToClient(dest, &mut pt);
    let (x, y) = stack::coords(dest, pt.x, pt.y);
    if let Some(slot) = state(dest, |s| {
        (!s.p.extra.chain && s.strip.is_none()).then(|| s.p.slot(x, y, s.scroll, s.files.len()))
    }) {
        drag::preview(dest, glide::Mode::Gap(slot, None));
    }
    let mut old = zeroed();
    GetWindowRect(proxy, &mut old);
    if EqualRect(&r, &old) == 0 || IsWindowVisible(proxy) == 0 {
        SetWindowPos(
            proxy,
            HWND_TOPMOST,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            SWP_SHOWWINDOW | SWP_NOACTIVATE,
        );
        InvalidateRect(proxy, null(), 0);
    }
}
