use std::path::Path;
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
