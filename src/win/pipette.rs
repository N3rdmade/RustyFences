use super::*;
const W: i32 = 166;
const H: i32 = 187;
const N: i32 = 29;
const Z: i32 = 5;

unsafe fn sample(lens: HWND, pt: POINT) -> Option<u32> {
    let area = work(&rect(pt.x, pt.y, pt.x + 1, pt.y + 1));
    let x = if pt.x + W + 26 <= area.2 {
        pt.x + 24
    } else {
        pt.x - W - 24
    };
    let y = (pt.y - 68).min(area.3 - H).max(area.1);
    SetWindowPos(
        lens,
        HWND_TOPMOST,
        x,
        y,
        W,
        H,
        SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
    let screen = GetDC(nil());
    if screen.is_null() {
        return None;
    }
    let dc = CreateCompatibleDC(screen);
    let bmp = CreateCompatibleBitmap(screen, W, H);
    let prev = SelectObject(dc, bmp);
    fill(dc, rect(0, 0, W, H), 0x111923);
    SetStretchBltMode(dc, COLORONCOLOR);
    // Copy the small patch first so the selected color and the enlarged center agree.
    let patch = CreateCompatibleDC(screen);
    let bits = CreateCompatibleBitmap(screen, N, N);
    let old = SelectObject(patch, bits);
    fill(patch, rect(0, 0, N, N), 0x29303a);
    let ok = BitBlt(
        patch,
        0,
        0,
        N,
        N,
        screen,
        pt.x - N / 2,
        pt.y - N / 2,
        SRCCOPY | CAPTUREBLT,
    );
    ReleaseDC(nil(), screen);
    let raw = GetPixel(patch, N / 2, N / 2);
    StretchBlt(dc, 10, 8, N * Z, N * Z, patch, 0, 0, N, N, SRCCOPY);
    SelectObject(patch, old);
    DeleteObject(bits);
    DeleteDC(patch);
    let color = (ok != 0 && raw != u32::MAX).then(|| rgb(raw));
    for (d, c) in [(2, 0x000000), (1, 0xffffff)] {
        let x = 10 + (N / 2) * Z;
        let y = 8 + (N / 2) * Z;
        let brush = CreateSolidBrush(rgb(c));
        FrameRect(dc, &rect(x - d, y - d, x + Z + d, y + Z + d), brush);
        DeleteObject(brush);
    }
    fill(dc, rect(10, 161, 30, 181), color.unwrap_or(0));
    label(
        dc,
        &color.map_or("Unavailable".into(), |v| format!("#{v:06X}")),
        rect(35, 153, 117, H),
        0xffffff,
        false,
        true,
    );
    label(dc, "5×", rect(118, 153, 159, H), 0x92d9ff, false, true);
    let dest = GetDC(lens);
    BitBlt(dest, 0, 0, W, H, dc, 0, 0, SRCCOPY);
    ReleaseDC(lens, dest);
    SelectObject(dc, prev);
    DeleteObject(bmp);
    DeleteDC(dc);
    color
}
pub unsafe fn pick(owner: HWND) -> Option<u32> {
    let lens = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
        wide("STATIC").as_ptr(),
        null(),
        WS_POPUP,
        0,
        0,
        W,
        H,
        owner,
        nil(),
        GetModuleHandleW(null()),
        nil(),
    );
    if lens.is_null() {
        return None;
    }
    SetCapture(owner);
    let timer = SetTimer(owner, 61, 32, None);
    let cursor = LoadCursorW(nil(), IDC_CROSS);
    let previous = SetCursor(cursor);
    let mut pt = zeroed();
    let mut selected = None;
    let mut down = false;
    let mut msg: MSG = zeroed();
    let mut update = true;
    while GetCapture() == owner {
        if update && GetCursorPos(&mut pt) != 0 {
            update = false;
            sample(lens, pt);
        }
        SetCursor(cursor);
        let status = GetMessageW(&mut msg, nil(), 0, 0);
        if status <= 0 {
            if status == 0 {
                PostQuitMessage(msg.wParam as i32);
            }
            break;
        }
        match msg.message {
            WM_KEYDOWN if msg.wParam == VK_ESCAPE as usize => {
                selected = None;
                break;
            }
            WM_RBUTTONDOWN | WM_CANCELMODE => {
                selected = None;
                break;
            }
            WM_LBUTTONDOWN => {
                down = true;
                selected = sample(lens, msg.pt);
            }
            WM_LBUTTONUP if down => break,
            WM_KEYDOWN if msg.wParam == VK_RETURN as usize => {
                selected = sample(lens, msg.pt);
                break;
            }
            WM_MOUSEMOVE if timer == 0 => {
                update = true;
            }
            WM_LBUTTONUP | WM_MOUSEMOVE | WM_SETCURSOR => {}
            WM_TIMER if msg.hwnd == owner && msg.wParam == 61 => {
                update = true;
            }
            WM_CLOSE if msg.hwnd == owner => {
                PostMessageW(owner, WM_CLOSE, 0, 0);
                break;
            }
            _ => {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
    if GetCapture() == owner {
        ReleaseCapture();
    } else {
        selected = None;
    }
    if timer != 0 {
        KillTimer(owner, timer);
    }
    SetCursor(previous);
    DestroyWindow(lens);
    selected
}
