use super::*;
use std::path::Path;
fn stored() -> PathBuf {
    config().with_file_name("rustyfiles-path.txt")
}
pub(super) fn valid(path: &Path) -> bool {
    path.is_absolute()
        && path
            .file_name()
            .is_some_and(|v| v.eq_ignore_ascii_case("rustyfiles.exe"))
        && path.is_file()
}
pub fn find() -> Option<PathBuf> {
    if let Ok(s) = fs::read_to_string(stored()) {
        let p = PathBuf::from(s.trim());
        if valid(&p) {
            return Some(p);
        }
    }
    for key in ["LOCALAPPDATA", "ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(root) = std::env::var_os(key) {
            for file in [
                r"rustyfiles\current\rustyfiles.exe",
                r"rustyfiles\rustyfiles.exe",
                r"Programs\rustyfiles\rustyfiles.exe",
                r"Programs\rustyfiles\current\rustyfiles.exe",
                r"Microsoft\WindowsApps\rustyfiles.exe",
            ] {
                let p = PathBuf::from(&root).join(file);
                if valid(&p) {
                    return Some(p);
                }
            }
        }
    }
    None
}
pub unsafe fn configure(h: HWND) -> Option<PathBuf> {
    let old = find().unwrap_or_default();
    let s = tools::input(
        h,
        "Paste the full path to rustyfiles.exe and press Enter",
        &old.to_string_lossy(),
        &[],
    )?;
    let path = PathBuf::from(s.trim().trim_matches('"'));
    if !valid(&path) {
        alert(h, "Select an existing rustyfiles.exe using its full path.");
        return None;
    }
    let _ = fs::create_dir_all(config().parent()?);
    if fs::write(stored(), path.to_string_lossy().as_bytes()).is_err() {
        alert(h, "Could not save the RustyFiles location.")
    }
    Some(path)
}
unsafe fn app(h: HWND) -> Option<PathBuf> {
    if let Some(p) = find() {
        return Some(p);
    }
    if let Ok(out)=widgets::powershell("[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); Get-Process rustyfiles -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Path").output(){
 let p=PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());if valid(&p){return Some(p)}
 }
    configure(h)
}
pub unsafe fn folder(h: HWND, path: &Path) {
    if let Some(exe) = app(h) {
        if std::process::Command::new(exe).arg(path).spawn().is_err() {
            alert(
                h,
                "Could not start RustyFiles. Check the path in About & updates.",
            )
        }
    }
}
pub unsafe fn pick(h: HWND, title: &str, spec: &str) -> Option<PathBuf> {
    let exe = app(h)?;
    let folder = spec.is_empty();
    let filters = if folder {
        vec![]
    } else {
        vec![serde_json::json!({"name":title,"spec":spec})]
    };
    let request = serde_json::json!({"mode":if folder{"Folder"}else{"Open"},"multi":false,"title":title,"ok_label":if folder{"Select folder"}else{"Select"},"folder":null,"file_name":"","filters":filters,"filter_index":1,"default_ext":"","overwrite_prompt":false,"owner":h as isize,"app":"RustyFences.exe","folder_label":"","folder_from_app":false});
    let mut cmd = widgets::powershell(include_str!("picker.ps1"));
    cmd.env("RF_APP", exe)
        .env("RF_REQUEST", request.to_string());
    let task = std::thread::spawn(move || cmd.output());
    let enabled = !h.is_null() && IsWindowEnabled(h) != 0;
    if enabled {
        EnableWindow(h, 0);
    }
    let mut msg: MSG = zeroed();
    while !task.is_finished() {
        while PeekMessageW(&mut msg, nil(), 0, 0, PM_REMOVE) != 0 {
            if msg.message == WM_QUIT {
                PostQuitMessage(msg.wParam as i32);
                if enabled {
                    EnableWindow(h, 1);
                }
                return None;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        std::thread::sleep(std::time::Duration::from_millis(12))
    }
    if enabled {
        EnableWindow(h, 1);
        SetForegroundWindow(h);
    }
    match task.join() {
        Ok(Ok(out)) if out.status.success() => {
            let path = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
            if path.as_os_str().is_empty() {
                return None;
            }
            if (folder && path.is_dir()) || (!folder && path.is_file()) {
                Some(path)
            } else {
                alert(h, "The selected path is unavailable.");
                None
            }
        }
        _ => {
            alert(h,"RustyFiles could not open its picker. Check rustyfiles.exe in About & updates and use a version with --pick support.");
            None
        }
    }
}
pub fn shortcut_dir(p: &Path) -> Option<PathBuf> {
    if !p.extension().is_some_and(|v| v.eq_ignore_ascii_case("lnk")) {
        return None;
    }
    // Native shell link read: no script host, and the link is never resolved or run.
    use windows::{
        core::{Interface, PCWSTR},
        Win32::{
            System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ},
            UI::Shell::{IShellLinkW, ShellLink},
        },
    };
    let mut buf = [0u16; 1024];
    unsafe {
    let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
    let name = wide(p);
    link.cast::<IPersistFile>()
        .ok()?
        .Load(PCWSTR(name.as_ptr()), STGM_READ)
        .ok()?;
    link.GetPath(&mut buf, std::ptr::null_mut(), 0).ok()?;
    }
    let len = buf.iter().position(|c| *c == 0)?;
    let path = PathBuf::from(String::from_utf16_lossy(&buf[..len]));
    path.is_dir().then_some(path)
}
