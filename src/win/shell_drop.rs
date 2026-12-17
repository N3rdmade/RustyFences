// Query the existing desktop view. This never starts a file browser or opens a link.
use std::{ffi::c_void, os::windows::ffi::OsStringExt, path::PathBuf};
use windows::{
    core::{Interface, VARIANT},
    Win32::{System::Com::*, UI::Shell::*},
};

unsafe fn paths(items: IShellItemArray) -> Option<Vec<PathBuf>> {
    let n = items.GetCount().ok()?;
    if !(1..=4096).contains(&n) {
        return None;
    }
    let mut paths = Vec::new();
    for i in 0..n {
        let name = items
            .GetItemAt(i)
            .ok()?
            .GetDisplayName(SIGDN_FILESYSPATH)
            .ok()?;
        if name.is_null() {
            return None;
        }
        let path = PathBuf::from(std::ffi::OsString::from_wide(name.as_wide()));
        CoTaskMemFree(Some(name.0.cast()));
        if !path.is_absolute() {
            return None;
        }
        paths.push(path);
    }
    Some(paths)
}
pub unsafe fn from_object(obj: *mut c_void) -> Option<Vec<PathBuf>> {
    let data = IDataObject::from_raw_borrowed(&obj)?;
    paths(SHCreateShellItemArrayFromDataObject(data).ok()?)
}
pub unsafe fn selection() -> Option<Vec<PathBuf>> {
    let list: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL).ok()?;
    let mut hwnd = 0;
    let dispatch = list
        .FindWindowSW(
            &VARIANT::from(0i32),
            &VARIANT::default(),
            SWC_DESKTOP,
            &mut hwnd,
            SWFO_NEEDDISPATCH,
        )
        .ok()?;
    let service: IServiceProvider = dispatch.cast().ok()?;
    let browser: IShellBrowser = service.QueryService(&SID_STopLevelBrowser).ok()?;
    let view = browser.QueryActiveShellView().ok()?;
    let data: IDataObject = view.GetItemObject(SVGIO_SELECTION).ok()?;
    from_object(data.as_raw())
}

// Ask the shell to keep its original drag image above the layered fence.
use windows::Win32::{
    Foundation::{HWND, POINT},
    System::Ole::DROPEFFECT,
};
use windows_sys::Win32::Foundation::POINTL;
pub struct Visual(IDropTargetHelper);
impl Visual {
    pub unsafe fn enter(h: *mut c_void, obj: *mut c_void, p: POINTL, e: u32) -> Option<Self> {
        let data = IDataObject::from_raw_borrowed(&obj)?;
        let clsid = windows::core::GUID::from_u128(0x4657278a_411b_11d2_839a_00c04fd918d0);
        let helper: IDropTargetHelper =
            CoCreateInstance(&clsid, None, CLSCTX_INPROC_SERVER).ok()?;
        helper
            .DragEnter(HWND(h), data, &POINT { x: p.x, y: p.y }, DROPEFFECT(e))
            .ok()?;
        Some(Self(helper))
    }
    pub unsafe fn over(&self, p: POINTL, e: u32) {
        let _ = self.0.DragOver(&POINT { x: p.x, y: p.y }, DROPEFFECT(e));
    }
    pub unsafe fn finish(self, obj: *mut c_void, p: POINTL, e: u32) {
        if let Some(data) = IDataObject::from_raw_borrowed(&obj) {
            let _ = self.0.Drop(data, &POINT { x: p.x, y: p.y }, DROPEFFECT(e));
        }
    }
    pub unsafe fn leave(self) {
        let _ = self.0.DragLeave();
    }
}
