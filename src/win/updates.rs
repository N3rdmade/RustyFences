use super::*;
pub unsafe fn website(h: HWND) {
    let url = "https://github.com/N3rdmade/RustyFences/blob/main/SECURITY.md";
    if ShellExecuteW(
        h,
        wide("open").as_ptr(),
        wide(url).as_ptr(),
        null(),
        null(),
        SW_SHOWNORMAL,
    ) as isize
        <= 32
    {
        alert(h, url)
    }
}
