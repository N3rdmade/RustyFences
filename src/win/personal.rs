// One shell batch, owned by Settings. Only explicit selections from the
// Public Desktop can move, and no shortcut target is ever opened.
use super::*;
use std::{os::windows::fs::MetadataExt, path::Path};
use windows::{
    core::{Result as WinResult, PCWSTR},
    Win32::{
        Foundation::HWND as Owner,
        System::Com::{CoCreateInstance, CLSCTX_ALL},
        UI::Shell::{
            FileOperation, IFileOperation, IShellItem, SHCreateItemFromParsingName,
            FOFX_SHOWELEVATIONPROMPT, FOF_NOCOPYSECURITYATTRIBS,
        },
    },
};

#[derive(Clone)]
pub struct Entry {
    pub source: PathBuf,
    pub selected: bool,
    pub conflict: bool,
    created: u64,
    modified: u64,
}
pub unsafe fn entries() -> Vec<Entry> {
    let (Some(public), Some(private)) = (desk_items::shared_folder(), desk_items::folder()) else {
        return vec![];
    };
    let Ok(list) = fs::read_dir(public) else {
        return vec![];
    };
    let mut result = vec![];
    for f in list.flatten() {
        let path = f.path();
        if !features::shortcut_file(&path) {
            continue;
        }
        let Ok(m) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !m.is_file()
            || m.file_attributes()
                & (FILE_ATTRIBUTE_SYSTEM | FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_HIDDEN)
                != 0
        {
            continue;
        }
        let conflict = !matches!(fs::symlink_metadata(private.join(f.file_name())), Err(e) if e.kind()==std::io::ErrorKind::NotFound);
        result.push(Entry {
            source: path,
            selected: !conflict,
            conflict,
            created: m.creation_time(),
            modified: m.last_write_time(),
        });
    }
    result.sort_by_key(|v| v.source.clone());
    result
}
unsafe fn item(p: &Path) -> WinResult<IShellItem> {
    SHCreateItemFromParsingName(PCWSTR(wide(p).as_ptr()), None)
}
unsafe fn batch(win: HWND, to: &Path, rows: &[Entry]) -> WinResult<bool> {
    let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
    op.SetOwnerWindow(Owner(win))?;
    op.SetOperationFlags(FOF_NOCOPYSECURITYATTRIBS | FOFX_SHOWELEVATIONPROMPT)?;
    let folder = item(to)?;
    for row in rows {
        let link = item(&row.source)?;
        op.MoveItem(&link, &folder, PCWSTR::null(), None)?;
    }
    op.PerformOperations()?;
    Ok(!op.GetAnyOperationsAborted()?.as_bool())
}
pub unsafe fn import(win: HWND, chosen: &[Entry]) -> String {
    let Some(to) = desk_items::folder() else {
        return "Personal Desktop unavailable.".into();
    };
    let rows: Vec<_> = entries()
        .into_iter()
        .filter(|r| {
            !r.conflict
                && chosen.iter().any(|v| {
                    v.selected
                        && v.source == r.source
                        && v.created == r.created
                        && v.modified == r.modified
                })
        })
        .collect();
    if rows.is_empty() {
        return "Nothing moved. Review the current list.".into();
    }
    let status = batch(win, &to, &rows);
    // A shell batch can complete partially before cancellation. Follow only
    // completed moves, even when PerformOperations itself returned an error.
    let mut moved = vec![];
    for row in rows {
        let path = to.join(row.source.file_name().unwrap());
        if matches!(fs::symlink_metadata(&row.source),Err(e) if e.kind()==std::io::ErrorKind::NotFound)
            && fs::symlink_metadata(&path).is_ok_and(|m| {
                m.is_file() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0
            })
        {
            moved.push((row.source, path))
        }
    }
    if !moved.is_empty() {
        let handles = WINDOWS.with(|v| v.borrow().iter().map(|e| e.0).collect::<Vec<_>>());
        for h in handles {
            state(h, |s| {
                for (from, to) in &moved {
                    s.p.personal_shortcut(from, to);
                    if let Some(original) = &mut s.saved_style {
                        original.personal_shortcut(from, to);
                    }
                    if let Some((path, _)) = &mut s.undo {
                        if path == from {
                            *path = to.clone()
                        }
                    }
                }
                s.refresh();
            });
            InvalidateRect(h, null(), 0);
        }
        if !persist_except(&[]) {
            return "Shortcuts moved. Could not save the updated pins.".into();
        }
    }
    let count = chosen.iter().filter(|v| v.selected).count();
    if moved.len() == count {
        format!("Moved {count} to your personal Desktop.")
    } else if let Err(e) = status {
        format!("Moved {} of {count}. {}", moved.len(), e.message())
    } else {
        format!(
            "Moved {} of {count}. Remaining items were skipped.",
            moved.len()
        )
    }
}
