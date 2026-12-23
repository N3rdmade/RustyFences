use super::*;
use std::{
    ffi::c_void,
    sync::atomic::{AtomicU32, Ordering},
};
use windows_sys::{core::GUID, Win32::System::Ole::*};
pub const RECEIVED: u32 = WM_APP + 171;
thread_local! {static QUEUE:RefCell<Vec<(HWND,POINT,Vec<PathBuf>,bool)>>=const{RefCell::new(Vec::new())};}
unsafe fn enabled(h: HWND) -> bool {
    WINDOWS.with(|v| {
        v.try_borrow().is_ok_and(|list| {
            list.iter().any(|(k, s)| {
                *k == h
                    && s.p.extra.kind == 0
                    && !s.p.extra.locked
                    && s.saved_style.is_none()
                    && s.press.is_none()
            })
        })
    })
}
unsafe fn paths(hd: HDROP) -> Vec<PathBuf> {
    let mut out = vec![];
    if hd.is_null() {
        return out;
    }
    for i in 0..DragQueryFileW(hd, u32::MAX, nil(), 0) {
        let n = DragQueryFileW(hd, i, nil(), 0);
        if !(1..=32767).contains(&n) {
            continue;
        }
        let mut b = vec![0; n as usize + 1];
        if DragQueryFileW(hd, i, b.as_mut_ptr(), n + 1) != n {
            continue;
        }
        if let Ok(name) = String::from_utf16(&b[..n as usize]) {
            let p = PathBuf::from(name);
            if p.is_absolute() {
                out.push(p)
            }
        }
    }
    out
}
pub unsafe fn apply_drop(h: HWND, pt: POINT, files: Vec<PathBuf>, route: Option<chain::Route>) {
    apply_drop_with(h, pt, files, route, false)
}
/// Takes dropped files into a fence. With `ctrl`, files dropped on a program icon are given to
/// that program instead, and the fence stays as it is.
pub unsafe fn apply_drop_with(
    h: HWND,
    mut pt: POINT,
    files: Vec<PathBuf>,
    route: Option<chain::Route>,
    ctrl: bool,
) {
    if files.is_empty() || !enabled(h) {
        return;
    }
    received();
    let landing = route.filter(|r| r.manual).and_then(|r| r.target(pt.x, pt.y));
    let slot = route.filter(|r| !r.manual).and_then(|r| r.slot(pt.x, pt.y));
    ScreenToClient(h, &mut pt);
    let (x, y) = stack::coords(h, pt.x, pt.y);
    if ctrl {
        let hovered = match (landing, slot) {
            (Some(chain::Target::Item(i)), _) | (_, Some(i)) => Some(i),
            _ => None,
        };
        let program = state(h, |s| {
            let index = if s.p.extra.kind != 0 {
                None
            } else if s.p.extra.chain {
                hovered
            } else {
                usize::try_from(s.hit(x, y)).ok()
            };
            index.and_then(|i| s.files.get(i).cloned())
        })
        .filter(|p| !files.contains(p) && open_with::accepts(p));
        if let Some(program) = program {
            open_with::start(h, &program, &files);
            InvalidateRect(h, null(), 0);
            return;
        }
    }
    let mut groups=vec![];
    if state(h,|s|s.p.extra.library.is_some()){
        state(h,|s|shelf::landing(s,x,y));
        if state(h,|s|s.p.extra.library.as_ref().is_some_and(|l|l.selected.is_empty())){
            groups=files.iter().map(|p|shelf::guess(p)).collect();
        }
    }
    let taken = keep::take(h, &files);
    if !enabled(h) {
        return;
    }
    let mut files = files;
    for (from, to, _) in &taken {
        for k in WINDOWS.with(|v| v.borrow().iter().map(|e| e.0).collect::<Vec<_>>()) {
            state(k, |s| {
                s.p.personal_shortcut(from, to);
                s.refresh();
            });
        }
        for f in files.iter_mut().filter(|f| *f == from) {
            *f = to.clone();
        }
    }
    let desktop = desk_items::for_drop(&files);
    state(h, |s| {
        let pos = slot.unwrap_or_else(|| {
            if s.p.extra.chain {
                s.files.len()
            } else {
                s.p.slot(x, y, s.scroll, s.files.len())
            }
        });
        for path in &files {
            if !desktop.contains(&path) && !s.p.pins.contains(path) {
                s.p.extra.desktop_pins.retain(|k| k != path);
            }
        }
        for k in desktop {
            if !s.p.extra.desktop_pins.contains(k) {
                s.p.extra.desktop_pins.push(k.clone());
            }
        }
        for (i,path) in files.iter().enumerate(){
            shelf::assign(&mut s.p,path,groups.get(i).copied().flatten());
        }
        s.p.drop_paths(&s.files, &files, pos);
        s.refresh();
        if let (Some(chain::Target::Seat(ring, angle)), Some(path)) = (landing, files.first()) {
            if s.files.contains(path) {
                rings::put(&mut s.p.extra.ring_seats, path, ring, angle);
            }
        }
    });
    let saved = persist_except(&[]);
    // Public originals go last, once the layout already points at the copies.
    for (from, to, public) in &taken {
        if *public && (!saved || !keep::recycle(h, from)) {
            for k in WINDOWS.with(|v| v.borrow().iter().map(|e| e.0).collect::<Vec<_>>()) {
                state(k, |s| {
                    s.p.personal_shortcut(to, from);
                    s.p.extra.desktop_pins.retain(|p| p != from);
                    s.refresh();
                });
            }
            stash::discard(to);
            save();
        }
    }
    InvalidateRect(h, null(), 0);
}
pub unsafe fn consume(h: HWND, target: HWND, msg: u32, w: usize, route: Option<chain::Route>) {
    if msg == WM_DROPFILES {
        let hd = w as HDROP;
        let mut pt = zeroed();
        DragQueryPoint(hd, &mut pt);
        ClientToScreen(target, &mut pt);
        let files = paths(hd);
        DragFinish(hd);
        apply_drop_with(h, pt, files, route, GetAsyncKeyState(VK_CONTROL as i32) < 0);
    } else {
        let item = QUEUE.with(|q| {
            let mut q = q.borrow_mut();
            let i = q.iter().position(|v| v.0 == target)?;
            Some(q.remove(i))
        });
        if let Some((_, pt, files, ctrl)) = item {
            apply_drop_with(h, pt, files, route, ctrl)
        }
    }
}
// Minimal IDropTarget ABI. Extract CF_HDROP while IDataObject is valid, then
// defer layout changes until the OLE callback returns. Never advertise MOVE.
#[repr(C)]
struct Target {
    table: &'static Vtable,
    refs: AtomicU32,
    h: HWND,
    owner: HWND,
    accept: bool,
    visual: Option<shell_drop::Visual>,
}
#[repr(C)]
struct Vtable {
    query: unsafe extern "system" fn(*mut Target, *const GUID, *mut *mut c_void) -> i32,
    add: unsafe extern "system" fn(*mut Target) -> u32,
    release: unsafe extern "system" fn(*mut Target) -> u32,
    enter: unsafe extern "system" fn(*mut Target, *mut c_void, u32, POINTL, *mut u32) -> i32,
    over: unsafe extern "system" fn(*mut Target, u32, POINTL, *mut u32) -> i32,
    leave: unsafe extern "system" fn(*mut Target) -> i32,
    receive: unsafe extern "system" fn(*mut Target, *mut c_void, u32, POINTL, *mut u32) -> i32,
}
#[repr(C)]
struct ObjectTable {
    unknown: [usize; 3],
    get: unsafe extern "system" fn(*mut c_void, *const FORMATETC, *mut STGMEDIUM) -> i32,
    get_here: usize,
    query: unsafe extern "system" fn(*mut c_void, *const FORMATETC) -> i32,
}
unsafe extern "system" fn query(t: *mut Target, i: *const GUID, out: *mut *mut c_void) -> i32 {
    if out.is_null() || i.is_null() {
        return -2147467261;
    }
    *out = nil();
    if !matches!((*i).data1, 0 | 0x122)
        || (*i).data2 != 0
        || (*i).data3 != 0
        || (*i).data4 != [192, 0, 0, 0, 0, 0, 0, 70]
    {
        return -2147467262;
    }
    add(t);
    *out = t.cast();
    0
}
unsafe extern "system" fn add(t: *mut Target) -> u32 {
    (*t).refs.fetch_add(1, Ordering::Relaxed) + 1
}
unsafe extern "system" fn release(t: *mut Target) -> u32 {
    let n = (*t).refs.fetch_sub(1, Ordering::AcqRel) - 1;
    if n == 0 {
        drop(Box::from_raw(t))
    }
    n
}
fn format() -> FORMATETC {
    FORMATETC {
        cfFormat: CF_HDROP,
        ptd: nil(),
        dwAspect: DVASPECT_CONTENT,
        lindex: -1,
        tymed: TYMED_HGLOBAL as u32,
    }
}
unsafe extern "system" fn enter(
    t: *mut Target,
    obj: *mut c_void,
    k: u32,
    p: POINTL,
    e: *mut u32,
) -> i32 {
    (*t).accept = !obj.is_null()
        && (((**(obj as *const *const ObjectTable)).query)(obj, &format()) == 0
            || shell_drop::from_object(obj).is_some());
    over(t, k, p, e);
    if *e != 0 {
        (*t).visual = shell_drop::Visual::enter((*t).h, obj, p, *e);
    }
    0
}
unsafe extern "system" fn over(t: *mut Target, _: u32, p: POINTL, e: *mut u32) -> i32 {
    *e = if !(*t).accept || !enabled((*t).owner) {
        0
    } else if *e & DROPEFFECT_LINK != 0 {
        DROPEFFECT_LINK
    } else {
        *e & DROPEFFECT_COPY
    };
    if *e!=0 {shelf::hover_tab((*t).owner,POINT{x:p.x,y:p.y});}
    if let Some(v) = &(*t).visual {
        v.over(p, *e);
    }
    0
}
unsafe extern "system" fn leave(t: *mut Target) -> i32 {
    if let Some(v) = (*t).visual.take() {
        v.leave();
    }
    if enabled((*t).owner){shelf::end_hover((*t).owner,false);}
    (*t).accept = false;
    0
}
unsafe extern "system" fn receive(
    t: *mut Target,
    obj: *mut c_void,
    k: u32,
    p: POINTL,
    e: *mut u32,
) -> i32 {
    over(t, k, p, e);
    let effect = *e;
    *e = 0;
    if effect == 0 || obj.is_null() {
        return leave(t);
    }
    let mut medium = zeroed();
    let mut files = Vec::new();
    if ((**(obj as *const *const ObjectTable)).get)(obj, &format(), &mut medium) >= 0 {
        if medium.tymed == TYMED_HGLOBAL as u32 {
            files = paths(medium.u.hGlobal);
        }
        ReleaseStgMedium(&mut medium);
    }
    if files.is_empty() {
        files = shell_drop::from_object(obj).unwrap_or_default();
    }
    let h = (*t).h;
    if !files.is_empty() && PostMessageW(h, RECEIVED, 0, 0) != 0 {
        // Ctrl held at the drop (MK_CONTROL) means "open it with the program under the pointer".
        let ctrl = k & 0x0008 != 0;
        QUEUE.with(|q| q.borrow_mut().push((h, POINT { x: p.x, y: p.y }, files, ctrl)));
        shelf::end_hover((*t).owner,true);
        *e = effect;
    }
    if let Some(v) = (*t).visual.take() {
        v.finish(obj, p, *e);
    }
    leave(t)
}
static TABLE: Vtable = Vtable {
    query,
    add,
    release,
    enter,
    over,
    leave,
    receive,
};
pub unsafe fn register(h: HWND, owner: HWND) {
    register_to(h, h, owner)
}
pub unsafe fn register_surface(proxy: HWND, owner: HWND) {
    register_to(proxy, owner, owner)
}
unsafe fn register_to(window: HWND, h: HWND, owner: HWND) {
    let t = Box::into_raw(Box::new(Target {
        table: &TABLE,
        refs: AtomicU32::new(1),
        h,
        owner,
        accept: false,
        visual: None,
    }));
    if RegisterDragDrop(window, t.cast()) < 0 {
        DragAcceptFiles(window, 1);
    }
    release(t);
}
pub unsafe fn revoke(h: HWND) {
    if drop_surface::over_panel(h) {
        drop_surface::clear();
    }
    RevokeDragDrop(h);
    QUEUE.with(|q| q.borrow_mut().retain(|v| v.0 != h));
}

fn layout() -> Option<shortcuts::Positions> {
    let path = tools::layout_file();
    if fs::metadata(&path).ok()?.len() > 4 * 1024 * 1024 {
        return None;
    }
    shortcuts::positions(&fs::read(path).ok()?)
}
unsafe fn desktop_files() -> Vec<(String, PathBuf)> {
    let shared = desk_items::shared_folder();
    let mut out = vec![];
    for (prefix, dir) in [("u:", desk_items::folder()), ("p:", shared)] {
        let Some(dir) = dir else { continue };
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for item in entries.flatten() {
            let p = item.path();
            use std::os::windows::fs::MetadataExt;
            if !item.file_name().eq_ignore_ascii_case("desktop.ini")
                && item.metadata().is_ok_and(|m| {
                    m.file_attributes() & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) == 0
                })
            {
                out.push((
                    format!(
                        "{}{}",
                        prefix,
                        item.file_name().to_string_lossy().to_lowercase()
                    ),
                    p,
                ));
            }
        }
    }
    out.sort();
    out
}
pub unsafe fn pick(h: HWND) {
    let files: Vec<_> = desktop_files().into_iter().map(|v| v.1).collect();
    if files.is_empty() {
        alert(
            h,
            "No visible items found on the personal or shared desktop.",
        );
        return;
    }
    if let Some(k) = tools::input(h, "Pin desktop item — Enter to pin", "", &files) {
        let mut r = zeroed();
        GetWindowRect(h, &mut r);
        apply_drop(
            h,
            POINT {
                x: r.left,
                y: r.top,
            },
            vec![k.into()],
            None,
        );
    }
}
struct Watch {
    start: POINT,
    layout: Option<shortcuts::Positions>,
    origin: Option<String>,
    icon: bool,
    rusty: bool,
    native: HWND,
    delayed_selection: bool,
}
thread_local! {
 static WATCH:RefCell<Option<Watch>>=const{RefCell::new(None)};
 static PENDING:RefCell<Option<(u64,HWND,POINT,Watch)>>=const{RefCell::new(None)};
 static ACTIVE:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
}
pub fn active() -> bool {
    ACTIVE.with(|a| a.get())
}
unsafe fn arm(on: bool) {
    if ACTIVE.with(|a| a.replace(on)) == on {
        return;
    }
    let handles = WINDOWS.with(|w| {
        w.borrow()
            .iter()
            .filter(|(_, s)| s.p.extra.kind == 0 && !s.p.extra.locked)
            .map(|e| e.0)
            .collect::<Vec<_>>()
    });
    for h in handles {
        InvalidateRect(h, null(), 0);
    }
}
pub unsafe fn received() {
    drop_surface::clear();
    WATCH.with(|w| w.borrow_mut().take());
    PENDING.with(|w| w.borrow_mut().take());
    arm(false)
}
pub unsafe fn begin(pt: POINT, desktop: bool, icon: bool, native: HWND) -> bool {
    received();
    let origin = if desktop {
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut mi) != 0 {
            let a = mi.rcMonitor;
            let w = mi.rcWork;
            let file = tools::layout_file();
            fs::metadata(&file)
                .ok()
                .filter(|m| m.len() < 4 * 1024 * 1024)
                .and_then(|_| fs::read(file).ok())
                .and_then(|bytes| {
                    shortcuts::shortcut_at(
                        &bytes,
                        (a.right - a.left, a.bottom - a.top),
                        w.right - w.left,
                        pt.x - w.left,
                        pt.y - w.top,
                    )
                })
        } else {
            None
        }
    } else {
        None
    };
    let icon = icon || origin.is_some();
    WATCH.with(|w| {
        *w.borrow_mut() = Some(Watch {
            native,
            delayed_selection: false,
            origin,
            rusty: desktop,
            icon,
            start: pt,
            layout: if desktop { layout() } else { None },
        })
    });
    icon
}
// The shell can keep capture or place a drag visual above a layered fence.
pub unsafe fn destination(pt: POINT) -> Option<HWND> {
    let hit = WindowFromPoint(pt);
    let root = GetAncestor(hit, GA_ROOT);
    if let Some(owner) = drop_surface::owner(root) {
        return enabled(owner).then_some(owner);
    }
    if enabled(root) {
        return Some(root);
    }
    // Never reach through a foreground app to a covered fence.
    if !root.is_null()
        && tools::surface(pt).is_null()
        && tools::class_of(root) != "SysDragImage"
        && !WINDOWS.with(|w| w.borrow().iter().any(|(_, s)| s.back == root))
        && GetWindowLongW(root, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT == 0
    {
        return None;
    }
    let candidates = WINDOWS.with(|w| w.borrow().iter().map(|e| e.0).collect::<Vec<_>>());
    if !candidates.iter().any(|&h| {
        let mut r = zeroed();
        GetWindowRect(h, &mut r) != 0 && PtInRect(&r, pt) != 0
    }) {
        return None;
    }
    let mut h = GetTopWindow(nil());
    for _ in 0..4096 {
        if h.is_null() {
            break;
        }
        if candidates.contains(&h) && enabled(h) && IsWindowVisible(h) != 0 && IsIconic(h) == 0 {
            let mut r = zeroed();
            if GetWindowRect(h, &mut r) != 0
                && (r.left..r.right).contains(&pt.x)
                && (r.top..r.bottom).contains(&pt.y)
            {
                return Some(h);
            }
        }
        h = GetWindow(h, GW_HWNDNEXT);
    }
    None
}
pub unsafe fn poll(down: bool) {
    if GetAsyncKeyState(VK_ESCAPE as i32) < 0 {
        received();
        return;
    }
    if down {
        if !active()
            && WATCH.with(|w| {
                w.borrow().as_ref().is_some_and(|v| {
                    let mut pt = zeroed();
                    GetCursorPos(&mut pt) != 0
                        && ((pt.x - v.start.x).abs() >= 5 || (pt.y - v.start.y).abs() >= 5)
                })
            })
        {
            // ListView selection can arrive a frame after the button goes down.
            let native = WATCH.with(|w| {
                w.borrow()
                    .as_ref()
                    .filter(|v| !v.icon && !v.native.is_null())
                    .map(|v| v.native)
            });
            if native.is_some_and(|h| tools::selected(h)) {
                WATCH.with(|w| {
                    if let Some(w) = w.borrow_mut().as_mut() {
                        w.icon = true;
                        w.delayed_selection = true;
                    }
                });
            }
            arm(true)
        }
        if active() && WATCH.with(|w| w.borrow().as_ref().is_some_and(|v| v.icon)) {
            let mut pt = zeroed();
            if GetCursorPos(&mut pt) != 0 {
                let h = destination(pt).unwrap_or(nil());
                drop_surface::show(h, pt);
                if !h.is_null() {
                    hover(h);
                }
            }
        }
        return;
    }
    let finished = WATCH.with(|w| w.borrow_mut().take());
    if let Some(watch) = finished {
        let mut pt = zeroed();
        let dest = if GetCursorPos(&mut pt) != 0
            && (watch.icon || watch.layout.is_some())
            && ((pt.x - watch.start.x).abs() >= 5 || (pt.y - watch.start.y).abs() >= 5)
        {
            destination(pt)
        } else {
            None
        };
        arm(false);
        if let Some(h) = dest {
            // Save the destination now. The panel may roll up while the shell commits its layout.
            let wait = if watch.rusty { 750 } else { 160 };
            PENDING.with(|w| *w.borrow_mut() = Some((GetTickCount64() + wait, h, pt, watch)));
        } else {
            drop_surface::clear();
        }
    }
    let now = GetTickCount64();
    let wait = PENDING.with(|w| {
        let mut w = w.borrow_mut();
        if w.as_ref().is_some_and(|v| now >= v.0) {
            w.take()
        } else {
            None
        }
    });
    if let Some((_, h, pt, watch)) = wait {
        drop_surface::clear();
        if !enabled(h) || IsWindowVisible(h) == 0 {
            return;
        }
        if !watch.rusty && watch.icon {
            // A captured desktop move may never enter OLE. Only trust a real
            // selection of existing items from the two desktop directories.
            if let Some(files) = shell_drop::selection() {
                let known = desktop_files();
                if !files.is_empty()
                    && files.iter().all(|p| {
                        known
                            .iter()
                            .any(|(_, k)| k.as_os_str().eq_ignore_ascii_case(p.as_os_str()))
                    })
                {
                    if watch.delayed_selection
                        && !files.iter().all(|p| desk_items::shared(p))
                        && !tools::confirm(
                            h,
                            &format!(
                                "Pin {} selected desktop item(s) to this fence?",
                                files.len()
                            ),
                        )
                    {
                        return;
                    }
                    apply_drop(h, pt, files, None);
                    return;
                }
            }
        }
        let new = layout();
        let moved = watch
            .layout
            .as_ref()
            .zip(new.as_ref())
            .and_then(|(a, b)| shortcuts::moved(a, b));
        let id = shortcuts::resolve(watch.origin.as_deref(), moved, watch.icon);
        if let Some((_, path)) =
            id.and_then(|id| desktop_files().into_iter().find(|(key, _)| key == id))
        {
            // A saved grid can be stale. Never silently hide a shortcut based on coordinates alone.
            if moved.is_none()
                && !desk_items::shared(&path)
                && !tools::confirm(
                    h,
                    &format!(
                        "Pin {} to this fence?",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    ),
                )
            {
                return;
            }
            apply_drop(h, pt, vec![path], None);
        } else if watch.icon {
            pick(h);
        }
    }
}
