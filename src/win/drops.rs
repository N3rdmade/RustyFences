use super::*;
use std::{
    ffi::c_void,
    sync::atomic::{AtomicU32, Ordering},
};
use windows_sys::{core::GUID, Win32::System::Ole::*};
pub const RECEIVED: u32 = WM_APP + 171;
thread_local! {static QUEUE:RefCell<Vec<(HWND,POINT,Vec<PathBuf>)>>=const{RefCell::new(Vec::new())};}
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
pub unsafe fn apply_drop(h: HWND, mut pt: POINT, files: Vec<PathBuf>, route: Option<chain::Route>) {
    if files.is_empty() || !enabled(h) {
        return;
    }
    let slot = route.and_then(|r| r.slot(pt.x, pt.y));
    ScreenToClient(h, &mut pt);
    let (x, y) = stack::coords(h, pt.x, pt.y);
    let desktop: Vec<_> = files.iter().filter(|p| desk_items::belongs(p)).collect();
    state(h, |s| {
        let pos = slot.unwrap_or_else(|| {
            if s.p.extra.chain {
                s.files.len()
            } else {
                s.p.slot(x, y, s.scroll, s.files.len())
            }
        });
        for k in desktop {
            if !s.p.extra.desktop_pins.contains(k) {
                s.p.extra.desktop_pins.push(k.clone());
            }
        }
        s.p.drop_paths(&s.files, &files, pos);
        s.refresh();
    });
    save();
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
        apply_drop(h, pt, files, route);
    } else {
        let item = QUEUE.with(|q| {
            let mut q = q.borrow_mut();
            let i = q.iter().position(|v| v.0 == target)?;
            Some(q.remove(i))
        });
        if let Some((_, pt, files)) = item {
            apply_drop(h, pt, files, route)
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
    (*t).accept =
        !obj.is_null() && ((**(obj as *const *const ObjectTable)).query)(obj, &format()) >= 0;
    over(t, k, p, e)
}
unsafe extern "system" fn over(t: *mut Target, _: u32, _: POINTL, e: *mut u32) -> i32 {
    *e = if !(*t).accept || !enabled((*t).owner) {
        0
    } else if *e & DROPEFFECT_LINK != 0 {
        DROPEFFECT_LINK
    } else {
        *e & DROPEFFECT_COPY
    };
    0
}
unsafe extern "system" fn leave(t: *mut Target) -> i32 {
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
        return 0;
    }
    let mut medium = zeroed();
    if ((**(obj as *const *const ObjectTable)).get)(obj, &format(), &mut medium) < 0 {
        return 0;
    }
    let files = if medium.tymed == TYMED_HGLOBAL as u32 {
        paths(medium.u.hGlobal)
    } else {
        vec![]
    };
    ReleaseStgMedium(&mut medium);
    let h = (*t).h;
    if !files.is_empty() && PostMessageW(h, RECEIVED, 0, 0) != 0 {
        QUEUE.with(|q| q.borrow_mut().push((h, POINT { x: p.x, y: p.y }, files)));
        *e = effect;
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
    let t = Box::into_raw(Box::new(Target {
        table: &TABLE,
        refs: AtomicU32::new(1),
        h,
        owner,
        accept: false,
    }));
    if RegisterDragDrop(h, t.cast()) < 0 {
        DragAcceptFiles(h, 1);
    }
    release(t);
}
pub unsafe fn revoke(h: HWND) {
    RevokeDragDrop(h);
    QUEUE.with(|q| q.borrow_mut().retain(|v| v.0 != h));
}
