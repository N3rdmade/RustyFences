use super::*;
use std::{ffi::c_void, path::Path};
use windows_sys::core::GUID;
// IShellItemImageFactory, from shobjidl.h. The Shell resolves the icon
// registered for the item, including any custom icon on a .lnk.
#[repr(C)]
struct ImageFactory {
    query: usize,
    add_ref: usize,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    get_image: unsafe extern "system" fn(*mut c_void, SIZE, SIIGBF, *mut HBITMAP) -> i32,
}
const IID: GUID = GUID::from_u128(0xbcc18b79_ba16_442f_80c4_8a59c30c463b);
enum Art {
    Pixels(Vec<u32>),
    Legacy(HICON),
}
pub struct Icon {
    art: Art,
    scaled: RefCell<HashMap<i32, Vec<u32>>>,
    pub folder: bool,
}
impl Drop for Icon {
    fn drop(&mut self) {
        if let Art::Legacy(i) = self.art {
            if !i.is_null() {
                unsafe {
                    DestroyIcon(i);
                }
            }
        }
    }
}
unsafe fn read_pixels(bmp: HBITMAP) -> Option<raster::IconFrame> {
    let mut meta: BITMAP = zeroed();
    if GetObjectW(
        bmp,
        size_of::<BITMAP>() as i32,
        (&mut meta as *mut BITMAP).cast(),
    ) == 0
        || meta.bmBitsPixel != 32
    {
        return None;
    }
    let (w, h) = (meta.bmWidth, meta.bmHeight);
    if !(1..=1024).contains(&w) || h != w {
        return None;
    }
    let mut info: BITMAPINFO = zeroed();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -h;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut data = vec![0u32; (w * h) as usize];
    let dc = CreateCompatibleDC(nil());
    if dc.is_null() {
        return None;
    }
    let got = GetDIBits(
        dc,
        bmp,
        0,
        h as u32,
        data.as_mut_ptr().cast(),
        &mut info,
        DIB_RGB_COLORS,
    );
    DeleteDC(dc);
    if got != h {
        return None;
    }
    raster::icon_frame(data, w as usize)
}
unsafe fn icon_frame_of(icon: HICON) -> Option<raster::IconFrame> {
    let mut info: ICONINFO = zeroed();
    if GetIconInfo(icon, &mut info) == 0 {
        return None;
    }
    let frame = if info.hbmColor.is_null() {
        None
    } else {
        read_pixels(info.hbmColor)
    };
    for bmp in [info.hbmMask, info.hbmColor] {
        if !bmp.is_null() {
            DeleteObject(bmp);
        }
    }
    frame
}
// The Jumbo, extra-large and standard large system image lists, by icon index.
unsafe fn list_frame(path: *const u16, wanted: usize) -> Option<raster::IconFrame> {
    use windows::Win32::UI::{Controls::IImageList, Shell::SHGetImageList};
    let mut info: SHFILEINFOW = zeroed();
    if SHGetFileInfoW(
        path,
        0,
        &mut info,
        size_of::<SHFILEINFOW>() as u32,
        SHGFI_SYSICONINDEX,
    ) == 0
    {
        return None;
    }
    let mut best: Option<raster::IconFrame> = None;
    for list in [4, 2, 0] {
        let Ok(images) = SHGetImageList::<IImageList>(list) else {
            continue;
        };
        let Ok(icon) = images.GetIcon(info.iIcon, 1) else {
            continue;
        };
        let frame = icon_frame_of(icon.0 as HICON);
        DestroyIcon(icon.0 as HICON);
        let Some(frame) = frame else { continue };
        let done = frame.detail >= wanted;
        if best.as_ref().is_none_or(|v| frame.detail > v.detail) {
            best = Some(frame);
        }
        if done {
            break;
        }
    }
    best
}
unsafe fn shell_bitmap(path: *const u16, size: i32) -> Option<Art> {
    let mut obj = nil();
    if SHCreateItemFromParsingName(path, nil(), &IID, &mut obj) < 0 || obj.is_null() {
        return None;
    }
    let table = &**(obj as *const *const ImageFactory);
    let requested = if size == 0 { 64 } else { size };
    let mut best: Option<raster::IconFrame> = None;
    let sizes = [256, requested, 48, 32];
    for (i, &side) in sizes.iter().enumerate() {
        if sizes[..i].contains(&side) {
            continue;
        }
        let mut bmp = nil();
        let hr = (table.get_image)(obj, SIZE { cx: side, cy: side }, SIIGBF_ICONONLY, &mut bmp);
        if bmp.is_null() {
            continue;
        }
        let candidate = if hr >= 0 { read_pixels(bmp) } else { None };
        DeleteObject(bmp);
        let Some(frame) = candidate else { continue };
        let native = !frame.padded;
        if best
            .as_ref()
            .is_none_or(|old| frame.detail > old.detail || (native && frame.detail == old.detail))
        {
            best = Some(frame);
        }
        if best
                .as_ref()
                .is_some_and(|v| v.detail >= requested as usize)
        {
            break;
        }
    }
    (table.release)(obj);
    // When the factory only has a small picture, ask the system image list. Explorer
    // draws its own desktop icons from there, so it can hold a larger resource.
    if best.as_ref().is_none_or(|v| v.detail < requested as usize) {
        if let Some(frame) = list_frame(path, requested as usize) {
            if best.as_ref().is_none_or(|v| frame.detail > v.detail) {
                best = Some(frame);
            }
        }
    }
    let f = best?;
    let n = if size == 0 { f.side } else { size as usize };
    Some(Art::Pixels(raster::resize(f.pixels, f.side, f.side, n)))
}
/// The pixels of any 32 bit bitmap, whatever its shape (up to 1024 on a side), as 0xAARRGGBB.
unsafe fn read_any(bmp: HBITMAP) -> Option<(Vec<u32>, usize, usize)> {
    let mut meta: BITMAP = zeroed();
    if GetObjectW(
        bmp,
        size_of::<BITMAP>() as i32,
        (&mut meta as *mut BITMAP).cast(),
    ) == 0
        || meta.bmBitsPixel != 32
    {
        return None;
    }
    let (w, h) = (meta.bmWidth, meta.bmHeight);
    if !(1..=1024).contains(&w) || !(1..=1024).contains(&h) {
        return None;
    }
    let mut info: BITMAPINFO = zeroed();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -h;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut data = vec![0u32; (w * h) as usize];
    let dc = CreateCompatibleDC(nil());
    if dc.is_null() {
        return None;
    }
    let got = GetDIBits(dc, bmp, 0, h as u32, data.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS);
    DeleteDC(dc);
    (got == h).then_some((data, w as usize, h as usize))
}
/// The picture the shell keeps of a file's contents (what Explorer shows in its large icon view),
/// fitted into a square of `n`. With `cached` it only looks in the thumbnail cache and answers at
/// once; without it the thumbnail handler for the file type may run, which can take a while.
pub unsafe fn shell_thumbnail(path: &Path, n: i32, cached: bool) -> Option<Vec<u32>> {
    let name = wide(path);
    let mut obj = nil();
    if SHCreateItemFromParsingName(name.as_ptr(), nil(), &IID, &mut obj) < 0 || obj.is_null() {
        return None;
    }
    let table = &**(obj as *const *const ImageFactory);
    let side = 256;
    let mut bmp = nil();
    let flags = SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK | if cached { SIIGBF_INCACHEONLY } else { 0 };
    let hr = (table.get_image)(obj, SIZE { cx: side, cy: side }, flags, &mut bmp);
    (table.release)(obj);
    if bmp.is_null() {
        return None;
    }
    let frame = if hr >= 0 { read_any(bmp) } else { None };
    DeleteObject(bmp);
    let (pixels, w, h) = frame?;
    Some(raster::fit_square(pixels, w, h, n as usize))
}
impl Icon {
    /// An icon made of finished pixels: `n` by `n` of them.
    pub fn from_pixels(pixels: Vec<u32>) -> Self {
        Self {
            folder: false,
            art: Art::Pixels(pixels),
            scaled: Default::default(),
        }
    }
    pub unsafe fn load(path: &Path, size: i32) -> Self {
        let folder = path.is_dir();
        let p = wide(path);
        let art = local_icon(path, size)
            .or_else(|| shell_bitmap(p.as_ptr(), size))
            .unwrap_or_else(|| {
                let mut info: SHFILEINFOW = zeroed();
                SHGetFileInfoW(
                    p.as_ptr(),
                    0,
                    &mut info,
                    size_of::<SHFILEINFOW>() as u32,
                    SHGFI_ICON | SHGFI_LARGEICON,
                );
                if !info.hIcon.is_null() {
                    if let Some(f) = icon_frame_of(info.hIcon) {
                        DestroyIcon(info.hIcon);
                        let n = if size == 0 { f.side } else { size as usize };
                        return Art::Pixels(raster::resize(f.pixels, f.side, f.side, n));
                    }
                }
                Art::Legacy(info.hIcon)
            });
        Self {
            folder,
            art,
            scaled: Default::default(),
        }
    }
    pub unsafe fn draw_legacy(&self, dc: HDC, x: i32, y: i32, size: i32) -> bool {
        match self.art {
            Art::Pixels(_) => true,
            Art::Legacy(i) => {
                !i.is_null() && DrawIconEx(dc, x, y, i, size, size, 0, nil(), DI_NORMAL) != 0
            }
        }
    }
    pub fn blend(&self, dst: &mut [u32], width: i32, x: i32, y: i32, n: i32) {
        self.blend_below(dst,width,x,y,n,HEADER);
    }
    pub fn blend_below(&self, dst:&mut [u32],width:i32,x:i32,y:i32,n:i32,top:i32) {
        if let Art::Pixels(src) = &self.art {
            if src.len() != (n * n) as usize || x < 0 || x + n > width {
                return;
            }
            let bottom = (dst.len() as i32 / width) - 6;
            for row in (top + 6).max(y)..bottom.min(y + n) {
                let start = (row * width + x) as usize;
                let offset = ((row - y) * n) as usize;
                for (d, &c) in dst[start..start + n as usize]
                    .iter_mut()
                    .zip(&src[offset..])
                {
                    *d = raster::composite(c, *d)
                }
            }
        }
    }
}
impl Icon {
    pub fn pixels(&self) -> Option<&[u32]> {
        match &self.art {
            Art::Pixels(p) => Some(p),
            _ => None,
        }
    }
}
impl Icon {
    pub unsafe fn stamp(&self, dc: HDC, buf: &mut [u32], w: i32, x: i32, y: i32, n: i32) {
        if let Some(src) = self.pixels() {
            let size = (src.len() as f64).sqrt() as usize;
            if size == 0 {
                return;
            }
            let mut cache = self.scaled.borrow_mut();
            let pixels = if size == n as usize {
                src
            } else {
                cache
                    .entry(n)
                    .or_insert_with(|| raster::scale_frame(src, size, size, n as usize, n as usize))
                    .as_slice()
            };
            for j in 0..n {
                for i in 0..n {
                    let (u, v) = (x + i, y + j);
                    if u < 0 || u >= w || v < 0 {
                        continue;
                    }
                    if let Some(d) = buf.get_mut((u + v * w) as usize) {
                        *d = raster::composite(pixels[(j * n + i) as usize], *d);
                    }
                }
            }
        } else {
            self.draw_legacy(dc, x, y, n);
            GdiFlush();
        }
    }
}

// Use the local artwork specified by InternetShortcut, keeping the URL as the launch path.
unsafe fn local_icon(path: &Path, size: i32) -> Option<Art> {
    use std::io::Read;
    if xbox_link(path) {
        return Some(xbox_art(size));
    }
    if items::suffix(path,"png") && path.metadata().ok()?.len()<=16*1024*1024 {
        return artwork::decode(&fs::read(path).ok()?,size).map(Art::Pixels);
    }
    let ico = if items::suffix(path, "url") {
        let mut bytes = vec![];
        fs::File::open(path)
            .ok()?
            .take(65536)
            .read_to_end(&mut bytes)
            .ok()?;
        PathBuf::from(shortcuts::icon_path(&bytes)?)
    } else if items::suffix(path, "ico") {
        path.to_owned()
    } else {
        return None;
    };
    let mut header = vec![];
    fs::File::open(&ico)
        .ok()?
        .take(4096)
        .read_to_end(&mut header)
        .ok()?;
    let native = shortcuts::ico_size(&header)?;
    let icon = LoadImageW(
        nil(),
        wide(&ico).as_ptr(),
        IMAGE_ICON,
        native,
        native,
        LR_LOADFROMFILE,
    );
    if icon.is_null() {
        return None;
    }
    if let Some(f) = icon_frame_of(icon) {
        DestroyIcon(icon);
        let n = if size == 0 { f.side } else { size as usize };
        return Some(Art::Pixels(raster::resize(f.pixels, f.side, f.side, n)));
    }
    Some(Art::Legacy(icon))
}

// The app's virtual shell item has the package artwork. A saved PIDL-only
// shortcut can instead have the generic white document icon.
fn xbox_link(path: &Path) -> bool {
    if !path.file_name().is_some_and(|s| s.eq_ignore_ascii_case("Xbox.lnk")) {
        return false;
    }
    if path == config().with_file_name("Game Launchers").join("Xbox.lnk") {
        return true;
    }
    // Alternate Start menu and desktop locations used by the Games picker.
    ["APPDATA", "ProgramData", "USERPROFILE", "PUBLIC", "OneDrive"].iter().any(|key| {
        let Some(root) = std::env::var_os(key) else { return false };
        let root = PathBuf::from(root);
        let base = match *key {
            "APPDATA" | "ProgramData" => root.join(r"Microsoft\Windows\Start Menu\Programs"),
            _ => root.join("Desktop"),
        };
        path.parent().is_some_and(|p| p == base || p == base.join("Xbox"))
    })
}

#[cfg(test)]
fn has_green(pixels: &[u32]) -> bool {
    // Ignore white/gray document tiles, transparent pixels and isolated color noise.
    let needed = (pixels.len() / 100).max(1);
    pixels.iter().filter(|&&c| {
        let g = (c >> 8) & 255;
        c >> 24 >= 96 && g > ((c >> 16) & 255) + 20 && g > (c & 255) + 20
    }).take(needed).count() == needed
}

unsafe fn xbox_art(size: i32) -> Art {
    if let Some(pixels) = artwork::decode(include_bytes!("xbox.png"), size) {
        return Art::Pixels(pixels);
    }
    shell_bitmap(wide(XBOX_ITEM).as_ptr(), size).unwrap_or(Art::Legacy(nil()))
}

#[cfg(test)]
mod xbox_tests {
    use super::*;

    #[test]
    fn recognizes_existing_launcher_without_recreating_it() {
        let dir = config().with_file_name("Game Launchers");
        assert!(xbox_link(&dir.join("Xbox.lnk")));
        assert!(!xbox_link(&dir.join("Xbox.png")));
        assert!(!xbox_link(&dir.join("Steam.lnk")));
        assert!(!xbox_link(&dir.join("Other").join("Xbox.lnk")));
    }

    #[test]
    fn rejects_white_missing_and_generic_document_images() {
        assert!(!has_green(&[0xffffffff; 256]));
        assert!(!has_green(&[0x0000ff00; 256]));
        assert!(!has_green(&[0xffdcdcdc; 256]));
        for size in [0, 32, 64, 128] {
            let Art::Pixels(p) = (unsafe { xbox_art(size) }) else { panic!() };
            let n = if size == 0 { 256 } else { size as usize };
            assert_eq!(p.len(), n*n);
            assert!(has_green(&p));
            assert_eq!(p[0], 0);
            assert_eq!(p[n*n/2 + n/2] >> 24, 255);
        }
    }
}
