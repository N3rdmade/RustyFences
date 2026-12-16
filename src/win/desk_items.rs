use super::*;
use std::{os::windows::fs::MetadataExt, path::Path};
pub unsafe fn folder() -> Option<PathBuf> {
    let mut buf = [0; 260];
    if SHGetFolderPathW(
        nil(),
        CSIDL_DESKTOPDIRECTORY as i32,
        nil(),
        0,
        buf.as_mut_ptr(),
    ) != 0
    {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(
        &buf[..buf.iter().position(|x| *x == 0)?],
    )))
}
pub unsafe fn belongs(path: &Path) -> bool {
    path.is_absolute()
        && path
            .file_name()
            .is_some_and(|v| !v.eq_ignore_ascii_case("desktop.ini"))
        && folder().is_some_and(|d| {
            path.parent()
                .is_some_and(|p| p.as_os_str().eq_ignore_ascii_case(d.as_os_str()))
        })
}
fn info(path: &Path) -> Option<(u64, u32)> {
    let m = fs::symlink_metadata(path).ok()?;
    Some((m.creation_time(), m.file_attributes()))
}
unsafe fn visibility(path: &Path, attrs: u32, hide: bool) -> bool {
    let bits = if hide {
        (attrs & !FILE_ATTRIBUTE_NORMAL) | FILE_ATTRIBUTE_HIDDEN
    } else {
        attrs & !FILE_ATTRIBUTE_HIDDEN
    };
    let name = wide(path);
    if SetFileAttributesW(
        name.as_ptr(),
        if bits == 0 {
            FILE_ATTRIBUTE_NORMAL
        } else {
            bits
        },
    ) == 0
    {
        return false;
    }
    SHChangeNotify(
        SHCNE_UPDATEITEM as i32,
        SHCNF_PATHW | SHCNF_FLUSHNOWAIT,
        name.as_ptr().cast(),
        null(),
    );
    true
}
// Journal only items we hid. Never clear a pre-existing Hidden bit or touch a replacement file.
pub unsafe fn reconcile(exit: bool) {
    let journal = config().with_file_name("desktop-visibility.json");
    let mut wanted = vec![];
    if !exit {
        WINDOWS.with(|v| {
            for (_, s) in v.borrow().iter() {
                s.saved_style.as_ref().unwrap_or(&s.p).managed(&mut wanted)
            }
        });
    }
    if wanted.is_empty() && !journal.exists() {
        return;
    }
    let old: Vec<(PathBuf, u64)> = match fs::read(&journal) {
        Ok(b) => match serde_json::from_slice(&b) {
            Ok(v) => v,
            Err(_) => return,
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![],
        Err(_) => return,
    };
    let mut next = vec![];
    let mut hide = vec![];
    for (path, birth) in &old {
        if !belongs(path) {
            continue;
        }
        let Some((created, a)) = info(path) else {
            if !matches!(fs::symlink_metadata(path),Err(e) if e.kind()==std::io::ErrorKind::NotFound)
            {
                next.push((path.clone(), *birth))
            }
            continue;
        };
        if created != *birth || a & FILE_ATTRIBUTE_HIDDEN == 0 {
            continue;
        }
        if wanted.contains(path) || !visibility(path, a, false) {
            next.push((path.clone(), *birth));
        }
    }
    for path in wanted {
        if !belongs(&path) {
            continue;
        }
        if let Some((birth, a)) = info(&path) {
            if a & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) == 0
                && !old.iter().any(|(k, t)| k == &path && *t != birth)
            {
                next.push((path.clone(), birth));
                hide.push((path, birth));
            }
        }
    }
    if next != old {
        let tmp = journal.with_extension("tmp");
        if features::write_synced(&tmp, &serde_json::to_vec(&next).unwrap())
            .and_then(|_| fs::rename(tmp, &journal))
            .is_err()
        {
            alert(
                nil(),
                "Could not save desktop visibility. New pins remain visible.",
            );
            return;
        }
    }
    for (path, birth) in hide {
        if let Some((created, a)) = info(&path) {
            if created == birth && !visibility(&path, a, true) {
                alert(
                    nil(),
                    "Pinned the item, but Windows could not hide its desktop icon.",
                )
            }
        }
    }
}
pub unsafe fn chain(path: PathBuf) {
    if !path.exists() || !path.is_absolute() {
        return;
    }
    let mut p = Panel::default();
    p.extra.chain = true;
    p.extra.trigger = Some(path.clone());
    p.size = 64;
    p.title = items::label_for(&path, path.is_dir(), true);
    if path.is_dir() {
        p.folder = Some(path)
    } else if let Some(dir) = rusty::shortcut_dir(&path) {
        p.folder = Some(dir)
    } else {
        p.pins.push(path)
    }
    let mut pt = zeroed();
    GetCursorPos(&mut pt);
    let a = work(&rect(pt.x, pt.y, pt.x + 1, pt.y + 1));
    let (w, b) = chain::dimensions(&p);
    p.x = if pt.x + w + 32 < a.2 {
        pt.x + 28
    } else {
        pt.x - w - 28
    }
    .max(a.0);
    p.y = (pt.y - b / 2).clamp(a.1, (a.3 - b).max(a.1));
    tools::reveal();
    create(p);
    save()
}
pub unsafe fn send(h: HWND, path: &Path) {
    use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
    let data = wide(path);
    let msg = COPYDATASTRUCT {
        dwData: 0x5246434c,
        cbData: (data.len() * 2) as u32,
        lpData: data.as_ptr() as _,
    };
    let mut result = 0;
    if SendMessageTimeoutW(
        h,
        WM_COPYDATA,
        0,
        &msg as *const _ as isize,
        SMTO_ABORTIFHUNG,
        4000,
        &mut result,
    ) == 0
        || result == 0
    {
        alert(nil(), "Could not create the ChainLink. Please try again.")
    }
}
pub unsafe fn receive(l: isize) -> isize {
    if l == 0 {
        return 0;
    }
    let msg = &*(l as *const windows_sys::Win32::System::DataExchange::COPYDATASTRUCT);
    if msg.dwData != 0x5246434c
        || msg.lpData.is_null()
        || msg.cbData % 2 != 0
        || !(4..=65536).contains(&msg.cbData)
    {
        return 0;
    }
    let v = std::slice::from_raw_parts(msg.lpData.cast::<u16>(), msg.cbData as usize / 2);
    if v.last() != Some(&0) || v[..v.len() - 1].contains(&0) {
        return 0;
    }
    let Ok(name) = String::from_utf16(&v[..v.len() - 1]) else {
        return 0;
    };
    let path = PathBuf::from(name);
    if !path.is_absolute() {
        return 0;
    }
    REQUESTS.with(|q| q.borrow_mut().push(path));
    PostThreadMessageW(GetCurrentThreadId(), REQUEST, 0, 0);
    1
}
pub const REQUEST: u32 = WM_APP + 145;
thread_local! {pub static REQUESTS:RefCell<Vec<PathBuf>>=const{RefCell::new(Vec::new())};}
