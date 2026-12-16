use super::style::*;
use super::*;
use std::cell::Cell;
use windows_sys::Win32::System::Registry::*;
thread_local! {
static CACHE:Cell<Sources>=Cell::new(Sources::default());
static LAST:Cell<u64>=const{Cell::new(0)};
}
pub fn current() -> Sources {
    CACHE.with(Cell::get)
}
unsafe fn setting(key: &str, name: &str) -> Option<u32> {
    let mut data = 0u32;
    let mut length = 4;
    (RegGetValueW(
        HKEY_CURRENT_USER,
        wide(key).as_ptr(),
        wide(name).as_ptr(),
        RRF_RT_REG_DWORD,
        nil(),
        (&mut data as *mut u32).cast(),
        &mut length,
    ) == 0)
        .then_some(data)
}
fn read(path: &std::path::Path) -> Option<toml::Value> {
    if fs::metadata(path).ok()?.len() > 2_097_152 {
        return None;
    }
    let data = fs::read(path).ok()?;
    let s = if data.starts_with(&[0xff, 0xfe]) {
        String::from_utf16(
            &data[2..]
                .chunks_exact(2)
                .map(|x| u16::from_le_bytes([x[0], x[1]]))
                .collect::<Vec<_>>(),
        )
        .ok()?
    } else {
        String::from_utf8(data).ok()?
    };
    s.trim_start_matches('\u{feff}').parse().ok()
}
pub unsafe fn poll(force: bool) {
    let now = GetTickCount64();
    if !force && LAST.with(|t| now.saturating_sub(t.get()) < 3000) {
        return;
    }
    LAST.with(|t| t.set(now));
    let key = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    let light = setting(key, "AppsUseLightTheme") == Some(1);
    let transparent = setting(key, "EnableTransparency") != Some(0);
    let accent = setting(r"Software\Microsoft\Windows\DWM", "AccentColor")
        .map(rgb)
        .unwrap_or(0x4da5ff);
    let win = windows(light, accent, transparent);
    let dir = std::env::var_os("RUSTYFILES_CONFIG_DIR")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            config()
                .parent()
                .unwrap()
                .parent()
                .unwrap()
                .join("rustyfiles")
        });
    let rf = read(&dir.join("settings.toml")).map(|settings| {
        let custom = settings
            .get("theme_folder")
            .and_then(|v| v.as_str())
            .filter(|s| safe_name(s))
            .and_then(|name| read(&dir.join("themes").join(name).join("theme.toml")));
        rusty(win, &settings, custom.as_ref())
    });
    let next = Sources {
        windows: win,
        rusty: rf,
    };
    if CACHE.with(|cell| cell.replace(next)) != next {
        let all = WINDOWS.with(|v| {
            v.borrow()
                .iter()
                .filter(|(_, s)| s.p.opt.source != 0)
                .map(|(k, _)| *k)
                .collect::<Vec<_>>()
        });
        for hwnd in all {
            InvalidateRect(hwnd, null(), 0);
        }
    }
}
