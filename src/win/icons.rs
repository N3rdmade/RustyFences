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
unsafe fn read_pixels(bmp: HBITMAP, size: i32, large: bool) -> Option<Vec<u32>> {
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
    let first = data.iter().position(|c| c >> 24 > 8)?;
    let last = data.iter().rposition(|c| c >> 24 > 8)?;
    // A jumbo Windows icon may just be a tiny resource on a padded canvas.
    if large && w > size && (last / w as usize - first / w as usize + 1) * 2 < h as usize {
        return None;
    }
    Some(raster::resize(
        data,
        w as usize,
        h as usize,
        if size == 0 { w as usize } else { size as usize },
    ))
}
unsafe fn shell_bitmap(path: *const u16, size: i32) -> Option<Art> {
    let mut obj = nil();
    if SHCreateItemFromParsingName(path, nil(), &IID, &mut obj) < 0 || obj.is_null() {
        return None;
    }
    let table = &**(obj as *const *const ImageFactory);
    let mut result = None;
    for side in [256, if size == 0 { 64 } else { size }] {
        let mut bmp = nil();
        let hr = (table.get_image)(obj, SIZE { cx: side, cy: side }, SIIGBF_ICONONLY, &mut bmp);
        if !bmp.is_null() {
            if hr >= 0 {
                result = read_pixels(bmp, size, side == 256 && size < 256).map(Art::Pixels)
            }
            DeleteObject(bmp);
        }
        if result.is_some() {
            break;
        }
    }
    (table.release)(obj);
    result
}
impl Icon {
    pub unsafe fn load(path: &Path, size: i32) -> Self {
        let folder = path.is_dir();
        let p = wide(path);
        let art = shell_bitmap(p.as_ptr(), size).unwrap_or_else(|| {
            let mut info: SHFILEINFOW = zeroed();
            SHGetFileInfoW(
                p.as_ptr(),
                0,
                &mut info,
                size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON,
            );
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
        if let Art::Pixels(src) = &self.art {
            if src.len() != (n * n) as usize || x < 0 || x + n > width {
                return;
            }
            let bottom = (dst.len() as i32 / width) - 6;
            for row in (HEADER + 6).max(y)..bottom.min(y + n) {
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
