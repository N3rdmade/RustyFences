use std::path::{Path, PathBuf};
pub const SIZES: [i32; 5] = [32, 48, 64, 96, 128];
pub fn suffix(path: &Path, ext: &str) -> bool {
    path.extension()
        .is_some_and(|s| s.eq_ignore_ascii_case(ext))
}
pub fn label_for(path: &Path, folder: bool, hide: bool) -> String {
    let name = if !folder && (hide || suffix(path, "lnk")) {
        path.file_stem()
    } else {
        path.file_name()
    };
    name.unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}
pub fn working_dir(path: &Path) -> Option<&Path> {
    if suffix(path, "exe") {
        path.parent().filter(|p| !p.as_os_str().is_empty())
    } else {
        None
    }
}
/// Whether dropping files on this file starts it with those files as its arguments: programs
/// and scripts. (A shortcut is checked by what it starts.)
pub fn takes_files(path: &Path) -> bool {
    ["exe", "com", "bat", "cmd", "vbs", "wsf", "jar", "py", "pyw"]
        .iter()
        .any(|ext| suffix(path, ext))
}
/// Files as the arguments of a command line: each in quotes, one space between.
pub fn arguments(files: &[PathBuf]) -> String {
    files
        .iter()
        .map(|f| {
            let name = f.to_string_lossy().replace('"', "");
            // A closing quote after a backslash would be read as part of the name.
            format!("\"{}\"", name.trim_end_matches('\\'))
        })
        .collect::<Vec<_>>()
        .join(" ")
}
/// Whether the shell might have a picture of this file's contents to show instead of its icon.
/// Programs, shortcuts, icons and plain settings or text files are shown by their icon alone.
/// Anything else is left to the thumbnail handlers Windows has for it.
pub fn may_have_thumbnail(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    ![
        "exe", "com", "bat", "cmd", "scr", "msi", "msp", "dll", "sys", "lnk", "url", "ico", "cur",
        "png", "ini", "cfg", "conf", "log", "txt", "json", "xml", "yml", "yaml", "toml", "md",
        "csv", "tmp", "bak", "lock", "db", "dat", "reg", "ps1", "sh", "vbs",
    ]
    .iter()
    .any(|plain| ext.eq_ignore_ascii_case(plain))
}
#[test]
fn which_files_may_have_thumbnails() {
    for yes in ["a.mp4", "C:/x/Clip.MKV", "a.jpg", "b.webp", "c.svg", "d.obj", "e.pdf", "f.docx", "g.stl"] {
        assert!(may_have_thumbnail(Path::new(yes)), "{yes}");
    }
    for no in ["a.exe", "b.LNK", "c.url", "d.ico", "e.png", "notes.txt", "noext", "Games", "x.dll", ".hidden"] {
        assert!(!may_have_thumbnail(Path::new(no)), "{no}");
    }
}
#[test]
fn programs_take_files() {
    for yes in ["a.exe", "C:/x/Tool.EXE", "run.bat", "go.CMD", "x.vbs", "a.com", "t.py"] {
        assert!(takes_files(Path::new(yes)), "{yes}");
    }
    for no in ["a.txt", "photo.png", "Games", "a.lnk", "a.url", "exe", "a.exe.txt", "a.ps1"] {
        assert!(!takes_files(Path::new(no)), "{no}");
    }
    assert_eq!(
        arguments(&[PathBuf::from(r"C:\My Files\a b.txt"), PathBuf::from(r"D:\dir\")]),
        r#""C:\My Files\a b.txt" "D:\dir""#
    );
    assert_eq!(arguments(&[PathBuf::from("we\"ird.txt")]), "\"weird.txt\"");
    assert_eq!(arguments(&[]), "");
}
#[test]
fn labels() {
    for (input, dir, hidden, expected) in [
        ("steam.exe", false, true, "steam"),
        ("steam.exe", false, false, "steam.exe"),
        ("Steam.LNK", false, false, "Steam"),
        ("Play.URL", false, true, "Play"),
        ("Games.2026", true, true, "Games.2026"),
        ("abc.tar.gz", false, true, "abc.tar"),
        (".config", false, true, ".config"),
        ("Launcher", false, true, "Launcher"),
    ] {
        assert_eq!(label_for(Path::new(input), dir, hidden), expected)
    }
}
#[test]
fn launch_folder() {
    assert_eq!(
        working_dir(Path::new("D:/My Games/steam.EXE")),
        Some(Path::new("D:/My Games"))
    );
    for s in ["Desktop/Steam.lnk", "Desktop/Game.url", "D:/file.txt"] {
        assert_eq!(working_dir(Path::new(s)), None)
    }
}
