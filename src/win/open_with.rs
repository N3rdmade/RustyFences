// Dropping files on a program with Ctrl held starts the program with those files, like
// dropping them on it in Explorer. A shortcut counts as the program it starts.
use super::*;
use std::{cell::RefCell, path::Path};

/// What a shortcut starts: its target, the arguments it adds, and its working folder. The
/// shortcut is only read, never run.
unsafe fn link(path: &Path) -> Option<(PathBuf, String, Option<PathBuf>)> {
    use windows::{
        core::{Interface, PCWSTR},
        Win32::{
            System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ},
            UI::Shell::{IShellLinkW, ShellLink},
        },
    };
    let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
    link.cast::<IPersistFile>()
        .ok()?
        .Load(PCWSTR(wide(path).as_ptr()), STGM_READ)
        .ok()?;
    let text = |buf: &[u16]| {
        buf.iter()
            .position(|&c| c == 0)
            .map(|n| String::from_utf16_lossy(&buf[..n]))
    };
    let mut buf = [0u16; 2048];
    link.GetPath(&mut buf, nil(), 0).ok()?;
    let target = PathBuf::from(text(&buf)?);
    buf.fill(0);
    link.GetArguments(&mut buf).ok()?;
    let args = text(&buf).unwrap_or_default();
    buf.fill(0);
    let dir = link
        .GetWorkingDirectory(&mut buf)
        .ok()
        .and_then(|_| text(&buf))
        .filter(|d| !d.is_empty())
        .map(PathBuf::from);
    Some((target, args, dir))
}
thread_local! {static LAST: RefCell<Option<(PathBuf, bool)>> = const { RefCell::new(None) };}
/// Whether files dropped on `path` would be handed to a program.
pub unsafe fn accepts(path: &Path) -> bool {
    if items::takes_files(path) {
        return true;
    }
    if !items::suffix(path, "lnk") {
        return false;
    }
    // The pointer asks about the same shortcut again and again while it is over it.
    if let Some(known) = LAST.with(|l| {
        l.borrow()
            .as_ref()
            .filter(|(p, _)| p == path)
            .map(|(_, yes)| *yes)
    }) {
        return known;
    }
    let yes = link(path).is_some_and(|(target, ..)| items::takes_files(&target));
    LAST.with(|l| *l.borrow_mut() = Some((path.to_owned(), yes)));
    yes
}
/// Starts `program` with `files` as its arguments. Says so when that does not work.
pub unsafe fn start(h: HWND, program: &Path, files: &[PathBuf]) -> bool {
    let (file, mut params, dir) = if items::takes_files(program) {
        (program.to_owned(), String::new(), None)
    } else if let Some((target, args, dir)) =
        link(program).filter(|(target, ..)| items::takes_files(target))
    {
        (target, args, dir)
    } else {
        return false;
    };
    let dropped = items::arguments(files);
    if !params.is_empty() && !dropped.is_empty() {
        params.push(' ');
    }
    params.push_str(&dropped);
    let dir = dir
        .or_else(|| file.parent().map(Path::to_owned))
        .filter(|d| d.is_dir())
        .map(wide);
    let file = wide(&file);
    let params = wide(&params);
    let mut request: SHELLEXECUTEINFOW = zeroed();
    request.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    request.fMask = SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
    request.hwnd = h;
    request.lpFile = file.as_ptr();
    request.lpParameters = params.as_ptr();
    request.lpDirectory = dir.as_ref().map_or(null(), |v| v.as_ptr());
    request.nShow = SW_SHOWNORMAL;
    if ShellExecuteExW(&mut request) == 0 {
        alert(
            h,
            &format!(
                "Could not open the file with {}.",
                program.file_stem().unwrap_or_default().to_string_lossy()
            ),
        );
    }
    true
}
