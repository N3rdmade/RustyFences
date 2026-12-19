// Which desktop icons lie inside a rectangle drawn on the screen.
//
// Only questions the shell answers by its documented interfaces: the desktop's folder view lists
// its items and where it shows them. Nothing is read from or written into the shell's memory.
use super::*;

/// Icon cell size when the list view does not say.
const CELL: (i32, i32) = (75, 75);
const LAYOUT: &str = "rustyfiles.DesktopCover";

unsafe fn rusty_icons(b: Box2) -> Vec<PathBuf> {
    let middle = POINT {
        x: (b.0 + b.2) / 2,
        y: (b.1 + b.3) / 2,
    };
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(MonitorFromPoint(middle, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
        return vec![];
    }
    let (a, w) = (mi.rcMonitor, mi.rcWork);
    let file = tools::layout_file();
    let Some(bytes) = fs::metadata(&file)
        .ok()
        .filter(|m| m.len() < 4 * 1024 * 1024)
        .and_then(|_| fs::read(file).ok())
    else {
        return vec![];
    };
    let ids = shortcuts::shortcuts_in(
        &bytes,
        (a.right - a.left, a.bottom - a.top),
        w.right - w.left,
        (b.0 - w.left, b.1 - w.top, b.2 - w.left, b.3 - w.top),
    );
    ids.iter()
        .filter_map(|id| {
            let folder = match id.get(..2)? {
                "u:" => desk_items::folder()?,
                "p:" => desk_items::shared_folder()?,
                _ => return None,
            };
            Some(folder.join(&id[2..]))
        })
        .filter(|p| desk_items::belongs(p) && p.exists())
        .collect()
}

unsafe fn shell_icons(b: Box2) -> Option<Vec<PathBuf>> {
    use windows::{
        core::{Interface, VARIANT},
        Win32::{
            Foundation::HWND as Window,
            System::Com::{CoCreateInstance, CoTaskMemFree, IServiceProvider, CLSCTX_ALL},
            UI::Shell::{
                Common::{ITEMIDLIST, STRRET}, IEnumIDList, IFolderView, IShellBrowser, IShellFolder,
                IShellWindows, ShellWindows, StrRetToBufW, SHGDN_FORPARSING, SVGIO_ALLVIEW,
                SWC_DESKTOP, SWFO_NEEDDISPATCH, SID_STopLevelBrowser,
            },
        },
    };
    let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL).ok()?;
    let mut found = 0;
    let desktop = windows
        .FindWindowSW(
            &VARIANT::from(CSIDL_DESKTOP as i32),
            &VARIANT::default(),
            SWC_DESKTOP,
            &mut found,
            SWFO_NEEDDISPATCH,
        )
        .ok()?;
    let browser: IShellBrowser = desktop
        .cast::<IServiceProvider>()
        .ok()?
        .QueryService(&SID_STopLevelBrowser)
        .ok()?;
    let view = browser.QueryActiveShellView().ok()?;
    let items: IFolderView = view.cast().ok()?;
    let folder: IShellFolder = items.GetFolder().ok()?;
    let list: IEnumIDList = items.Items(SVGIO_ALLVIEW).ok()?;
    // Positions are in the list view's own client space.
    let Window(frame) = view.GetWindow().ok()?;
    let frame: HWND = frame.cast();
    let lv = FindWindowExW(frame, nil(), wide("SysListView32").as_ptr(), null());
    if lv.is_null() {
        return None;
    }
    let mut origin = POINT { x: 0, y: 0 };
    ClientToScreen(lv, &mut origin);
    let mut spacing = 0;
    let known = SendMessageTimeoutW(
        lv,
        windows_sys::Win32::UI::Controls::LVM_GETITEMSPACING,
        0,
        0,
        SMTO_ABORTIFHUNG,
        100,
        &mut spacing,
    ) != 0;
    let cell = if known && spacing != 0 {
        (
            (spacing & 0xffff) as i32,
            ((spacing >> 16) & 0xffff) as i32,
        )
    } else {
        CELL
    };
    let mut icons = vec![];
    for _ in 0..4096 {
        let mut id = [std::ptr::null_mut::<ITEMIDLIST>(); 1];
        let mut got = 0;
        if list.Next(&mut id, Some(&mut got)).is_err() || got == 0 {
            break;
        }
        let pidl = id[0];
        let place = items.GetItemPosition(pidl);
        let mut name: STRRET = zeroed();
        let mut buf = [0u16; 1024];
        let path = folder
            .GetDisplayNameOf(pidl, SHGDN_FORPARSING, &mut name)
            .ok()
            .and_then(|_| StrRetToBufW(&mut name, Some(pidl), &mut buf).ok())
            .and_then(|_| buf.iter().position(|c| *c == 0))
            .map(|n| PathBuf::from(String::from_utf16_lossy(&buf[..n])));
        CoTaskMemFree(Some(pidl.cast()));
        if let (Ok(at), Some(path)) = (place, path) {
            // Everything else on the desktop (This PC, the Recycle Bin) is not a file.
            if desk_items::belongs(&path) {
                icons.push((path, (origin.x + at.x, origin.y + at.y)));
            }
        }
    }
    Some(shortcuts::within((b.0, b.1, b.2, b.3), cell, &icons))
}

/// The files of the desktop icons inside `b`, in the order the desktop lists them. Nothing when
/// the shell does not answer.
pub unsafe fn inside(b: Box2) -> Vec<PathBuf> {
    let middle = POINT {
        x: (b.0 + b.2) / 2,
        y: (b.1 + b.3) / 2,
    };
    let cover = tools::surface(middle);
    if !cover.is_null() && !GetPropW(cover, wide(LAYOUT).as_ptr()).is_null() {
        return rusty_icons(b);
    }
    shell_icons(b).unwrap_or_default()
}
