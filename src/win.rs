use super::appearance::*;
use super::*;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
mod desk_items;
mod keep;
mod desktop;
mod desktop_icons;
mod drag;
mod drop_surface;
mod drops;
mod fonts;
mod glass;
mod gallery;
mod icons;
const XBOX_ITEM: &str = r"shell:AppsFolder\Microsoft.GamingApp_8wekyb3d8bbwe!Microsoft.Xbox.App";
mod launcher;
mod net;
mod personal;
mod pipette;
mod preferences;
mod snapshots;
mod shelf;
mod brands;
mod rusty;
mod shell_drop;
mod stack;
mod startup;
mod icon_picker;
mod open_with;
mod thumbs;
mod sync;
mod tools;
mod updates;
mod widgets;
mod loot_widget;
use std::{
    cell::RefCell,
    collections::HashMap,
    ffi::OsStr,
    mem::{size_of, zeroed},
    os::windows::ffi::OsStrExt,
    ptr::{null, null_mut as nil},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    Storage::FileSystem::*,
    System::{Com::*, LibraryLoader::*, Threading::*},
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}
struct State {
    shelf: shelf::Hover,
    strip: Option<chain::Route>,
    armed: bool,
    intent: DockIntent,
    widget: widgets::Widget,
    inactive: Vec<widgets::Widget>,
    tone_start: u64,
    alpha: u8,
    back: HWND,
    back_radius: i32,
    p: Panel,
    roll: Roll,
    scroll: i32,
    hot: i32,
    prev_hot: i32,
    hover_start: u64,
    glide: glide::Glide,
    press: Option<drag::Press>,
    undo: Option<(PathBuf, usize)>,
    files: Vec<PathBuf>,
    ok: bool,
    watch: HANDLE,
    edit: HWND,
    edit_item: Option<PathBuf>,
    icons: HashMap<PathBuf, icons::Icon>,
    cached_size: i32,
    busy: bool,
    saved_style: Option<Panel>,
    wait_leave: bool,
    /// The window is laid out upward right now (title bar in its last rows). It follows from the
    /// room above the title bar, so it can differ from the Open upward setting.
    up_now: bool,
}
impl State {
    fn lift(&self, i: usize) -> i32 {
        if !self.p.opt.hover_pop {
            return 0;
        }
        let ms = unsafe { GetTickCount64() }.saturating_sub(self.hover_start);
        if self.hot == i as i32 {
            arrange::lift(ms, true)
        } else if self.prev_hot == i as i32 {
            arrange::lift(ms, false)
        } else {
            0
        }
    }

    unsafe fn clear(&mut self) {
        self.icons.clear();
        if self.watch != INVALID_HANDLE_VALUE {
            FindCloseChangeNotification(self.watch);
            self.watch = INVALID_HANDLE_VALUE
        }
    }
    unsafe fn refresh(&mut self) {
        self.clear();
        self.glide = Default::default();
        if let Some(f) = &self.p.folder {
            self.watch = FindFirstChangeNotificationW(
                wide(f).as_ptr(),
                0,
                FILE_NOTIFY_CHANGE_FILE_NAME
                    | FILE_NOTIFY_CHANGE_DIR_NAME
                    | FILE_NOTIFY_CHANGE_ATTRIBUTES,
            )
        }
        (self.files, self.ok) = self.p.items();
        self.p.show_group(&mut self.files);
        self.hot = -1;
        self.prev_hot = -1;
        self.scroll = self.scroll.min(self.p.max_scroll(self.files.len()));
    }
    fn hit(&self, x: i32, y: i32) -> i32 {
        let p = &self.p;
        let cw = (p.w - 20) / p.cols();
        if x < 10 || x >= 10 + cw * p.cols() || y < p.grid_top() + 8 || y >= p.h - 8 {
            return -1;
        }
        let n = (y - p.grid_top() - 8 + self.scroll) / p.row() * p.cols() + (x - 10) / cw;
        if n < self.files.len() as i32 {
            n
        } else {
            -1
        }
    }
}
thread_local! {static WINDOWS:RefCell<Vec<(HWND,State)>>=const{RefCell::new(Vec::new())};}
fn state<T>(h: HWND, f: impl FnOnce(&mut State) -> T) -> T {
    WINDOWS.with(|v| f(&mut v.borrow_mut().iter_mut().find(|(k, _)| *k == h).unwrap().1))
}
fn config() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default())
        .join("RustyFences")
        .join("layout.json")
}
unsafe fn alert(h: HWND, s: &str) {
    MessageBoxW(
        h,
        wide(s).as_ptr(),
        wide("RustyFences").as_ptr(),
        MB_ICONWARNING,
    );
}
/// Called when layout.json cannot be parsed. Keeps a copy of the damaged file,
/// then falls back to the newest good backup.
unsafe fn restore_damaged(data: &[u8]) -> Option<Vec<Panel>> {
    let path = config();
    let Some((n, panels)) = features::recover(&path.with_file_name("backups")) else {
        alert(
            nil(),
            "Cannot read layout.json and no usable backup was found. Back it up and rename it to reset the layout.",
        );
        return None;
    };
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let kept = format!("layout-damaged-{stamp}.json");
    if features::write_synced(&path.with_file_name(&kept), data).is_err() {
        alert(
            nil(),
            "Cannot read layout.json or save a copy of it. No changes made.",
        );
        return None;
    }
    alert(
        nil(),
        &format!(
            "layout.json was damaged. Restored backup-{n}. The damaged file was saved as {kept}."
        ),
    );
    Some(panels)
}
unsafe fn save() {
    persist_except(&[]);
}
unsafe fn persist_except(excluded: &[HWND]) -> bool {
    persist(excluded, true)
}
/// The monitors as one name (see `displays`).
unsafe fn display_key() -> String {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        let list = &mut *(data as *mut Vec<(Box2, Box2)>);
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(m, &mut mi) != 0 {
            list.push((bx(mi.rcMonitor), bx(mi.rcWork)));
        }
        1
    }
    let mut list: Vec<(Box2, Box2)> = vec![];
    EnumDisplayMonitors(nil(), null(), Some(each), &mut list as *mut _ as LPARAM);
    displays::key(&list)
}
thread_local! {static LIVE_KEY:RefCell<(u64,String)>=const{RefCell::new((0,String::new()))};}
thread_local! {static SNAPPED:RefCell<String>=const{RefCell::new(String::new())};}
/// `display_key`, looked up at most a few times a second.
unsafe fn live_key() -> String {
    let now = GetTickCount64();
    LIVE_KEY.with(|c| {
        let mut c = c.borrow_mut();
        if c.1.is_empty() || now.wrapping_sub(c.0) > 400 {
            *c = (now, display_key());
        }
        c.1.clone()
    })
}
/// The screen set-up is changing to `key`. The saved layout is still the one from before, so
/// keep it where no later save can push it out (Restore backup shows it as "Before the last
/// screen change").
unsafe fn snapshot_before_change(key: &str) {
    if SNAPPED.with(|s| std::mem::replace(&mut *s.borrow_mut(), key.to_owned())) == key {
        return;
    }
    let path = config();
    if let Ok(old) = fs::read(&path) {
        if features::parse_layout(&old).is_ok_and(|p| !p.is_empty()) {
            let _ = features::snapshot(&path.with_file_name("backups"), SCREEN_SNAPSHOT, &old);
        }
    }
}
const SCREEN_SNAPSHOT: &str = "before-screen-change";
/// Saves the layout. `rotate` also pushes the layout it replaces into the numbered backups.
unsafe fn persist(excluded: &[HWND], rotate: bool) -> bool {
    // Note where each fence that is in its place is on this screen set-up, so the set-up can be
    // returned to later whatever happens to the fences in between.
    let key = display_key();
    if !key.is_empty() {
        let handles = WINDOWS.with(|v| {
            v.borrow()
                .iter()
                .filter(|(k, _)| !excluded.contains(k))
                .map(|(k, _)| *k)
                .collect::<Vec<_>>()
        });
        for k in handles {
            let mut r = zeroed();
            if GetWindowRect(k, &mut r) == 0 {
                continue;
            }
            let area = panel_work(k, &r);
            state(k, |s| {
                if s.p.area == Some(area) {
                    s.p.settle(&key);
                    if let Some(kept) = s.saved_style.as_mut() {
                        kept.home_key = s.p.home_key.clone();
                        kept.homes = s.p.homes.clone();
                    }
                }
            });
        }
    }
    let path = config();
    let tmp = path.with_extension("tmp");
    let mut used = vec![];
    WINDOWS.with(|v| {
        for (k, s) in v.borrow().iter() {
            if !excluded.contains(k) {
                s.saved_style.as_ref().unwrap_or(&s.p).in_use(&mut used);
                s.p.in_use(&mut used);
            }
        }
    });
    let Ok(data) = snapshots::capture(excluded, false) else {
        alert(nil(), "Could not encode the layout. The last save is unchanged.");
        return false;
    };
    let previous = match fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => {
            alert(nil(), "Cannot read your existing layout. It was not overwritten.");
            return false;
        }
    };
    if let Some(old) = previous.filter(|_| rotate) {
        if let Err(_) = features::backup(&path.with_file_name("backups"), &old, &data) {
            alert(nil(), "Backup failed. Layout was not overwritten.");
            return false;
        }
    }
    if fs::create_dir_all(path.parent().unwrap())
        .and_then(|_| features::write_synced(&tmp, &data))
        .and_then(|_| fs::rename(tmp, path))
        .is_err()
    {
        alert(nil(), "Could not save your layout in AppData.");
        return false;
    }
    keep::release(&used);
    desk_items::reconcile(false);
    true
}

fn bx(r: RECT) -> Box2 {
    Box2(r.left, r.top, r.right, r.bottom)
}
unsafe fn work(r: &RECT) -> Box2 {
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(MonitorFromRect(r, MONITOR_DEFAULTTONEAREST), &mut mi) != 0 {
        bx(mi.rcWork)
    } else {
        Box2(
            0,
            0,
            GetSystemMetrics(SM_CXSCREEN),
            GetSystemMetrics(SM_CYSCREEN),
        )
    }
}
unsafe fn panel_work(h: HWND, r: &RECT) -> Box2 {
    let gap = state(h, |s| chain::effective_gap(&s.p));
    motion::inset(work(r), gap)
}
fn adjust_gap(p: &mut Panel, raw: Box2, value: i16) {
    let old = motion::inset(raw, chain::effective_gap(p));
    let (w, b) = if p.extra.chain {
        chain::dimensions(p)
    } else {
        (p.w, p.height(false))
    };
    p.x = gap_anchor(p.x, w, old.0, old.2);
    p.y = gap_anchor(p.y, b, old.1, old.3);
    if p.extra.chain && !p.extra.chain_bar {
        if p.x != old.0 && p.x + w != old.2 {
            if (p.x - raw.0).abs() <= 14 {
                p.x = old.0
            } else if (p.x + w - raw.2).abs() <= 14 {
                p.x = old.2 - w
            }
        }
        if p.y != old.1 && p.y + b != old.3 {
            if (p.y - raw.1).abs() <= 14 {
                p.y = old.1
            } else if (p.y + b - raw.3).abs() <= 14 {
                p.y = old.3 - b
            }
        }
    }
    p.area = Some(old);
    p.extra.edge_gap = value.clamp(-64, 96);
    let a = motion::inset(raw, chain::effective_gap(p));
    update_area(p, a);
    if p.panel.side != 0 {
        let width = if p.extra.chain { HEADER } else { p.w };
        p.x = if p.panel.side < 0 {
            a.0
        } else {
            (a.2 - width).max(a.0)
        };
    }
}
unsafe fn magnet(h: HWND, r: &mut RECT, resize: bool) {
    if !state(h, |s| s.p.opt.snap) || GetAsyncKeyState(VK_SHIFT as i32) < 0 {
        return;
    }
    let handles = WINDOWS.with(|v| v.borrow().iter().map(|(k, _)| *k).collect::<Vec<_>>());
    let mut others = vec![];
    for k in handles {
        let mut q = zeroed();
        if k != h && IsWindowVisible(k) != 0 && GetWindowRect(k, &mut q) != 0 {
            others.push(bx(q))
        }
    }
    let Box2(x, y, u, v) = snap(bx(*r), panel_work(h, r), &others, resize);
    *r = rect(x, y, u, v);
    if !resize {
        let mut pt = zeroed();
        if GetCursorPos(&mut pt) != 0 {
            let raw = work(r);
            let a = panel_work(h, r);
            if pt.x <= raw.0 + 2 {
                pt.x = a.0
            } else if pt.x >= raw.2 - 3 {
                pt.x = a.2 - 1
            }
            if pt.y <= raw.1 + 2 {
                pt.y = a.1
            } else if pt.y >= raw.3 - 3 {
                pt.y = a.3 - 1
            }
            let Box2(l, t, b, c) = state(h, |s| {
                s.intent.track(
                    bx(*r),
                    a,
                    pt.x.clamp(a.0, a.2 - 1),
                    pt.y.clamp(a.1, a.3 - 1),
                )
            });
            *r = rect(l, t, b, c);
        }
    }
}
fn update_area(p: &mut Panel, new: Box2) {
    let old = p.area.unwrap_or(new);
    let r = if p.extra.chain {
        {
            let (w, b) = chain::dimensions(p);
            Box2(p.x, p.y, p.x + w, p.y + b)
        }
    } else {
        Box2(p.x, p.y, p.x + p.w, p.y + p.height(false))
    };
    (p.x, p.y) = follow(r, old, new);
    p.area = Some(new);
}
unsafe fn changed_area(h: HWND) {
    let mut r = zeroed();
    GetWindowRect(h, &mut r);
    let new = panel_work(h, &r);
    let key = live_key();
    // The work area changed, or the fence is from another screen set-up.
    let (stale, new_setup) = state(h, |s| {
        let other = !key.is_empty() && !s.p.home_key.is_empty() && s.p.home_key != key;
        (!s.busy && (s.p.area != Some(new) || other), other)
    });
    if !stale {
        return;
    }
    if new_setup {
        snapshot_before_change(&key);
    }
    let moved = state(h, |s| {
        if s.busy {
            return false;
        }
        let before = (s.p.x, s.p.y, s.p.w, s.p.h, s.p.area);
        // Back on a set-up it has been on: where it was. A new one: fitted to the screen.
        if !key.is_empty() {
            s.p.arrive(&key);
        }
        if s.p.area != Some(new) {
            update_area(&mut s.p, new);
        }
        before != (s.p.x, s.p.y, s.p.w, s.p.h, s.p.area)
    });
    if moved {
        place(h);
        // One fence after another follows the screen: do not push the numbered backups out with
        // layouts that are only half moved.
        persist(&[], false);
    }
}
unsafe fn place(h: HWND) {
    if let Some((x, y, (cw, ch))) = state(h, |s| {
        s.p.extra
            .chain
            .then_some((s.p.x, s.p.y, chain::dimensions(&s.p)))
    }) {
        let a = panel_work(h, &rect(x, y, x + cw, y + ch));
        SetWindowPos(
            h,
            nil(),
            x.clamp(a.0, (a.2 - cw).max(a.0)),
            y.clamp(a.1, (a.3 - ch).max(a.1)),
            cw,
            ch,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        InvalidateRect(h, null(), 0);
        return;
    }

    let (x, y, w) = state(h, |s| (s.p.x, s.p.y, s.p.w));
    let area = panel_work(h, &rect(x, y, x + w, y + HEADER));
    let Box2(x, y, right, bottom) = state(h, |s| {
        s.up_now = s.p.opens_up(area);
        s.p.frame(area, s.roll.height)
    });
    let (w, height) = (right - x, bottom - y);
    SetWindowPos(
        h,
        nil(),
        x,
        top(y, height, area),
        w,
        height,
        SWP_NOZORDER | SWP_NOACTIVATE,
    );
    InvalidateRect(h, null(), 0);
}
unsafe fn apply(h: HWND) {
    place(h);
    tools::sync_back(h);
}
/// Where a fence rests (`Panel::y`) so that its title bar does not move: the title bar stays where
/// it is now and the body opens up from it when the fence is set to and there is room above,
/// down otherwise. `r` is the fence's window now, `up` whether that window is laid out upward.
fn rest_here(p: &Panel, up: bool, rolled: bool, r: RECT, area: Box2) -> i32 {
    if p.panel.side != 0 {
        return r.top;
    }
    let title = if up { r.bottom - HEADER } else { r.top };
    if p.up_allowed() && p.room_above(title, area) {
        (if rolled { title } else { title + HEADER - p.h })
            .clamp(area.1, (area.3 - HEADER).max(area.1))
    } else if rolled {
        // A fence that was slid up to open at the bottom edge rolls back down onto the edge.
        if up { title } else { rest_y(bx(r), area) }
    } else {
        top(title, p.h, area)
    }
}
unsafe fn toggle(h: HWND, auto: bool) {
    let mut r = zeroed();
    GetWindowRect(h, &mut r);
    let area = panel_work(h, &r);
    state(h, |s| {
        let rolled = if auto { !s.p.hover } else { !s.p.rolled };
        s.p.hover = auto && rolled;
        s.wait_leave = s.p.hover;
        s.p.rolled = rolled;
        s.p.y = rest_here(&s.p, s.up_now, rolled, r, area);
        s.roll = Roll::new(s.p.height(false));
    });
}
fn rgb(c: u32) -> u32 {
    c.swap_bytes() >> 8
}
unsafe fn fill(dc: HDC, r: RECT, c: u32) {
    let b = CreateSolidBrush(rgb(c));
    FillRect(dc, &r, b);
    DeleteObject(b);
}
fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
    RECT {
        left,
        top,
        right,
        bottom,
    }
}
unsafe fn draw_title(dc: HDC, text: &str, w: i32, color: u32, center: bool, face: &str) {
    let str16 = wide(text);
    let n = str16.len() as i32 - 1;
    let (l, r) = title_bounds(w);
    let make = |size: i32| {
        CreateFontW(
            -size,
            0,
            0,
            0,
            600,
            0,
            0,
            0,
            1,
            0,
            0,
            4,
            0,
            wide(fonts::name(face)).as_ptr(),
        )
    };
    let size = fit_title(w, |px| {
        let font = make(px);
        let prev = SelectObject(dc, font);
        let mut measured = zeroed();
        GetTextExtentPoint32W(dc, str16.as_ptr(), n, &mut measured);
        SelectObject(dc, prev);
        DeleteObject(font);
        measured.cx
    });
    let font = make(size);
    let prev = SelectObject(dc, font);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, rgb(color));
    DrawTextW(
        dc,
        str16.as_ptr(),
        n,
        &mut rect(l, 0, r, HEADER),
        DT_SINGLELINE
            | DT_VCENTER
            | DT_END_ELLIPSIS
            | DT_NOPREFIX
            | if center { DT_CENTER } else { 0 },
    );
    SelectObject(dc, prev);
    DeleteObject(font);
}
unsafe fn label(dc: HDC, s: &str, r: RECT, c: u32, bold: bool, center: bool) {
    font_label(dc, s, r, c, bold, center, "")
}
unsafe fn font_label(dc: HDC, s: &str, mut r: RECT, c: u32, bold: bool, center: bool, face: &str) {
    let font = CreateFontW(
        if bold { -17 } else { -14 },
        0,
        0,
        0,
        if bold { 600 } else { 400 },
        0,
        0,
        0,
        1,
        0,
        0,
        4,
        0,
        wide(fonts::name(face)).as_ptr(),
    );
    let old = SelectObject(dc, font);
    SetTextColor(dc, rgb(c));
    SetBkMode(dc, TRANSPARENT as i32);
    DrawTextW(
        dc,
        wide(s).as_ptr(),
        -1,
        &mut r,
        DT_SINGLELINE
            | DT_VCENTER
            | DT_END_ELLIPSIS
            | DT_NOPREFIX
            | if center { DT_CENTER } else { 0 },
    );
    SelectObject(dc, old);
    DeleteObject(font);
}
unsafe fn paint(h: HWND) {
    let mut ps = zeroed();
    let out = BeginPaint(h, &mut ps);
    let dc = CreateCompatibleDC(out);
    let mut bounds = zeroed();
    GetClientRect(h, &mut bounds);
    let (physical_w, physical_h) = (bounds.right, bounds.bottom);
    if physical_w <= 0 || physical_h <= 0 {
        DeleteDC(dc);
        EndPaint(h, &ps);
        return;
    }
    let (side, logical_w) = state(h, |s| (s.p.panel.side, s.p.w));
    let (w, b) = if side == 0 {
        (physical_w, physical_h)
    } else {
        (logical_w, physical_h + HEADER)
    };
    bounds = rect(0, 0, w, b);
    // Shell icon handlers can pump messages. Never hold the state borrow across COM calls.
    if b > HEADER {
        let requested = state(h, |s| {
            if s.cached_size != s.p.size {
                s.icons.clear();
                s.cached_size = s.p.size;
            }
            s.p.size
        });
        let pending = state(h, |s| {
            let cols = s.p.cols() as usize;
            let start = (s.scroll / s.p.row() - 1).max(0) as usize * cols;
            let window=(b / s.p.row() + 4) as usize * cols;
            if s.p.extra.library.is_some() && s.icons.len()>window+64 {
                let keep:std::collections::HashSet<_>=s.files.iter().skip(start).take(window).collect();
                s.icons.retain(|path,_|keep.contains(path));
            }
            s.files
                .iter()
                .skip(start)
                .take((b / s.p.row() + 4) as usize * cols)
                .filter(|path| !s.icons.contains_key(*path))
                .cloned()
                .collect::<Vec<_>>()
        });
        for path in pending {
            let art = state(h, |s| {
                s.p.extra
                    .art
                    .iter()
                    .find(|a| a.0 == path)
                    .map(|a| a.1.clone())
            });
            let mut icon = icons::Icon::load(
                art.as_ref().filter(|p| p.is_file()).unwrap_or(&path),
                requested,
            );
            if art.is_some() {
                icon.folder = path.is_dir();
            }
            // A picture of what is in the file, when it has one. Windows' cache answers at once;
            // otherwise the icon stands in until a background thread has the picture.
            if art.is_none() && requested > 0 && !state(h, |s| s.p.extra.no_thumbs) && thumbs::wanted(&path) {
                match thumbs::cached(&path, requested) {
                    Some(picture) => icon = picture,
                    None => thumbs::request(h, path.clone(), requested),
                }
            }
            if IsWindow(h) != 0 {
                state(h, |s| {
                    if s.cached_size == requested {
                        s.icons.insert(path, icon);
                    }
                });
            } else {
                drop(icon);
                DeleteDC(dc);
                EndPaint(h, &ps);
                return;
            }
        }
    }
    if w <= 0 || b <= 0 {
        DeleteDC(dc);
        EndPaint(h, &ps);
        return;
    }
    let mut info: BITMAPINFO = zeroed();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -b;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut ptr = nil();
    let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut ptr, nil(), 0);
    if bmp.is_null() {
        DeleteDC(dc);
        EndPaint(h, &ps);
        return;
    }
    let old = SelectObject(dc, bmp);
    let count = (w * b) as usize;
    let frame = GetTickCount64();
    let mut black = Vec::new();
    for pass in [0, 0xffffff] {
        let saved = SaveDC(dc);
        fill(dc, bounds, pass);
        state(h, |s| {
            let p = &s.p;
            let palette = tools::palette(s, frame);
            let (accent, fg) = (palette.accent, palette.fg);
            if s.edit.is_null() && !loot_widget::custom_header(s, b) {
                if b<=HEADER && p.extra.kind==crate::loot::KIND && p.tab_count()==1 && p.panel.side==0{
                    let mut header=p.clone();
                    header.title=s.widget.loot.compact_title(p);
                    stack::header(dc,&header,palette);
                }else{stack::header(dc, p, palette);}
            }
            if b <= HEADER {
                return;
            }
            let fg = if p.black_body && fg < 0x808080 {
                0xf4f6fb
            } else {
                fg
            };
            let accent = if p.black_body && palette.fg < 0x808080 && !p.opt.accent_title {
                0x9ccaff
            } else {
                accent
            };
            if p.extra.kind != 0 {
                if p.extra.kind == crate::loot::KIND { loot_widget::draw(dc, s, w, b, fg, ptr.cast::<u32>()); } else { widgets::draw(dc, s, b, fg, accent); }
                return;
            }
            if p.extra.library.is_some(){
                shelf::draw(&loot_widget::Canvas{bits:ptr.cast(),w,h:b},dc,p,fg);
                if b<=p.grid_top(){return}
            }
            let middle=(b+p.grid_top()-HEADER)/2;
            if s.files.is_empty() && !matches!(s.glide.mode, glide::Mode::Gap(..)) {
                if p.extra.library.as_ref().is_some_and(|lib|lib.hide_all_tab && lib.selected.is_empty()) {
                    label(dc,"No visible launchers",rect(8,middle-12,w-8,middle+16),fg,true,true);
                    label(dc,"Open settings to restore a launcher",rect(6,middle+18,w-6,middle+44),accent,false,true);
                    return;
                }
                label(
                    dc,
                    if !s.ok {
                        "Folder unavailable"
                    } else if p.folder.is_some() {
                        "This folder is empty"
                    } else {
                        "Drop shortcuts here"
                    },
                    rect(8, middle - 12, w - 8, middle + 16),
                    fg,
                    true,
                    true,
                );
                label(
                    dc,
                    if p.extra.library.is_some(){"Use the cog to manage tabs · Double-click to launch"}else{"Right-click for folder and style options"},
                    rect(6, middle + 18, w - 6, middle + 44),
                    accent,
                    false,
                    true,
                );
            }
            let cw = (w - 20) / p.cols();
            IntersectClipRect(dc, 0, p.grid_top() + 6, w, b - 6);
            for (i, path) in s
                .files
                .iter()
                .enumerate()
                .skip(((s.scroll / p.row() - 1).max(0) * p.cols()) as usize)
                .take(((b / p.row() + 4) * p.cols()) as usize)
            {
                if s.glide.hidden(i) {
                    continue;
                }
                let (cx, cy) = s.glide.at(i, frame, p.cols() as usize);
                let x = 10 + (cx * cw as f32).round() as i32;
                let y = p.grid_top() + 8 + (cy * p.row() as f32).round() as i32 - s.scroll;
                if y >= b || y + p.row() < HEADER {
                    continue;
                }
                let icon = s.icons.get(path);
                if !icon.is_some_and(|ic| {
                    ic.draw_legacy(dc, x + (cw - p.size) / 2, y + 7 - s.lift(i), p.size)
                }) {
                    label(
                        dc,
                        "◇",
                        rect(x, y, x + cw, y + p.size + 10),
                        accent,
                        true,
                        true,
                    )
                }
                if !p.opt.names {
                    continue;
                }
                let name = p.display_label(path, icon.is_some_and(|i| i.folder));
                font_label(
                    dc,
                    &name,
                    rect(x + 4, y + p.size + 10, x + cw - 4, y + p.size + 36),
                    if i as i32 == s.hot { accent } else { fg },
                    false,
                    true,
                    &p.panel.icon_font,
                )
            }
            let max = p.max_scroll(s.files.len());
            if max > 0 {
                let top = p.grid_top() + 8 + (s.scroll as i64 * (b - p.grid_top() - 44).max(0) as i64 / max as i64) as i32;
                fill(dc, rect(w - 6, top, w - 3, top + 28), accent)
            }
            // The resize grip is at the far end of the body: below it, or above it when the
            // fence opens upward.
            if s.up_now {
                fill(dc, rect(w - 17, HEADER + 7, w - 7, HEADER + 9), accent);
            } else {
                fill(dc, rect(w - 17, b - 9, w - 7, b - 7), accent);
            }
        });

        RestoreDC(dc, saved);
        GdiFlush();
        let pixels = std::slice::from_raw_parts_mut(ptr as *mut u32, count);
        if pass == 0 {
            black.extend_from_slice(pixels)
        } else {
            let (bar, bg, head, body, fade) = state(h, |s| {
                let p = &s.p;
                let palette = tools::palette(s, frame);
                (
                    palette.bar,
                    palette.bg,
                    opacity(palette.head),
                    if p.extra.clear_body {
                        0
                    } else {
                        opacity(palette.body)
                    },
                    p.opt.name_transparency,
                )
            });
            let dial = state(h, |s| {
                (s.p.extra.kind == 1 && s.p.extra.graph == 8 && !s.p.extra.clear_body)
                    .then(|| dashboard::dial(&s.p))
            });
            for (i, pix) in pixels.iter_mut().enumerate() {
                *pix = if i < (w * HEADER) as usize {
                    title_layer(black[i], *pix, bar, head, fade)
                } else {
                    if dial.is_some_and(|(cx, cy, r)| {
                        (i as i32 % w - cx).pow(2) + (i as i32 / w - cy).pow(2) < (r - 2).pow(2)
                    }) {
                        over(black[i], *pix, 0x080f16, body.max(222))
                    } else {
                        over(black[i], *pix, bg, body)
                    }
                };
            }
            state(h, |s| {
                for d in &s.p.panel.bars {
                    d.draw(pixels, w, b);
                }
                if s.p.panel.glass {
                    for x in 0..w as usize {
                        pixels[x] = raster::composite(0x56565656, pixels[x]);
                    }
                    for y in 0..(if s.p.extra.clear_body {
                        HEADER.min(b)
                    } else {
                        b
                    }) as usize
                    {
                        for x in [0, w as usize - 1] {
                            let i = y * w as usize + x;
                            pixels[i] = raster::composite(0x22222222, pixels[i]);
                        }
                    }
                }
            });
            // Place the cached icon once, preserving the source alpha directly.
            if b > HEADER {
                state(h, |s| {
                    let p = &s.p;
                    if p.extra.kind == 1 && p.extra.graph >= 5 {
                        let c = tools::palette(s, frame);
                        if p.extra.graph == 8 {
                            let (x, y, r) = dashboard::dial(p);
                            raster::gauge(pixels, w, x, y, r, 100., 0x229865);
                        }
                        for (i, r, x, y, radius) in widgets::rings(s) {
                            let color = if p.extra.graph >= 6 {
                                widgets::tile_color(
                                    i,
                                    if p.extra.graph == 8 && !p.extra.clear_body {
                                        0xffffff
                                    } else {
                                        c.fg
                                    },
                                )
                            } else {
                                c.accent
                            };
                            if y - radius >= b {
                                break;
                            }
                            raster::gauge(
                                pixels,
                                w,
                                x,
                                y,
                                radius,
                                r["value"].as_f64().unwrap_or(0.) as f32,
                                color,
                            );
                        }
                        return;
                    }
                    // A layered window passes fully transparent pixels to the desktop.
                    // Keep the insertion gap hittable while the preview moves icons away.
                    if p.extra.kind == 0
                        && (drops::active() || s.press.as_ref().is_some_and(|d| d.moving))
                    {
                        for pixel in &mut pixels[(HEADER * w) as usize..] {
                            if *pixel == 0 {
                                *pixel = 0x01000000;
                            }
                        }
                    }
                    let cw = (w - 20) / p.cols();
                    for (i, path) in s
                        .files
                        .iter()
                        .enumerate()
                        .skip(((s.scroll / p.row() - 1).max(0) * p.cols()) as usize)
                        .take(((b / p.row() + 4) * p.cols()) as usize)
                    {
                        if s.glide.hidden(i) {
                            continue;
                        }
                        let (cx, cy) = s.glide.at(i, frame, p.cols() as usize);
                        let y = p.grid_top() + 15 + (cy * p.row() as f32).round() as i32 - s.scroll;
                        if y >= b || y + p.row() < HEADER {
                            continue;
                        }
                        let x = 10 + (cx * cw as f32).round() as i32 + (cw - p.size) / 2;
                        // Accept grabs anywhere inside the icon square, including logo cutouts.
                        for row in y.max(p.grid_top())..(y + p.size).min(b) {
                            let line = &mut pixels[(row * w) as usize..((row + 1) * w) as usize];
                            for pixel in
                                &mut line[x.clamp(0, w) as usize..(x + p.size).clamp(0, w) as usize]
                            {
                                if *pixel == 0 {
                                    *pixel = 0x01000000;
                                }
                            }
                        }
                        if let Some(icon) = s.icons.get(path) {
                            icon.blend_below(pixels, w, x, y - s.lift(i), p.size, p.grid_top());
                            if p.extra.library.is_some(){
                                shelf::badge(pixels.as_mut_ptr(),w,b,p,path,x,y-s.lift(i));
                            }
                        }
                    }
                });
            }
        }
    }
    // A fence that opens upward is laid out like any other, title bar on top. The title bar's
    // rows then go to the bottom of the window and the body's rows move up.
    if side == 0 && b > HEADER && state(h, |s| s.up_now) {
        std::slice::from_raw_parts_mut(ptr.cast::<u32>(), count).rotate_left((HEADER * w) as usize);
    }
    let size = SIZE {
        cx: physical_w,
        cy: physical_h,
    };
    let origin = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION {
        BlendOp: 0,
        BlendFlags: 0,
        SourceConstantAlpha: state(h, |s| s.alpha),
        AlphaFormat: 1,
    };
    let logo = state(h, |s| {
        s.p.extra.chain && s.p.extra.gaming && s.p.extra.chain_bar
    });
    let radius = state(h, |s| s.p.radius);
    if logo && side == 0 {
        launcher::badge(std::slice::from_raw_parts_mut(ptr.cast(), count), w);
    }
    if side != 0 {
        let (dest, bmp, prev) = stack::side_image(
            dc,
            std::slice::from_raw_parts(ptr.cast::<u32>(), count),
            w,
            physical_w,
            physical_h,
            side,
            logo,
            radius,
        );
        if !dest.is_null() {
            UpdateLayeredWindow(h, nil(), null(), &size, dest, &origin, 0, &blend, ULW_ALPHA);
            SelectObject(dest, prev);
            DeleteObject(bmp);
            DeleteDC(dest);
        }
    } else {
        raster::corners(
            std::slice::from_raw_parts_mut(ptr.cast(), count),
            w,
            b,
            radius,
        );
        UpdateLayeredWindow(h, nil(), null(), &size, dc, &origin, 0, &blend, ULW_ALPHA);
    }
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    EndPaint(h, &ps);
}
unsafe fn choose(h: HWND) -> Option<PathBuf> {
    choose_folder(h, "Choose a live folder for this fence")
}
unsafe fn choose_folder(h: HWND, prompt: &str) -> Option<PathBuf> {
    rusty::pick(h, prompt, "")
}
unsafe fn edit(h: HWND) {
    edit_name(h, None)
}
unsafe fn edit_name(h: HWND, item: Option<PathBuf>) {
    end_edit(h, true);
    let p = state(h, |s| s.p.clone());
    let mut area = zeroed();
    GetWindowRect(h, &mut area);
    let mut name = p.title.clone();
    let mut width = p.w - 34;
    if let Some(path) = &item {
        name = p.display_label(path, path.is_dir());
        let mut pt = zeroed();
        GetCursorPos(&mut pt);
        let a = work(&rect(pt.x, pt.y, pt.x + 1, pt.y + 1));
        width = 282;
        area.left = (pt.x - 130).clamp(a.0, (a.2 - width).max(a.0)) - 20;
        area.top = pt.y.clamp(a.1, (a.3 - 32).max(a.1)) - 8;
    }
    let e = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        wide("EDIT").as_ptr(),
        wide(&name).as_ptr(),
        WS_POPUP | WS_VISIBLE | WS_BORDER | ES_AUTOHSCROLL as u32,
        area.left + 20,
        area.top + 8,
        width,
        28,
        h,
        nil(),
        GetModuleHandleW(null()),
        nil(),
    );
    if e.is_null() {
        return;
    }
    state(h, |s| {
        s.edit = e;
        s.edit_item = item;
    });
    SetForegroundWindow(e);
    SetFocus(e);
    SendMessageW(e, 0xb1, 0, -1);
}
unsafe fn end_edit(h: HWND, commit: bool) {
    let e = state(h, |s| std::mem::replace(&mut s.edit, nil()));
    if e.is_null() {
        return;
    }
    let item = state(h, |s| s.edit_item.take());
    if commit {
        let mut buf = [0; 128];
        let n = GetWindowTextW(e, buf.as_mut_ptr(), 128);
        state(h, |s| {
            let name = String::from_utf16_lossy(&buf[..n as usize]);
            if let Some(path) = item {
                s.p.set_label(&path, &name);
                if s.p.extra.chain {
                    s.p.extra.chain_names = true
                } else {
                    s.p.opt.names = true
                }
            } else {
                s.p.rename(&name)
            }
        });
        save()
    }
    DestroyWindow(e);
    InvalidateRect(h, null(), 0);
}
unsafe fn launch(h: HWND, path: PathBuf) {
    if path.starts_with(config().with_file_name("Emulators")) {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let system = state(h, |s| {
            s.p.extra
                .systems
                .iter()
                .find(|v| v.0 == name)
                .map(|v| v.1.clone())
        });
        if let Some(target) = system {
            if target.is_dir() {
                rusty::folder(h, &target);
                return;
            }
            if !features::linked(&target) {
                preferences::show_missing(h, &name);
                return;
            }
        }
    }
    if path.is_dir() {
        rusty::folder(h, &path);
        return;
    }
    if let Some(folder) = rusty::shortcut_dir(&path) {
        rusty::folder(h, &folder);
        return;
    }
    // Ask the Shell to handle the original item, including a link's arguments,
    // custom working directory and any registered URL protocol.
    let file = wide(&path);
    let dir = items::working_dir(&path).map(wide);
    let mut request: SHELLEXECUTEINFOW = zeroed();
    request.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    request.fMask = SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
    request.hwnd = h;
    request.lpFile = file.as_ptr();
    request.lpDirectory = dir.as_ref().map_or(null(), |v| v.as_ptr());
    request.nShow = SW_SHOWNORMAL;
    if ShellExecuteExW(&mut request) != 0 {
        return;
    }
    let code = GetLastError();
    if code == ERROR_CANCELLED {
        return;
    }
    let detail = if code != 0 {
        std::io::Error::from_raw_os_error(code as i32).to_string()
    } else {
        format!("Shell error {}", request.hInstApp as usize)
    };
    let pin = state(h, |s| s.p.pins.contains(&path));
    let hint = match code {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND if pin => {
            "Right-click the item and use Relink pin to select a working shortcut or app."
        }
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => {
            "Check the original file or its shortcut target, then refresh the fence."
        }
        ERROR_NO_ASSOCIATION => "Check the Windows default app for this file or link type.",
        ERROR_ACCESS_DENIED => {
            "Windows denied access. Check whether you can open this same item outside RustyFences."
        }
        _ => "Try opening this exact item outside RustyFences to compare.",
    };
    alert(
        h,
        &format!(
            "Could not open {}\n\n{}\n\n{}",
            path.display(),
            detail,
            hint
        ),
    );
}
unsafe fn relink(h: HWND, old: PathBuf) {
    let Some(path) = rusty::pick(h, "Relink pin", "*.*") else {
        return;
    };
    if path == old {
        return;
    }
    if state(h, |s| s.p.pins.contains(&path)) {
        alert(h, "That item is already pinned.");
        return;
    }
    state(h, |s| {
        if let Some(i) = s.p.pins.iter().position(|p| *p == old) {
            for k in &mut s.p.order {
                if *k == old {
                    *k = path.clone()
                }
            }
            for (k, _) in &mut s.p.extra.labels {
                if *k == old {
                    *k = path.clone()
                }
            }
            for (k, _) in &mut s.p.extra.art {
                if *k == old {
                    *k = path.clone()
                }
            }
            if s.p.extra.trigger.as_ref() == Some(&old) {
                s.p.extra.trigger = Some(path.clone())
            }
            s.p.extra.desktop_pins.retain(|k| *k != old);
            if let Some(lib)=&mut s.p.extra.library{
                for (k,_) in &mut lib.groups {if *k==old{*k=path.clone();}}
            }
            s.p.pins[i] = path;
            s.refresh();
        }
    });
}
unsafe fn menu(h: HWND, index: i32, _y: i32) {
    let file = state(h, |s| s.files.get(index as usize).cloned());
    menu_for(h, index, file)
}
unsafe fn menu_for(h: HWND, index: i32, file: Option<PathBuf>) {
    let p = state(h, |s| {
        s.busy = true;
        s.p.clone()
    });
    let m = if let Some(path) = &file {
        let mut m = flyout::Menu::default();
        m.add(10, "Open", false);
        m.add(71, "Rename label…", false);
        m.add(25, "Change icon…", false);
        if p.extra.labels.iter().any(|a| &a.0 == path) {
            m.add(72, "Restore name", false);
        }
        if p.extra.art.iter().any(|a| &a.0 == path) {
            m.add(26, "Restore icon", false);
        }
        m.divider();
        if p.pins.contains(path) {
            m.add(17, "Relink pin…", false);
            if desk_items::shared(path) && features::shortcut_file(path) {
                m.add(85, "Manage shared shortcuts…", false);
            } else if desk_items::belongs(path) {
                if !stash::stored(path, &keep::store()) {
                    m.add(74, "Hide on desktop", p.extra.desktop_pins.contains(path));
                }
            }
            m.divider();
            m.add(11, "Unpin", false);
        } else if path.parent() == p.folder.as_deref() {
            m.add(60, "Hide from fence", false);
        }
        m
    } else {
        flyout::panel_menu(
            &p,
            state(h, |s| s.undo.is_some()),
            WINDOWS.with(|v| v.borrow().len() > 1),
        )
    };
    let mut pt = zeroed();
    GetCursorPos(&mut pt);
    SetForegroundWindow(h);
    let id = match glass::show(h, pt, m) {
        key @ (65 | 75 | 78 | 57) => tools::popup(h, flyout::options(&p, key)),
        66 => {
            let mut m = flyout::Menu::default();
            m.add(
                56,
                if p.extra.chain_bar {
                    "Use folder icon"
                } else {
                    "Use collapsed bar"
                },
                false,
            );
            m.add(58, "Link folder…", false);
            m.divider();
            m.add(59, "Game Launchers artwork", p.extra.gaming);
            m.add(55, "Choose custom icon…", false);
            if !p.extra.chain_bar {
                m.add(70, "Reset size and edge gap", false);
            }
            tools::popup(h, m)
        }
        k => k,
    };
    match id {
        8001 | 8002 => preferences::show_page(h, if id == 8001 { 7 } else { 1 }),
        906 => desktop::collect_steam(h),
        84 => drops::pick(h),
        85 => preferences::shared_shortcuts(h),
        8003 => state(h, |s| s.p.extra.locked = !p.extra.locked),
        80..=83 => {
            let mut r = zeroed();
            GetWindowRect(h, &mut r);
            let a = panel_work(h, &r);
            state(h, |s| s.p.orient((id - 80) as usize, a));
        }
        67..=69 => state(h, |s| {
            s.p.extra.chain_names = id != 67;
            if id != 67 {
                s.p.extra.names_above = id == 68
            }
        }),
        70 => {
            let mut r = zeroed();
            GetWindowRect(h, &mut r);
            let a = work(&r);
            state(h, |s| chain::reset_icon(&mut s.p, a))
        }
        63 => state(h, |s| s.p.extra.daisy = !p.extra.daisy),
        88 => {
            // Start from the arrangement on screen so nothing moves.
            if !p.extra.ring_manual && p.extra.ring_seats.is_empty() {
                launcher::adopt_layout(h);
            }
            state(h, |s| s.p.extra.ring_manual = !p.extra.ring_manual)
        }
        64 => state(h, |s| {
            s.p.extra.clear_body = !p.extra.clear_body;
            if !s.p.extra.clear_body && s.p.body_transparency == Some(100) {
                s.p.body_transparency = Some(20)
            }
        }),
        53 | 54 => stack::handle(h, id),
        55 => {
            if let Some(a) = tools::choose_art(h) {
                state(h, |s| {
                    s.p.extra.gaming = false;
                    s.p.extra.trigger = Some(a)
                });
            }
        }
        58 => {
            if let Some(dir) = choose(h) {
                state(h, |s| {
                    s.p.folder = Some(dir);
                    s.refresh()
                })
            }
        }
        56 => state(h, |s| {
            let bar = !s.p.extra.chain_bar;
            chain::switch(&mut s.p, bar)
        }),
        59 => state(h, |s| s.p.extra.gaming = !s.p.extra.gaming),
        100..=108 => state(h, |s| {
            if s.p.extra.graph != (id - 100) as u8 {
                s.p.extra.graph = (id - 100) as u8;
                s.p.extra.graph_size = 0;
                s.widget.offset = 0;
            }
        }),
        21 | 22 | 24 | 25 | 26 => tools::command(h, id, file),
        1 => toggle(h, false),
        92 => state(h, |s| s.p.hide_extensions = !s.p.hide_extensions),
        91 => {
            // Pictures come or go for every file in the fence: load the icons again.
            state(h, |s| {
                s.p.extra.no_thumbs = !s.p.extra.no_thumbs;
                s.cached_size = 0;
            });
            InvalidateRect(h, null(), 0);
            save();
        }
        89 => {
            // The title bar stays where it is; only the side the body opens on changes.
            let mut r = zeroed();
            GetWindowRect(h, &mut r);
            let area = panel_work(h, &r);
            state(h, |s| {
                let up = s.up_now;
                s.p.panel.up = !s.p.panel.up;
                s.p.y = rest_here(&s.p, up, s.p.rolled, r, area);
            });
            apply(h);
            save();
        }
        3 => edit(h),
        13 => preferences::show(h),
        5 => launch(h, p.folder.unwrap()),

        9 => {
            if MessageBoxW(
                h,
                wide("Remove this panel and its pins? Desktop shortcuts it holds return to your desktop. Other files stay in place.").as_ptr(),
                wide("RustyFences").as_ptr(),
                MB_YESNO | MB_DEFBUTTON2,
            ) == IDYES
            {
                DestroyWindow(h);
                save();
                return;
            }
        }
        71 => edit_name(h, file),
        72 => state(h, |s| s.p.set_label(&file.unwrap(), "")),
        74 => {
            let k = file.unwrap();
            if state(h, |s| s.p.extra.desktop_pins.contains(&k)) {
                state(h, |s| s.p.extra.desktop_pins.retain(|p| p != &k));
            } else if desk_items::approve(h, &k) {
                state(h, |s| s.p.extra.desktop_pins.push(k));
            }
        }
        17 => relink(h, file.unwrap()),
        10 => launch(h, file.unwrap()),

        12 => PostQuitMessage(0),
        _ => state(h, |s| match id {
            19 => {
                if let Some((path, i)) = s.undo.take() {
                    let back = desk_items::folder()
                        .is_some_and(|d| stash::reclaim(&path, &keep::store(), &d));
                    if !back {
                        return;
                    }
                    s.p.place_item(&s.files, &path, i);
                    s.refresh()
                }
            }
            20 => {
                s.p.hidden.clear();
                s.refresh()
            }
            7 => {
                s.widget.next = 0;
                s.refresh()
            }
            60 => {
                if let Some(path) = file {
                    s.p.remove_item(&path);
                    s.undo = Some((path, index as usize));
                    s.refresh();
                }
            }
            11 => {
                if let Some(i) = s.p.pins.iter().position(|v| Some(v) == file.as_ref()) {
                    let removed = s.p.pins.remove(i);
                    s.p.order.retain(|k| *k != removed);
                    s.undo = Some((removed, index as usize));
                    s.refresh()
                }
            }
            _ => {}
        }),
    }
    state(h, |s| s.busy = false);
    apply(h);
    save();
}
// Look for RustyFiles' desktop surface. Leave the shell and its icons untouched.
unsafe fn anchor(h: HWND) {
    let key = wide("rustyfiles.DesktopCover");
    let mut win = GetTopWindow(nil());
    let mut above = nil();
    for _ in 0..4096 {
        if win.is_null() {
            break;
        }
        if win == h {
            above = h
        } else if !GetPropW(win, key.as_ptr()).is_null() && IsWindowVisible(win) != 0 {
            if above != h
                && (above.is_null()
                    || (GetWindowLongW(above, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST) == 0)
            {
                SetWindowPos(
                    h,
                    above,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                );
            }
            return;
        } else if !WINDOWS.with(|v| v.borrow().iter().any(|(k, s)| *k == win || s.back == win)) {
            above = win
        }
        win = GetWindow(win, GW_HWNDNEXT);
    }
}

unsafe fn hover(h: HWND) {
    if state(h, |s| s.p.extra.chain || s.busy) {
        return;
    }
    let mut pt = zeroed();
    GetCursorPos(&mut pt);
    let inside = drop_surface::over_panel(h)
        || WindowFromPoint(pt) == h
        || (state(h, |s| s.p.extra.clear_body && s.roll.height > HEADER) && {
            let mut r = zeroed();
            GetWindowRect(h, &mut r);
            PtInRect(&r, pt) != 0
        });
    let now = windows_sys::Win32::System::SystemInformation::GetTickCount64();
    let (changed, active, opened) = state(h, |s| {
        if !inside {
            s.wait_leave = false;
        }
        if !s.p.hover || s.wait_leave {
            return (false, false, false);
        }
        let height = s.roll.height;
        let was = s.roll.open;
        let active = s.roll.timed(
            now,
            inside,
            s.p.h,
            s.busy || !s.edit.is_null(),
            [s.p.opt.delay, s.p.opt.close, s.p.opt.speed],
        );
        (height != s.roll.height, active, !was && s.roll.open)
    });
    if opened {
        // Lift above adjacent fences only, without activating the panel.
        let mut first = h;
        loop {
            let prev = GetWindow(first, GW_HWNDPREV);
            if prev.is_null() || !WINDOWS.with(|v| v.borrow().iter().any(|(k, _)| *k == prev)) {
                break;
            }
            first = prev;
        }
        if first != h {
            let above = GetWindow(first, GW_HWNDPREV);
            SetWindowPos(
                h,
                above,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
    if changed {
        place(h)
    }
    if active {
        SetTimer(h, 2, 16, None);
    } else {
        KillTimer(h, 2);
    }
}
unsafe fn tick(h: HWND) {
    if state(h, |s| !s.busy && s.widget.tick(&s.p)) {
        InvalidateRect(h, null(), 0);
    }
    tools::effects(h);
    if state(h, |s| s.p.opt.source != 0) {
        sync::poll(false)
    }
    let mut pt = zeroed();
    GetCursorPos(&mut pt);
    let inside = drop_surface::over_panel(h) || WindowFromPoint(pt) == h;
    loot_widget::carousel(h,inside);
    let busy = state(h, |s| {
        if s.busy || !s.edit.is_null() {
            return true;
        }
        if !inside && s.hot != -1 {
            s.prev_hot = s.hot;
            s.hot = -1;
            s.hover_start = GetTickCount64();
            SetTimer(h, 3, 16, None);
            InvalidateRect(h, null(), 0);
        }
        if s.watch != INVALID_HANDLE_VALUE && WaitForSingleObject(s.watch, 0) == WAIT_OBJECT_0 {
            s.refresh();
            InvalidateRect(h, null(), 0);
        }
        false
    });
    if !busy {
        changed_area(h)
    }
    hover(h);
    if !inside && !busy {
        anchor(h)
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    if !WINDOWS.with(|v| {
        v.try_borrow()
            .is_ok_and(|list| list.iter().any(|(k, _)| *k == h))
    }) {
        return DefWindowProcW(h, m, w, l);
    }
    if m == WM_TIMER && w == 41 {
        KillTimer(h, 41);
        let mut pt = zeroed();
        GetCursorPos(&mut pt);
        if state(h, |s| {
            s.armed = false;
            s.p.extra.chain && !s.busy && s.edit.is_null() && !s.files.is_empty()
        }) && WindowFromPoint(pt) == h
            && GetAsyncKeyState(VK_LBUTTON as i32) >= 0
            && GetAsyncKeyState(VK_RBUTTON as i32) >= 0
        {
            launcher::open(h, None)
        }
        return 0;
    }
    if state(h, |s| s.p.extra.chain) {
        match m {
            WM_PAINT => {
                if state(h, |s| s.p.extra.chain_bar) {
                    paint(h)
                } else {
                    launcher::paint(h);
                }
                return 0;
            }
            WM_NCHITTEST => {
                let mut pt = POINT {
                    x: l as i16 as i32,
                    y: (l >> 16) as i16 as i32,
                };
                ScreenToClient(h, &mut pt);
                let mut r = zeroed();
                GetClientRect(h, &mut r);
                let (locked, bar, side) = state(h, |s| {
                    (s.p.extra.locked, s.p.extra.chain_bar, s.p.panel.side)
                });
                let grip = (r.right / 4).clamp(14, 24);
                let hit = if locked {
                    HTCLIENT
                } else if !bar && pt.x >= r.right - grip && pt.y >= r.bottom - grip {
                    HTBOTTOMRIGHT
                } else if bar && side == 0 && pt.x < 8 {
                    HTLEFT
                } else if bar && side == 0 && pt.x >= r.right - 8 {
                    HTRIGHT
                } else if bar && side != 0 && pt.y >= r.bottom - 8 {
                    HTBOTTOM
                } else {
                    HTCLIENT
                };
                return hit as isize;
            }
            // Do not open the flyout while the pointer is on a resize grip.
            WM_NCMOUSEMOVE | WM_ENTERSIZEMOVE if state(h, |s| s.armed) => {
                KillTimer(h, 41);
                state(h, |s| s.armed = false);
            }
            WM_SIZING => {
                let r = &mut *(l as *mut RECT);
                if state(h, |s| !s.p.extra.chain_bar) {
                    let n = (r.right - r.left)
                        .max(r.bottom - r.top)
                        .clamp(chain::ICON_MIN, chain::ICON_MAX);
                    r.right = r.left + n;
                    r.bottom = r.top + chain::height(n, state(h, |s| s.p.extra.gaming));
                }
                return 1;
            }
            WM_GETMINMAXINFO => {
                let m = &mut *(l as *mut MINMAXINFO);
                let (bar, side, x, y) = state(h, |s| {
                    let (x, y) = chain::dimensions(&s.p);
                    (s.p.extra.chain_bar, s.p.panel.side, x, y)
                });
                let (min, max) = if !bar {
                    let game = state(h, |s| s.p.extra.gaming);
                    let n = |v| POINT {
                        x: v,
                        y: chain::height(v, game),
                    };
                    (n(chain::ICON_MIN), n(chain::ICON_MAX))
                } else if side == 0 {
                    (POINT { x: 255, y }, POINT { x: 6000, y })
                } else {
                    (POINT { x, y: 120 }, POINT { x, y: 3956 })
                };
                m.ptMinTrackSize = min;
                m.ptMaxTrackSize = max;
                return 0;
            }
            WM_EXITSIZEMOVE => {
                let mut r = zeroed();
                GetWindowRect(h, &mut r);
                let a = panel_work(h, &r);
                state(h, |s| {
                    s.busy = false;
                    s.p.x = r.left;
                    s.p.y = r.top;
                    let (w, b) = (r.right - r.left, r.bottom - r.top);
                    if (w, b) != chain::dimensions(&s.p) {
                        chain::resize(&mut s.p, w, b);
                        let side = s.p.panel.side;
                        chain::dock(&mut s.p, a, side);
                        return;
                    }
                    let side = if s.p.panel.keep_horizontal {
                        s.p.panel.side
                    } else if s.p.opt.snap && GetAsyncKeyState(VK_SHIFT as i32) >= 0 {
                        s.intent.resolve(bx(r), a)
                    } else {
                        0
                    };
                    chain::dock(&mut s.p, a, side)
                });
                apply(h);
                save();
                return 0;
            }
            WM_LBUTTONDOWN => {
                if state(h, |s| !s.busy) {
                    let mut pt = zeroed();
                    GetCursorPos(&mut pt);
                    if DragDetect(h, pt) != 0 {
                        if !state(h, |s| s.p.extra.locked) {
                            ReleaseCapture();
                            SendMessageW(
                                h,
                                WM_NCLBUTTONDOWN,
                                HTCAPTION as usize,
                                GetMessagePos() as isize,
                            );
                        }
                    } else {
                        launcher::open(h, None);
                    }
                }
                return 0;
            }
            WM_RBUTTONUP => {
                menu(h, -1, 0);
                return 0;
            }
            WM_MOUSEMOVE => {
                if state(h, |s| !s.busy && !s.armed && !s.files.is_empty()) && w == 0 {
                    let ms = state(h, |s| s.p.opt.delay.max(80)) as u32;
                    if SetTimer(h, 41, ms, None) != 0 {
                        state(h, |s| s.armed = true);
                    }
                }
                return 0;
            }
            WM_LBUTTONDBLCLK | WM_MOUSEWHEEL => return 0,
            _ => {}
        }
    }
    let x = l as i16 as i32;
    let y = (l >> 16) as i16 as i32;
    let (x, y) = if matches!(
        m,
        WM_LBUTTONDBLCLK | WM_RBUTTONUP | WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP
    ) {
        stack::coords(h, x, y)
    } else {
        (x, y)
    };
    if m==WM_LBUTTONDOWN && state(h,|s|s.p.extra.kind==crate::loot::KIND) && loot_widget::store_filter::click(h,x,y){return 0;}
    if matches!(m,WM_CANCELMODE|0x02A3|WM_RBUTTONUP) || (m==WM_KEYDOWN && w==VK_ESCAPE as usize){
        if state(h,|s|s.p.extra.kind==crate::loot::KIND) && loot_widget::store_filter::dismiss(h)
            && matches!(m,WM_RBUTTONUP|WM_KEYDOWN){return 0;}
    }
    if matches!(m,WM_MOUSEMOVE|WM_LBUTTONUP|WM_CAPTURECHANGED|WM_CANCELMODE|0x02A3) &&
        loot_widget::controls::mouse(h,m,x,y){return 0;}
    if matches!(
        m,
        WM_MOUSEMOVE
            | WM_LBUTTONUP
            | WM_CAPTURECHANGED
            | WM_CANCELMODE
            | WM_RBUTTONDOWN
            | WM_MOUSEWHEEL
            | WM_KEYDOWN
    ) && state(h, |s| s.widget.drag.is_some())
    {
        if m == WM_MOUSEWHEEL {
            return 0;
        }
        if m == WM_MOUSEMOVE {
            state(h, |s| {
                if let Some((_, u, v)) = &mut s.widget.drag {
                    *u = x;
                    *v = y;
                }
            });
        } else if m != WM_KEYDOWN || w == VK_ESCAPE as usize {
            let changed = state(h, |s| {
                widgets::finish(s, (m == WM_LBUTTONUP).then_some((x, y)))
            });
            if GetCapture() == h {
                ReleaseCapture();
            }
            if changed {
                save()
            }
        }
        InvalidateRect(h, null(), 0);
        return 0;
    }
    match m {
        desktop::CREATE => {
            PostThreadMessageW(GetCurrentThreadId(), desktop::CREATE, 0, 0);
        }
        WM_ERASEBKGND => return 1,
        WM_PAINT => paint(h),
        WM_MOVE => {
            tools::sync_back(h);
        }
        WM_SIZE => {
            tools::sync_back(h);

            InvalidateRect(h, null(), 0);
        }
        WM_LBUTTONDBLCLK if y >= HEADER && shelf::double_click(h,x,y) => return 0,
        WM_LBUTTONDBLCLK if y < HEADER => {
            let rolled = state(h, |s| s.p.rolled);
            toggle(h, !rolled);
            apply(h);
            save();
        }
        WM_TIMER if w == 76 => {
            KillTimer(h, 76);
            persist(&[], false);
        }
        WM_TIMER if w == 75 => loot_widget::store_filter::timer(h),
        WM_TIMER if w == 74 => loot_widget::controls::show_preview(h),
        WM_TIMER if w == 73 => loot_widget::animation(h),
        WM_TIMER if w == 9 => {
            if state(h, |s| GetTickCount64().saturating_sub(s.tone_start) >= 300) {
                KillTimer(h, 9);
            }
            InvalidateRect(h, null(), 0);
        }
        WM_TIMER if w == 8 => tools::fade(h),
        WM_TIMER if w == 5 => {
            if state(h, |s| s.glide.expired(GetTickCount64())) {
                KillTimer(h, 5);
            }
            InvalidateRect(h, null(), 0);
        }
        WM_TIMER if w == 4 => drag::update(h),
        WM_TIMER if w == 3 => {
            if state(h, |s| GetTickCount64().saturating_sub(s.hover_start) >= 160) {
                KillTimer(h, 3);
            }
            InvalidateRect(h, null(), 0);
        }
        WM_TIMER if w == 2 => hover(h),
        WM_TIMER => {
            updates::poll();
            tick(h)
        }
        WM_MOVING | WM_SIZING => {
            magnet(h, &mut *(l as *mut RECT), m == WM_SIZING);
            return 1;
        }
        0x02A3 => {
            hover(h);
            if state(h, |s| {
                if s.hot < 0 {
                    return false;
                }
                s.prev_hot = s.hot;
                s.hot = -1;
                s.hover_start = GetTickCount64();
                true
            }) {
                SetTimer(h, 3, 16, None);
            }
        }
        WM_LBUTTONUP => {
            if state(h, |s| s.press.is_some()) {
                drag::update(h);
                drag::finish(h, true);
            }
        }
        WM_CANCELMODE | WM_CAPTURECHANGED if state(h, |s| s.press.is_some()) => {
            drag::finish(h, false)
        }
        WM_KEYDOWN if w == VK_ESCAPE as usize && state(h, |s| s.press.is_some()) => {
            drag::finish(h, false)
        }
        WM_RBUTTONDOWN if state(h, |s| s.press.is_some()) => drag::finish(h, false),
        WM_MOUSEMOVE => {
            if state(h, |s| s.p.extra.fade && s.alpha < 255) {
                SetTimer(h, 8, 16, None);
            }
            if state(h, |s| s.press.is_some()) {
                drag::update(h);
                return 0;
            }
            let mut tracking = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: h,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut tracking);
            hover(h);
            let changed = state(h, |s| {
                let old = s.hot;
                s.hot = s.hit(x, y);
                if old != s.hot {
                    s.prev_hot = old;
                    s.hover_start = GetTickCount64();
                }
                old != s.hot
            });
            if changed {
                SetTimer(h, 3, 16, None);
                InvalidateRect(h, null(), 0);
            }
        }
        WM_MOUSEWHEEL => {
            let dir = ((w >> 16) as i16 as i32).signum();
            let mut pt = POINT { x, y };
            ScreenToClient(h, &mut pt);
            (pt.x, pt.y) = stack::coords(h, pt.x, pt.y);
            if pt.y < HEADER && state(h, |s| s.p.tab_count() > 1) {
                let i = state(h, |s| {
                    (s.p.panel.active as i32 - dir).rem_euclid(s.p.tab_count() as i32) as usize
                });
                stack::activate(h, i);
                return 0;
            }
            // Coalesce wheel bursts without consuming numbered backups.
            SetTimer(h, 76, 500, None);
            if state(h, |s| s.p.extra.kind != 0) {
                state(h, |s| {
                    if s.p.extra.kind == crate::loot::KIND { s.widget.loot.scroll(&s.p, dir); return; }
                    s.widget.scroll(dir);
                    if s.p.extra.graph == 8 {
                        s.widget.offset =
                            s.widget.offset.min(s.widget.rows().len().saturating_sub(4))
                    }
                });
                InvalidateRect(h, null(), 0);
                return 0;
            }
            if pt.y < HEADER && state(h, |s| !s.p.extra.tabs.is_empty()) {
                tools::switch_tab(h, dir > 0);
                return 0;
            }
            state(h, |s| {
                s.scroll = (s.scroll - ((w >> 16) as i16 as i32).signum() * s.p.row())
                    .clamp(0, s.p.max_scroll(s.files.len()))
            });
            InvalidateRect(h, null(), 0);
        }
        WM_NCHITTEST => {
            let mut pt = POINT { x, y };
            ScreenToClient(h, &mut pt);
            let side = state(h, |s| s.p.panel.side);
            if side != 0 {
                let mut rr = zeroed();
                GetClientRect(h, &mut rr);
                if state(h, |s| !s.p.extra.locked && s.roll.height == s.p.h)
                    && pt.y >= rr.bottom - 23
                {
                    if side > 0 && pt.x < 23 {
                        return HTBOTTOMLEFT as isize;
                    }
                    if side < 0 && pt.x >= rr.right - 23 {
                        return HTBOTTOMRIGHT as isize;
                    }
                }
                return HTCLIENT as isize;
            }
            if state(h, |s| {
                !s.p.extra.locked
                    && s.roll.height == s.p.h
                    && pt.x >= s.p.w - 22
                    && if s.up_now {
                        pt.y < 22
                    } else {
                        pt.y >= s.p.h - 22
                    }
            }) {
                let corner = if state(h, |s| s.up_now) {
                    HTTOPRIGHT
                } else {
                    HTBOTTOMRIGHT
                };
                return corner as isize;
            }
            return HTCLIENT as isize;
        }
        WM_GETMINMAXINFO => {
            let mm = &mut *(l as *mut MINMAXINFO);
            mm.ptMinTrackSize = POINT {
                x: 255,
                y: if state(h, |s| s.p.rolled && !(s.busy && s.roll.height == s.p.h)) {
                    HEADER
                } else {
                    164
                },
            };
            if state(h, |s| s.p.panel.side != 0) {
                mm.ptMinTrackSize = POINT { x: HEADER, y: 120 };
            }
            mm.ptMaxTrackSize = POINT { x: 6000, y: 4000 }
        }
        WM_ENTERSIZEMOVE => {
            let mut r = zeroed();
            GetWindowRect(h, &mut r);
            let area = panel_work(h, &r);
            state(h, |s| {
                s.busy = true;
                s.intent.start(bx(r), area, s.p.panel.side);
            })
        }
        WM_EXITSIZEMOVE => {
            let original = state(h, |s| s.p.clone());
            let mut r = zeroed();
            GetWindowRect(h, &mut r);
            let area = panel_work(h, &r);
            state(h, |s| {
                s.busy = false;
                s.p.area = Some(area);
                let side = if s.p.panel.keep_horizontal {
                    s.p.panel.side
                } else if GetAsyncKeyState(VK_SHIFT as i32) < 0 {
                    0
                } else {
                    s.intent.resolve(bx(r), area)
                };
                let vertical = s.p.panel.side != 0;
                s.p.x = r.left;
                if vertical {
                    s.p.y = r.top;
                    s.p.h = (r.bottom - r.top + HEADER).clamp(164, 4000);
                    if s.roll.height > HEADER {
                        if s.roll.height == original.h
                            && r.right - r.left != (s.p.w + HEADER).min(area.2 - area.0)
                        {
                            s.p.w = (r.right - r.left - HEADER).max(255);
                        }
                        s.roll = Roll::new(s.p.h);
                    }
                    s.p.panel.side = side;
                    if side < 0 {
                        s.p.x = area.0;
                    } else if side > 0 {
                        s.p.x = (area.2 - s.p.w).max(area.0);
                    }
                    if side == 0 {
                        s.p.x = s.p.x.clamp(area.0, (area.2 - s.p.w).max(area.0));
                    }
                } else {
                    if !s.p.panel.keep_horizontal && s.p.opt.snap && !s.p.extra.locked {
                        s.p.panel.side = side;
                        if side != 0 {
                            s.p.y = r.top;
                        }
                    }
                    s.p.y = if s.up_now && s.p.rolled {
                        (r.bottom - HEADER).clamp(area.1, (area.3 - HEADER).max(area.1))
                    } else if s.p.rolled && s.p.panel.side == 0 {
                        rest_y(bx(r), area)
                    } else {
                        r.top
                    };
                    s.p.w = r.right - r.left;
                    if !s.p.rolled || s.roll.height == s.p.h {
                        s.p.h = r.bottom - r.top;
                        s.roll = Roll::new(s.p.h);
                    };
                }
                s.scroll = s.scroll.min(s.p.max_scroll(s.files.len()))
            });
            if state(h, |s| s.p.x != original.x || s.p.y != original.y)
                && stack::try_merge(h, &original)
            {
                return 0;
            }
            apply(h);
            tools::move_group(h, original);
            save();
            InvalidateRect(h, null(), 0);
        }
        WM_LBUTTONDOWN => {
            end_edit(h, true);
            if y < HEADER && state(h, |s| loot_widget::custom_header(s, s.roll.height) && (x >= s.p.w - 86 || y >= 34)) {
                loot_widget::click(h, x, y);
                return 0;
            }
            if y>=HEADER && shelf::click(h,x,y){return 0;}
            if y < HEADER && stack::hit(h, x) {
                return 0;
            }
            if y >= HEADER && state(h, |s| s.p.extra.kind == crate::loot::KIND) {
                loot_widget::click(h, x, y); return 0;
            }
            if y >= HEADER && state(h, |s| s.p.extra.kind != 0) {
                if let Some(i) = state(h, |s| widgets::hit(s, x, y)) {
                    state(h, |s| {
                        s.widget.drag = Some((i, x, y));
                        s.busy = true;
                    });
                    SetCapture(h);
                }
                return 0;
            }
            if y < HEADER
                && state(h, |s| {
                    s.p.tab_count() == 1
                        && !s.p.extra.tabs.is_empty()
                        && (x < 40 || x > s.p.title_width() - 40)
                })
            {
                tools::switch_tab(h, x < 40);
                return 0;
            }
            if y < HEADER && state(h, |s| s.p.extra.locked) {
                return 0;
            }
            if y < HEADER {
                let mut pt = zeroed();
                GetCursorPos(&mut pt);
                state(h, |s| s.busy = true);
                let moving = DragDetect(h, pt) != 0;
                state(h, |s| s.busy = false);
                if !moving {
                    return 0;
                }
                ReleaseCapture();
                SendMessageW(
                    h,
                    WM_NCLBUTTONDOWN,
                    HTCAPTION as usize,
                    GetMessagePos() as isize,
                );
            } else if let Some((file, index)) = state(h, |s| {
                let i = s.hit(x, y) as usize;
                s.files.get(i).cloned().map(|f| (f, i))
            }) {
                drag::begin(h, file, index)
            }
        }
        WM_RBUTTONUP => {
            end_edit(h, true);
            if loot_widget::controls::context(h,x,y){return 0;}
            let index = state(h, |s| s.hit(x, y));
            menu(h, index, y)
        }
        WM_KEYDOWN if w == VK_F2 as usize => edit(h),
        WM_DROPFILES | drops::RECEIVED => drops::consume(h, h, m, w, None),
        thumbs::READY => thumbs::deliver(h),
        WM_QUERYENDSESSION => {
            if WINDOWS.with(|v| v.borrow().first().is_some_and(|(k,_)| *k == h)) {
                persist(&[], false);
            }
            return 1;
        }
        WM_CLOSE => PostQuitMessage(0),
        WM_DESTROY => {
            drops::revoke(h);
            let back = state(h, |s| s.back);
            if !back.is_null() {
                DestroyWindow(back);
            }
            drag::finish(h, false);
            KillTimer(h, 3);
            KillTimer(h, 4);
            KillTimer(h, 5);
            KillTimer(h, 1);
            KillTimer(h, 2);
            state(h, |s| s.clear());
            WINDOWS.with(|v| v.borrow_mut().retain(|(k, _)| *k != h));
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}
unsafe fn create(p: Panel) {
    let _ = create_handle(p);
}
unsafe fn create_handle(mut p: Panel) -> Option<HWND> {
    p.normalize();
    // A fence from a file made on another screen set-up goes where it was on this one, if it has
    // been here.
    let key = display_key();
    if !key.is_empty() {
        if !p.home_key.is_empty() && p.home_key != key {
            snapshot_before_change(&key);
        }
        p.arrive(&key);
    }
    let (probe_w, probe_h) = if p.extra.chain {
        chain::dimensions(&p)
    } else {
        (120, HEADER)
    };
    let r = rect(
        p.x,
        p.y,
        p.x.saturating_add(probe_w),
        p.y.saturating_add(probe_h),
    );
    if MonitorFromRect(&r, MONITOR_DEFAULTTONULL).is_null() {
        p.x = 64;
        p.y = 64
    }
    let area = if p.extra.chain {
        {
            let (w, b) = chain::dimensions(&p);
            work(&rect(p.x, p.y, p.x + w, p.y + b))
        }
    } else {
        work(&rect(p.x, p.y, p.x + p.w, p.y + HEADER))
    };
    let area = motion::inset(area, chain::effective_gap(&p));
    update_area(&mut p, area);
    let h = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_LAYERED,
        wide("RustyFencesPanel").as_ptr(),
        wide("RustyFences").as_ptr(),
        WS_POPUP | WS_CLIPCHILDREN,
        p.x,
        p.y,
        p.w,
        p.height(false),
        nil(),
        nil(),
        GetModuleHandleW(null()),
        nil(),
    );
    if h.is_null() {
        alert(nil(), "Could not create a fence.");
        return None;
    }
    let mut s = State {
        shelf: Default::default(),
        strip: None,
        armed: false,
        intent: Default::default(),
        widget: widgets::Widget::from_panel(&p),
        inactive: p.panel.pages.iter().map(widgets::Widget::from_panel).collect(),
        tone_start: 0,
        alpha: 255,
        back: nil(),
        back_radius: -1,
        roll: Roll::new(p.height(false)),
        scroll: p.extra.view.scroll.clamp(0, 100_000_000),
        p,
        hot: -1,
        prev_hot: -1,
        hover_start: 0,
        glide: Default::default(),
        press: None,
        undo: None,
        files: vec![],
        ok: true,
        watch: INVALID_HANDLE_VALUE,
        edit: nil(),
        edit_item: None,
        icons: HashMap::new(),
        cached_size: 0,
        busy: false,
        saved_style: None,
        wait_leave: false,
        up_now: false,
    };
    s.refresh();
    WINDOWS.with(|v| v.borrow_mut().push((h, s)));
    let round = 1u32;
    DwmSetWindowAttribute(h, 33, (&round as *const u32).cast(), 4);
    drops::register(h, h);
    apply(h);
    ShowWindow(h, SW_SHOWNOACTIVATE);
    InvalidateRect(h, null(), 0);
    UpdateWindow(h);
    anchor(h);
    SetTimer(h, 1, 350, None);
    Some(h)
}
pub unsafe fn run() {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
    let mut args = std::env::args_os().skip(1);
    let cmd = args.next().unwrap_or_default();
    // Fail closed for desktop verbs from older installs.
    if cmd == "--chainlink" {
        return;
    }
    let from_shell = cmd == "--create";
    let mutex = CreateMutexW(null(), 0, wide("Local\\RustyFences_01").as_ptr());
    if GetLastError() == ERROR_ALREADY_EXISTS {
        if cmd == "--restore-desktop" {
            return;
        }
        if from_shell {
            let first = FindWindowW(wide("RustyFencesPanel").as_ptr(), null());
            if !first.is_null() {
                let mut pid = 0;
                GetWindowThreadProcessId(first, &mut pid);
                AllowSetForegroundWindow(pid);
                PostMessageW(first, desktop::CREATE, 0, 0);
            }
            return;
        }
        if std::env::args_os().any(|a| a == "--startup") {
            return;
        }
        alert(
            nil(),
            "RustyFences is already running. Right-click a fence to manage it.",
        );
        return;
    }
    if cmd == "--restore-desktop" {
        let com = windows_sys::Win32::System::Ole::OleInitialize(nil()) >= 0;
        keep::restore_all();
        desk_items::reconcile(true);
        if com {
            windows_sys::Win32::System::Ole::OleUninitialize();
        }
        CloseHandle(mutex);
        return;
    }

    let ole = windows_sys::Win32::System::Ole::OleInitialize(nil()) >= 0;
    fonts::restore();
    let mut wc: WNDCLASSW = zeroed();
    let class = wide("RustyFencesPanel");
    wc.lpszClassName = class.as_ptr();
    wc.style = CS_DBLCLKS;
    wc.lpfnWndProc = Some(proc);
    wc.hInstance = GetModuleHandleW(null());
    wc.hCursor = LoadCursorW(nil(), IDC_ARROW);
    if RegisterClassW(&wc) == 0 {
        alert(nil(), "Window registration failed.");
        return;
    }
    let mut panels: Vec<Panel> = match fs::read(config()) {
        Ok(data) => match features::parse_layout(&data) {
            Ok(p) => p,
            Err(_) => match restore_damaged(&data) {
                Some(p) => p,
                None => return,
            },
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![Panel::default()],
        Err(_) => {
            alert(nil(), "Cannot access the saved layout.");
            return;
        }
    };
    if panels.iter().any(|p| p.body_transparency.is_none()) {
        let backup = config().with_file_name("layout-before-0.4.json");
        if !backup.is_file() && fs::copy(config(), backup).is_err() {
            alert(
                nil(),
                "Could not back up the existing layout. No changes made.",
            );
            return;
        }
    }
    if panels.iter().any(|p| p.motion_version == 0) {
        let backup = config().with_file_name("layout-v0.1.json");
        if !backup.is_file() && fs::copy(config(), backup).is_err() {
            alert(
                nil(),
                "Could not back up the existing layout. No changes made.",
            );
            return;
        }
    }
    let legacy = features::take_preferences(&mut panels).is_none();
    keep::migrate(&mut panels);
    if legacy { loot_widget::inherit_legacy(&mut panels); }
    if panels.iter().any(|p| p.opt.source != 0) {
        sync::poll(true)
    }
    if panels.is_empty() { panels.push(Panel::default()); }
    for p in panels {
        if create_handle(p).is_none() {
            alert(nil(), "Startup stopped before saving a partial desktop. Your saved layout is unchanged.");
            return;
        }
    }
    save();
    tools::init();
    updates::init();
    if from_shell {
        desktop::dispatch(false);
    }
    let mut msg: MSG = zeroed();
    while GetMessageW(&mut msg, nil(), 0, 0) > 0 {
        if tools::global(&msg) {
            continue;
        }
        if msg.message == WM_KEYDOWN
            && [VK_RETURN as usize, VK_ESCAPE as usize].contains(&msg.wParam)
        {
            let parent = WINDOWS.with(|v| {
                v.borrow()
                    .iter()
                    .find(|(_, s)| !s.edit.is_null() && s.edit == msg.hwnd)
                    .map(|(h, _)| *h)
            });
            if let Some(h) = parent {
                end_edit(h, msg.wParam == VK_RETURN as usize);
                continue;
            }
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    save();
    desk_items::reconcile(true);
    WINDOWS
        .with(|v| v.borrow().iter().map(|e| e.0).collect::<Vec<_>>())
        .into_iter()
        .for_each(|h| drops::revoke(h));
    updates::on_exit();
    if ole {
        windows_sys::Win32::System::Ole::OleUninitialize();
    }
    CloseHandle(mutex);
}

