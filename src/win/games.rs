use super::*;
use std::path::Path;

// Only probe known locations. Never enumerate whole drives or execute a candidate.
const APPS: &[(&str, &[&str], &[&str])] = &[
    ("Xbox", &[r"Xbox.lnk", r"Xbox\Xbox.lnk"], &[]),
    ("Steam", &[r"Steam\Steam.lnk", "Steam.lnk"], &[r"Steam\steam.exe"]),
    ("GOG Galaxy", &[r"GOG GALAXY\GOG GALAXY.lnk", "GOG Galaxy.lnk", r"GOG.com\GOG Galaxy.lnk"],
        &[r"GOG Galaxy\GalaxyClient.exe", r"GOG.com\GalaxyClient.exe"]),
    ("Epic Games", &["Epic Games Launcher.lnk", r"Epic Games Launcher\Epic Games Launcher.lnk"],
        &[r"Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe",
          r"Epic Games\Launcher\Portal\Binaries\Win32\EpicGamesLauncher.exe"]),
    ("Gale", &["Gale.lnk", r"Gale\Gale.lnk"], &[r"Gale\Gale.exe"]),
    ("Blizzard Battle.net", &["Battle.net.lnk", r"Battle.net\Battle.net.lnk", r"Blizzard\Battle.net.lnk"],
        &[r"Battle.net\Battle.net Launcher.exe", r"Battle.net\Battle.net.exe"]),
    ("Call of Duty", &["Call of Duty.lnk", "Call of Duty®.lnk", "Call of Duty® HQ.lnk",
        r"Steam\Call of Duty®.url", r"Steam\Call of Duty.url", r"Call of Duty\Call of Duty.lnk"],
        &[r"Call of Duty\Call of Duty Launcher.exe", r"Call of Duty\_retail_\Call of Duty Launcher.exe"]),
];

struct Choice {
    name: String,
    // None denotes the packaged Xbox app. Save its shortcut only on confirmation.
    path: Option<PathBuf>,
    checked: bool,
}

fn roots(keys: &[&str]) -> Vec<PathBuf> {
    keys.iter().filter_map(std::env::var_os).map(PathBuf::from)
        .filter(|p| p.is_absolute()).collect()
}

fn find(dirs: &[PathBuf], names: &[&str]) -> Option<PathBuf> {
    dirs.iter().flat_map(|dir| names.iter().map(move |name| dir.join(name)))
        .find(|p| p.is_file())
}

unsafe fn xbox() -> Option<windows::Win32::UI::Shell::IShellLinkW> {
    use windows::Win32::{System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
        UI::Shell::{IShellLinkW, ShellLink}};
    let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
    let app = wide(r"shell:AppsFolder\Microsoft.GamingApp_8wekyb3d8bbwe!Microsoft.Xbox.App");
    let mut pidl = nil();
    if SHParseDisplayName(app.as_ptr(), nil(), &mut pidl, 0, nil()) < 0 || pidl.is_null() {
        return None;
    }
    let result = link.SetIDList(pidl.cast());
    CoTaskMemFree(pidl.cast());
    result.ok()?;
    Some(link)
}

unsafe fn save_xbox(link: &windows::Win32::UI::Shell::IShellLinkW) -> Option<PathBuf> {
    use windows::{core::{Interface, PCWSTR}, Win32::System::Com::IPersistFile};
    let dir = config().with_file_name("Game Launchers");
    if !dir.is_absolute() { return None; }
    fs::create_dir_all(&dir).ok()?;
    let path = dir.join("Xbox.lnk");
    link.cast::<IPersistFile>().ok()?.Save(PCWSTR(wide(&path).as_ptr()), true).ok()?;
    Some(path)
}

unsafe fn browse(h: HWND) -> Option<PathBuf> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    use std::os::windows::ffi::OsStringExt;
    let mut buf = vec![0u16; 32768];
    let filter = wide("Game launchers\0*.exe;*.lnk;*.url\0");
    let title = wide("Choose a game launcher");
    let mut dialog: OPENFILENAMEW = zeroed();
    dialog.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = h;
    dialog.lpstrFilter = filter.as_ptr();
    dialog.lpstrTitle = title.as_ptr();
    dialog.lpstrFile = buf.as_mut_ptr();
    dialog.nMaxFile = buf.len() as u32;
    dialog.Flags = OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER | OFN_NODEREFERENCELINKS;
    if GetOpenFileNameW(&mut dialog) == 0 { return None; }
    let end = buf.iter().position(|&c| c == 0)?;
    let path = PathBuf::from(std::ffi::OsString::from_wide(&buf[..end]));
    path.is_file().then_some(path)
}

fn add(rows: &mut Vec<Choice>, path: PathBuf) {
    if let Some(row) = rows.iter_mut().find(|r| r.path.as_ref().is_some_and(|v| v.as_os_str().eq_ignore_ascii_case(path.as_os_str()))) {
        row.checked = true;
        return;
    }
    let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    rows.push(Choice { name, path: Some(path), checked: true });
}

pub(super) unsafe fn choose_games(h: HWND, p: &mut Panel) -> bool {
    let menus: Vec<_> = roots(&["APPDATA", "ProgramData"]).into_iter()
        .map(|d| d.join(r"Microsoft\Windows\Start Menu\Programs")).collect();
    let mut dirs = roots(&["ProgramFiles(x86)", "ProgramFiles", "ProgramW6432", "LOCALAPPDATA"]);
    dirs.extend(roots(&["LOCALAPPDATA"]).into_iter().map(|d| d.join("Programs")));
    let desktops = roots(&["USERPROFILE", "PUBLIC", "OneDrive"]).into_iter()
        .map(|d| d.join("Desktop")).collect::<Vec<_>>();
    let packaged = xbox();
    let mut rows = Vec::new();
    for &(name, links, files) in APPS {
        let path = if name == "Xbox" && packaged.is_some() {
            None
        } else {
            let Some(path) = find(&menus, links).or_else(|| find(&dirs, files))
                .or_else(|| find(&desktops, links))
                .or_else(|| (name == "Call of Duty").then(|| find(&desktops,
                    &["Call of Duty®.url", "Call of Duty.url", "Call of Duty® HQ.url"])).flatten())
                else { continue };
            Some(path)
        };
        rows.push(Choice { name: name.into(), path, checked: true });
    }
    let mut pt = zeroed();
    GetCursorPos(&mut pt);
    loop {
        let mut menu = flyout::Menu::default();
        let count = rows.iter().filter(|r| r.checked).count();
        if !rows.is_empty() {
            for (i, row) in rows.iter().enumerate() {
                menu.add(1000 + i as i32, &row.name, row.checked);
            }
            menu.divider();
        }
        menu.add(900, "Browse for launcher…", false);
        if count > 0 {
            menu.add(901, format!("Add selected ({count})"), false);
        }
        menu.add(902, "Create empty fence", false);
        menu.add(903, "Cancel", false);
        match glass::show(h, pt, menu) {
            900 => if let Some(path) = browse(h) { add(&mut rows, path); },
            901 => {
                for row in rows.into_iter().filter(|r| r.checked) {
                    let Some(path) = row.path.or_else(|| save_xbox(packaged.as_ref()?)) else {
                        alert(h, "Could not save the Xbox shortcut.");
                        continue;
                    };
                    if !p.pins.contains(&path) {
                        p.set_label(&path, &row.name);
                        p.pins.push(path);
                    }
                }
                return true;
            }
            902 => return true,
            id if id >= 1000 => if let Some(row) = rows.get_mut((id - 1000) as usize) {
                row.checked = !row.checked;
            },
            _ => return false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selecting_same_path_rechecks_instead_of_duplicating() {
        let mut rows = vec![];
        add(&mut rows, "Steam.exe".into());
        rows[0].checked = false;
        add(&mut rows, "steam.exe".into());
        assert_eq!(rows.len(), 1);
        assert!(rows[0].checked);
    }

    #[test]
    fn lookup_skips_missing_candidates_and_directories() {
        let file = std::env::current_exe().unwrap();
        let root = file.parent().unwrap().to_owned();
        let name = file.file_name().unwrap().to_str().unwrap();
        assert_eq!(find(&[root.clone()], &[".", "absent.exe"]), None);
        assert_eq!(find(&[root], &[".", name]), Some(file));
    }
}
