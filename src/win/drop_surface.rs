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
    let (proxy, _) = CURRENT.with(|v| v.replace((nil(), nil())));
    if !proxy.is_null() {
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
            fill(dc, r, 0x69dfff);
            fill(dc, rect(3, 3, r.right - 3, r.bottom - 3), 0x123753);
            let mid = r.bottom / 2;
            let width = (r.right - 6).min(218);
            let x = (r.right - width) / 2;
            fill(dc, rect(x, mid - 17, x + width, mid + 17), 0x001525);
            label(
                dc,
                if width >= 130 { "+  Add to fence" } else { "+" },
                rect(x, mid - 17, x + width, mid + 17),
                0xffffff,
                true,
                true,
            );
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
pub unsafe fn show(dest: HWND) {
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
        if SetLayeredWindowAttributes(proxy, 0, 156, LWA_ALPHA) == 0 {
            DestroyWindow(proxy);
            return;
        }
        CURRENT.with(|v| v.set((proxy, dest)));
        drops::register_surface(proxy, dest);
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
