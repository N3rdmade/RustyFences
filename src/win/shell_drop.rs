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
