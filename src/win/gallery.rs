use super::*;
use std::path::Path;

// The menu owns no bitmaps. Keep each preview alive until TrackPopupMenu returns.
unsafe fn preview(path: &Path) -> HBITMAP {
    const N: i32 = 52;
    let mut info: BITMAPINFO = zeroed();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = N;
    info.bmiHeader.biHeight = -N;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let dc = CreateCompatibleDC(nil());
    if dc.is_null() {
        return nil();
    }
    let mut ptr = nil();
    let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut ptr, nil(), 0);
    if !bmp.is_null() {
        let old = SelectObject(dc, bmp);
        let data = std::slice::from_raw_parts_mut(ptr.cast(), (N * N) as usize);
        data.fill(0u32);
        icons::Icon::load(path, 44).stamp(dc, data, N, 4, 4, 44);
        GdiFlush();
        SelectObject(dc, old);
    }
    DeleteDC(dc);
    bmp
}

pub unsafe fn choose(h: HWND) -> Option<PathBuf> {
    let remember = config().with_file_name("icon-folder.json");
    let mut dir: Option<PathBuf> = fs::read(&remember)
        .ok()
        .and_then(|data| serde_json::from_slice(&data).ok());
    let mut pt = zeroed();
    GetCursorPos(&mut pt);
    let mut page = 0;
    const PAGE: usize = 8;
    loop {
        let mut files = Vec::new();
        if let Some(folder) = &dir {
            if let Ok(entries) = fs::read_dir(folder) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if ["ico", "exe", "lnk"]
                        .iter()
                        .any(|ext| items::suffix(&path, ext))
                        && entry.file_type().is_ok_and(|t| t.is_file())
                    {
                        files.push(path);
                    }
                }
            }
        }
        files.sort_by_cached_key(|p| {
            p.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase()
        });
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return None;
        }
        AppendMenuW(menu, 0, 1, wide("Choose icon folder…").as_ptr());
        AppendMenuW(menu, 0, 2, wide("Browse for one icon…").as_ptr());
        let mut images = vec![];
        let pages = files.len().div_ceil(PAGE).max(1);
        page = page.min(pages - 1);
        if let Some(folder) = &dir {
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            let name = folder
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .replace('&', "&&");
            let header = if files.is_empty() {
                format!("{name}  ·  No ICO, EXE or LNK files found")
            } else {
                format!("{name}  ·  Page {} of {pages}", page + 1)
            };
            AppendMenuW(menu, MF_GRAYED, 0, wide(header).as_ptr());
        }
        for (i, path) in files.iter().skip(page * PAGE).take(PAGE).enumerate() {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .replace('&', "&&");
            AppendMenuW(menu, 0, 100 + i, wide(name).as_ptr());
            let bmp = preview(path);
            if !bmp.is_null() {
                let mut item: MENUITEMINFOW = zeroed();
                item.cbSize = size_of::<MENUITEMINFOW>() as u32;
                item.fMask = MIIM_BITMAP;
                item.hbmpItem = bmp;
                SetMenuItemInfoW(menu, 100 + i as u32, 0, &item);
                images.push(bmp);
            }
        }
        if page > 0 {
            AppendMenuW(menu, 0, 3, wide("Previous page").as_ptr());
        }
        if page + 1 < pages {
            AppendMenuW(menu, 0, 4, wide("Next page").as_ptr());
        }
        let id = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            h,
            null(),
        );
        DestroyMenu(menu);
        for bmp in images {
            DeleteObject(bmp);
        }
        match id {
            1 => {
                let folder = rusty::pick(h, "Choose icon folder", "")?;
                if let Ok(bytes) = serde_json::to_vec(&folder) {
                    let _ = fs::write(&remember, bytes);
                }
                dir = Some(folder);
                page = 0;
            }
            2 => return rusty::pick(h, "Choose icon", "*.ico;*.exe;*.lnk"),
            3 => page -= 1,
            4 => page += 1,
            100.. => return files.get(page * PAGE + id as usize - 100).cloned(),
            _ => return None,
        }
    }
}
