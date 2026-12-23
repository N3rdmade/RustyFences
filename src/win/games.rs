use super::*;

// Only probe known locations. Never enumerate whole drives or execute a candidate.
pub(in crate::win) const APPS: &[(&str, &[&str], &[&str])] = &[
    ("Xbox", &[r"Xbox.lnk", r"Xbox\Xbox.lnk"], &[]),
    ("Steam", &[r"Steam\Steam.lnk", "Steam.lnk"], &[r"Steam\steam.exe"]),
    ("GOG Galaxy", &[r"GOG GALAXY\GOG GALAXY.lnk", "GOG Galaxy.lnk", r"GOG.com\GOG Galaxy.lnk"],
        &[r"GOG Galaxy\GalaxyClient.exe", r"GOG.com\GalaxyClient.exe"]),
    ("Epic Games", &["Epic Games Launcher.lnk", r"Epic Games Launcher\Epic Games Launcher.lnk"],
        &[r"Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe",
          r"Epic Games\Launcher\Portal\Binaries\Win32\EpicGamesLauncher.exe"]),
    ("Humble App", &["Humble App.lnk",r"Humble App\Humble App.lnk"], &[r"Humble App\Humble App.exe"]),
    ("Call of Duty HQ", &["Call of Duty.lnk","Call of Duty HQ.lnk"], &[r"Call of Duty\cod.exe"]),
    ("REDlauncher", &["REDlauncher.lnk"], &[r"CD Projekt Red\REDlauncher\REDlauncher.exe"]),
    ("Wargaming Game Center", &["Wargaming Game Center.lnk",r"Wargaming.net\Game Center.lnk"], &[r"Wargaming.net\GameCenter\wgc.exe"]),
    ("Arc", &["Arc.lnk",r"Arc\Arc.lnk"], &[r"Arc\Arc.exe"]),
    ("Glyph", &["Glyph.lnk",r"Glyph\Glyph.lnk"], &[r"Glyph\GlyphClient.exe"]),
    ("IndieGala", &["IndieGala.lnk"], &[r"IndieGala\IndieGala.exe"]),
    ("Gale", &["Gale.lnk", r"Gale\Gale.lnk"], &[r"Gale\Gale.exe"]),
    ("Blizzard Battle.net", &["Battle.net.lnk", r"Battle.net\Battle.net.lnk", r"Blizzard\Battle.net.lnk"],
        &[r"Battle.net\Battle.net Launcher.exe", r"Battle.net\Battle.net.exe"]),
    ("Vortex", &["Vortex.lnk", r"Vortex\Vortex.lnk", r"Nexus Mods\Vortex.lnk"],
        &[r"Black Tree Gaming Ltd\Vortex\Vortex.exe", r"Vortex\Vortex.exe"]),
    ("EA app", &["EA.lnk", "EA app.lnk", r"EA\EA.lnk", r"Electronic Arts\EA.lnk"],
        &[r"Electronic Arts\EA Desktop\EA Desktop\EALauncher.exe", r"Electronic Arts\EA Desktop\EA Desktop\EADesktop.exe"]),
    ("Ubisoft Connect", &["Ubisoft Connect.lnk", r"Ubisoft\Ubisoft Connect.lnk", r"Ubisoft\Ubisoft Connect\Ubisoft Connect.lnk"],
        &[r"Ubisoft\Ubisoft Game Launcher\UbisoftConnect.exe", r"Ubisoft\Ubisoft Game Launcher\upc.exe"]),
    ("Rockstar Games", &["Rockstar Games Launcher.lnk", r"Rockstar Games\Rockstar Games Launcher.lnk"],
        &[r"Rockstar Games\Launcher\Launcher.exe"]),
    ("Riot Client", &["Riot Client.lnk", r"Riot Games\Riot Client.lnk"],
        &[r"Riot Games\Riot Client\RiotClientServices.exe"]),
    ("Playnite", &["Playnite.lnk", r"Playnite\Playnite.lnk"],
        &[r"Playnite\Playnite.DesktopApp.exe"]),
    ("Heroic Games Launcher", &["Heroic Games Launcher.lnk", "Heroic.lnk", r"Heroic Games Launcher\Heroic Games Launcher.lnk"],
        &[r"heroic\Heroic.exe", r"Heroic Games Launcher\Heroic.exe"]),
    ("CurseForge", &["CurseForge.lnk", r"Overwolf\CurseForge.lnk", r"CurseForge\CurseForge.lnk"],
        &[r"CurseForge Windows\CurseForge.exe", r"CurseForge\CurseForge.exe"]),
    ("Mod Organizer 2", &["Mod Organizer 2.lnk", r"Mod Organizer 2\Mod Organizer 2.lnk"],
        &[r"Mod Organizer 2\ModOrganizer.exe"]),
    ("itch.io", &["itch.lnk", r"itch\itch.lnk"], &[r"itch\itch.exe"]),
    ("Amazon Games", &["Amazon Games.lnk", r"Amazon Games\Amazon Games.lnk"],
        &[r"Amazon Games\App\Amazon Games.exe"]),
    ("EA Origin", &["Origin.lnk", r"Origin\Origin.lnk"], &[r"Origin\Origin.exe"]),
    ("Prism Launcher", &["Prism Launcher.lnk", r"Prism Launcher\Prism Launcher.lnk"],
        &[r"PrismLauncher\prismlauncher.exe", r"Prism Launcher\prismlauncher.exe"]),
    ("Modrinth App", &["Modrinth App.lnk", r"Modrinth App\Modrinth App.lnk"],
        &[r"Modrinth App\Modrinth App.exe"]),
    ("HoYoPlay", &["HoYoPlay.lnk", r"HoYoPlay\HoYoPlay.lnk"], &[r"HoYoPlay\launcher.exe"]),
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
    let app = wide(XBOX_ITEM);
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

// Resolve one known launcher only on demand. Do not enumerate drives or
// interpret the text in a user-created tab as a Windows command.
pub(in crate::win) unsafe fn installed(name:&str)->Option<PathBuf> {
    let &(app,links,files)=APPS.iter().find(|row|row.0.eq_ignore_ascii_case(name))?;
    if app=="Steam" {
        if let Some(path)=steam_exe(){return Some(path)}
    }
    let menus:Vec<_>=roots(&["APPDATA","ProgramData"]).into_iter()
        .map(|d|d.join(r"Microsoft\Windows\Start Menu\Programs")).collect();
    let mut dirs=roots(&["ProgramFiles(x86)","ProgramFiles","ProgramW6432","LOCALAPPDATA"]);
    dirs.extend(roots(&["LOCALAPPDATA"]).into_iter().map(|d|d.join("Programs")));
    find(&menus,links).or_else(||find(&dirs,files))
        .or_else(||if app=="Riot Client"{
            find(&system_root(),&[r"Riot Games\Riot Client\RiotClientServices.exe"])
        }else{None})
        .or_else(||{
            let desktops=[desk_items::folder(),desk_items::shared_folder()]
                .into_iter().flatten().collect::<Vec<_>>();
            find(&desktops,links)
        })
}

// The packaged Xbox app is a shell item, with no portable executable path.
pub(in crate::win) unsafe fn open_xbox(h:HWND)->bool{
    let mut pidl=nil();
    if SHParseDisplayName(wide(XBOX_ITEM).as_ptr(),nil(),&mut pidl,0,nil())<0 || pidl.is_null(){
        return false
    }
    let mut req:SHELLEXECUTEINFOW=zeroed();
    req.cbSize=size_of::<SHELLEXECUTEINFOW>() as u32;
    req.hwnd=h;
    req.fMask=SEE_MASK_IDLIST|SEE_MASK_NOASYNC|SEE_MASK_FLAG_NO_UI;
    req.lpIDList=pidl.cast();
    req.nShow=SW_SHOWNORMAL;
    let opened=ShellExecuteExW(&mut req)!=0;
    CoTaskMemFree(pidl.cast());
    opened
}

pub(in crate::win) fn usable_launcher(p:&std::path::Path)->bool{
    p.is_absolute() && (items::suffix(p,"exe") || items::suffix(p,"lnk")) && p.is_file()
}
pub(in crate::win) unsafe fn choose_app(h:HWND)->Option<PathBuf>{
    pick(h,"Launcher app or shortcut\0*.exe;*.lnk\0").filter(|p|usable_launcher(p))
}
unsafe fn browse(h: HWND) -> Option<PathBuf> {
    pick(h,"Game launchers\0*.exe;*.lnk;*.url\0")
}
unsafe fn pick(h: HWND, pattern:&str) -> Option<PathBuf> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    use std::os::windows::ffi::OsStringExt;
    let mut buf = vec![0u16; 32768];
    let filter = wide(pattern);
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
    let desktops = [desk_items::folder(), desk_items::shared_folder()].into_iter().flatten().collect::<Vec<_>>();
    let packaged = xbox();
    let mut rows = Vec::new();
    for &(name, links, files) in APPS {
        let path = if name == "Xbox" && packaged.is_some() {
            None
        } else {
            let Some(path) = find(&menus, links).or_else(|| find(&dirs, files))
                .or_else(|| find(&desktops, links))
                .or_else(|| match name {
                    "Steam" => steam_exe(),
                    "Riot Client" => find(&system_root(), &[r"Riot Games\Riot Client\RiotClientServices.exe"]),
                    _ => None,
                })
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

fn system_root() -> Vec<PathBuf> {
    std::env::var_os("SystemDrive").map(|mut drive| {
        drive.push("\\");
        PathBuf::from(drive)
    }).filter(|p| p.is_absolute()).into_iter().collect()
}

unsafe fn steam_exe() -> Option<PathBuf> {
    use windows_sys::Win32::System::Registry::*;
    let mut buf = [0u16; 2048];
    let mut bytes = std::mem::size_of_val(&buf) as u32;
    if RegGetValueW(HKEY_CURRENT_USER, wide(r"Software\Valve\Steam").as_ptr(),
        wide("SteamExe").as_ptr(), RRF_RT_REG_SZ, nil(), buf.as_mut_ptr().cast(), &mut bytes) == 0 {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let p = PathBuf::from(String::from_utf16_lossy(&buf[..end]).replace('/', "\\"));
        if p.is_absolute() && p.file_name().is_some_and(|s| s.eq_ignore_ascii_case("steam.exe")) && p.is_file() {
            return Some(p);
        }
    }
    find(&roots(&["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"]), &[r"Steam\steam.exe"])
}

pub(super) unsafe fn steam_icon(h: HWND) -> Option<PathBuf> {
    let menus = roots(&["APPDATA", "ProgramData"]).into_iter()
        .map(|d| d.join(r"Microsoft\Windows\Start Menu\Programs")).collect::<Vec<_>>();
    let desktops = [desk_items::folder(), desk_items::shared_folder()].into_iter().flatten().collect::<Vec<_>>();
    steam_exe().or_else(|| find(&menus, &[r"Steam\Steam.lnk", "Steam.lnk"]))
        .or_else(|| find(&desktops, &["Steam.lnk"]))
        .or_else(|| {
            alert(h, "Steam wasn't found. Choose Steam.exe or its shortcut for the fence icon.");
            browse(h)
        })
}

fn steam_uri(value: &str) -> bool {
    let value = value.trim().trim_matches('"');
    value.get(..8).is_some_and(|s| s.eq_ignore_ascii_case("steam://"))
        && !value[8..].trim().is_empty()
}

fn steam_url(bytes: &[u8]) -> bool {
    // Legacy ANSI icon paths can contain non-UTF8 bytes. Only the URL key matters.
    let text = if let Some(data) = bytes.strip_prefix(&[255, 254]) {
        String::from_utf16_lossy(&data.chunks_exact(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]])).collect::<Vec<_>>())
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    };
    let mut section = false;
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if line.starts_with('[') {
            section = line.eq_ignore_ascii_case("[InternetShortcut]");
        } else if section {
            if let Some((key, value)) = line.split_once('=') {
                if key.trim().eq_ignore_ascii_case("URL") {
                    return steam_uri(value);
                }
            }
        }
    }
    false
}

fn steam_args(args: &str) -> bool {
    let mut parts = args.split_whitespace();
    match parts.next() {
        Some(s) if s.eq_ignore_ascii_case("-applaunch") =>
            parts.next().is_some_and(|id| id.parse::<u32>().is_ok_and(|n| n > 0)),
        Some(s) => steam_uri(s),
        None => false,
    }
}

// Read a Windows shortcut without resolving it or starting its target.
pub(in crate::win) unsafe fn link_info(path: &std::path::Path) -> Option<(String,String)> {
    use windows::{core::{Interface, PCWSTR}, Win32::{
        System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ},
        UI::Shell::{IShellLinkW, ShellLink},
    }};
    let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
    link.cast::<IPersistFile>().ok()?.Load(PCWSTR(wide(path).as_ptr()), STGM_READ).ok()?;
    let mut buf = [0u16; 2048];
    link.GetPath(&mut buf, nil(), 0).ok()?;
    let target = String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0)?]);
    buf.fill(0);
    if link.GetArguments(&mut buf).is_err(){buf.fill(0);}
    Some((target,String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0)?])))
}

unsafe fn steam_link(path: &std::path::Path) -> Option<bool> {
    let (target,args)=link_info(path)?;
    if steam_uri(&target) { return Some(true); }
    Some(std::path::Path::new(&target).file_name()?.eq_ignore_ascii_case("steam.exe") && steam_args(&args))
}

unsafe fn steam_file(path: &std::path::Path) -> bool {
    use std::io::Read;
    if items::suffix(path, "lnk") {
        return steam_link(path) == Some(true);
    }
    if !items::suffix(path, "url") { return false; }
    let Ok(file) = fs::File::open(path) else { return false };
    let mut data = Vec::new();
    file.take(65536).read_to_end(&mut data).is_ok() && steam_url(&data)
}

pub(crate) unsafe fn collect_steam(h: HWND) {
    let current = state(h, |s| s.files.clone());
    let mut found = Vec::new();
    for dir in [desk_items::folder(), desk_items::shared_folder()].into_iter().flatten() {
        let Ok(entries) = fs::read_dir(dir) else { continue };
        for entry in entries.flatten() {
            let p = entry.path();
            if entry.file_type().is_ok_and(|t| t.is_file())
                && !current.contains(&p) && !found.contains(&p) && steam_file(&p) {
                found.push(p);
            }
        }
    }
    if found.is_empty() {
        alert(h, "No new Steam shortcuts were found on the desktop.");
        return;
    }
    found.sort_by_cached_key(|p| p.file_name().unwrap_or_default().to_string_lossy().to_lowercase());
    // Reuse the normal desktop drop workflow, including Public Desktop confirmation
    // and restoring stored shortcuts when their last pin is removed.
    drops::apply_drop(h, POINT { x: 0, y: 0 }, found, None);
}

#[test]
fn steam_desktop_urls() {
    let link = "[InternetShortcut]\r\nURL=steam://rungameid/1867240\r\n";
    assert!(steam_url(link.as_bytes()));
    let wide: Vec<u8> = "\u{feff}".encode_utf16().chain(link.encode_utf16()).flat_map(u16::to_le_bytes).collect();
    assert!(steam_url(&wide));
    assert!(steam_url(b"\xef\xbb\xbf[internetshortcut]\nIconFile=\xff\n URL = STEAM://open/library"));
    for bad in ["[Other]\nURL=steam://run/4", "[InternetShortcut]\nURL=https://example.com/steam://run/4",
        "[InternetShortcut]\nIconFile=steam://foo", "[InternetShortcut]\nURL=steam://"] {
        assert!(!steam_url(bad.as_bytes()));
    }
    assert!(steam_args("-applaunch 1867240 -windowed"));
    assert!(steam_args("\"steam://run/12\""));
    assert!(!steam_args(""));
    assert!(!steam_args("-applaunch invalid"));
}

#[test]
fn launcher_catalog_is_unique() {
    for (i, (name, links, files)) in APPS.iter().enumerate() {
        assert!(!APPS[..i].iter().any(|row| row.0 == *name));
        assert!(links.iter().all(|l| l.ends_with(".lnk")));
        assert!(files.iter().all(|l| l.ends_with(".exe")));
    }
}

#[test]
fn custom_names_are_never_interpreted_as_launcher_commands(){
    for name in ["steam://rungameid/123","Launcher.exe","https://example.com","Xbox extra",""] {
        assert!(unsafe{installed(name)}.is_none());
    }
    let folder=std::env::temp_dir().join(format!("RustyGamepad-test-{}",std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    for name in ["App.lnk","App.EXE","Other.txt","Other.cmd"]{
        let path=folder.join(name);
        fs::write(&path,[]).unwrap();
        assert_eq!(usable_launcher(&path),name.starts_with("App"));
        fs::remove_file(&path).unwrap();
        assert!(!usable_launcher(&path));
    }
    fs::remove_dir(&folder).unwrap();
}
