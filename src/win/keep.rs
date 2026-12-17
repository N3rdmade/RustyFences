// Windows side of the shortcut store (see stash.rs).
use super::*;
use windows::{
    core::PCWSTR,
    Win32::{
        System::Com::{CoCreateInstance, CLSCTX_ALL},
        UI::Shell::{
            FileOperation, IFileOperation, IShellItem, SHCreateItemFromParsingName,
            FOFX_SHOWELEVATIONPROMPT, FOF_ALLOWUNDO,
        },
    },
};

pub fn store() -> PathBuf {
    config().with_file_name("Shortcuts")
}

unsafe fn unhide(path: &std::path::Path) {
    let name = wide(path);
    let a = GetFileAttributesW(name.as_ptr());
    if a != INVALID_FILE_ATTRIBUTES && a & FILE_ATTRIBUTE_HIDDEN != 0 {
        SetFileAttributesW(name.as_ptr(), a & !FILE_ATTRIBUTE_HIDDEN);
    }
}

unsafe fn changed(path: &std::path::Path, event: u32) {
    let name = wide(path);
    SHChangeNotify(event as i32, SHCNF_PATHW | SHCNF_FLUSHNOWAIT, name.as_ptr().cast(), null());
}

/// Returns (original, stored, original_still_to_delete).
pub unsafe fn take(h: HWND, files: &[PathBuf]) -> Vec<(PathBuf, PathBuf, bool)> {
    let links: Vec<_> = files
        .iter()
        .filter(|p| desk_items::belongs(p) && features::shortcut_file(p) && p.is_file())
        .collect();
    let public = links.iter().filter(|p| desk_items::shared(p)).count();
    // Ask before touching anything: a dialog pumps messages and could save.
    let take_public = public > 0
        && tools::confirm(h, &format!("Remove {public} shortcut(s) from the Public Desktop?\n\nThey move into RustyFences for this account and disappear for every account on this PC. Unpinning returns them to your personal desktop. Choose No to leave the desktop icons where they are."));
    let mut out = vec![];
    for from in links {
        let shared = desk_items::shared(from);
        if shared && !take_public {
            continue;
        }
        match stash::adopt(from, &store(), shared) {
            Ok(to) => {
                unhide(&to);
                if !shared {
                    changed(from, SHCNE_DELETE);
                }
                out.push((from.clone(), to, shared));
            }
            Err(e) => alert(h, &format!("{} stays on the desktop. {e}", from.display())),
        }
    }
    out
}

/// Recycle a Public Desktop original through the shell, which handles UAC.
pub unsafe fn recycle(h: HWND, path: &std::path::Path) -> bool {
    let run = || -> windows::core::Result<()> {
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        op.SetOwnerWindow(windows::Win32::Foundation::HWND(h))?;
        op.SetOperationFlags(FOF_ALLOWUNDO | FOFX_SHOWELEVATIONPROMPT)?;
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(wide(path).as_ptr()), None)?;
        op.DeleteItem(&item, None)?;
        op.PerformOperations()
    };
    run().is_ok() && !path.exists()
}

/// Called after the layout is safely on disk.
pub unsafe fn release(used: &[PathBuf]) -> Vec<(PathBuf, PathBuf)> {
    let Some(desktop) = desk_items::folder() else {
        return vec![];
    };
    // A restored backup may point at a shortcut that already went back.
    for p in used {
        stash::reclaim(p, &store(), &desktop);
    }
    let moved = stash::release(&store(), &desktop, used);
    for (_, to) in &moved {
        changed(to, SHCNE_CREATE);
    }
    moved
}

/// Move shortcuts an earlier version only hid into the store.
pub unsafe fn migrate(panels: &mut [Panel]) {
    let mut hidden = vec![];
    for p in panels.iter() {
        p.managed(&mut hidden);
    }
    hidden.retain(|p| {
        desk_items::belongs(p)
            && !desk_items::shared(p)
            && features::shortcut_file(p)
            && p.is_file()
    });
    if hidden.is_empty() {
        return;
    }
    let backup = config().with_file_name("layout-before-shortcut-store.json");
    if !backup.is_file() && fs::copy(config(), backup).is_err() {
        return;
    }
    for from in hidden {
        if let Ok(to) = stash::adopt(&from, &store(), false) {
            unhide(&to);
            changed(&from, SHCNE_DELETE);
            panels.iter_mut().for_each(|p| p.personal_shortcut(&from, &to));
        }
    }
}

/// Uninstall: put everything back and point the kept layout at the desktop.
pub unsafe fn restore_all() {
    let moved = release(&[]);
    let Some(mut panels) = fs::read(config())
        .ok()
        .and_then(|d| features::parse_layout(&d).ok())
    else {
        return;
    };
    for (from, to) in &moved {
        panels.iter_mut().for_each(|p| p.personal_shortcut(from, to));
    }
    if let Ok(data) = serde_json::to_vec_pretty(&panels) {
        let tmp = config().with_extension("tmp");
        if features::write_synced(&tmp, &data).is_ok() {
            let _ = fs::rename(tmp, config());
        }
    }
}
