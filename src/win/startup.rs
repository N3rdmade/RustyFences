use super::*;
use windows_sys::Win32::System::Registry::*;
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "RustyFences";
pub unsafe fn enabled() -> bool {
    let mut length = 0;
    RegGetValueW(
        HKEY_CURRENT_USER,
        wide(RUN).as_ptr(),
        wide(NAME).as_ptr(),
        RRF_RT_REG_SZ,
        nil(),
        nil(),
        &mut length,
    ) == ERROR_SUCCESS
        && length > 2
}
pub unsafe fn toggle(h: HWND) {
    let key = wide(RUN);
    let name = wide(NAME);
    let code = if enabled() {
        RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr())
    } else {
        let Ok(path) = std::env::current_exe() else {
            alert(h, "Could not locate RustyFences.");
            return;
        };
        let value = wide(format!(r#""{}" --startup"#, path.display()));
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            REG_SZ,
            value.as_ptr().cast(),
            (value.len() * 2) as u32,
        )
    };
    if code != ERROR_SUCCESS {
        alert(
            h,
            &format!(
                "Could not change Windows startup. {}",
                std::io::Error::from_raw_os_error(code as i32)
            ),
        )
    }
}
