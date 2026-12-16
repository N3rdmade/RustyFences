pub fn name(s: &str) -> &str {
    if s.is_empty() {
        "Segoe UI"
    } else {
        s
    }
}
use super::*;
use std::sync::mpsc::*;
const CATALOG: &str = include_str!("fonts.tsv");
const SOURCE: &str =
    "https://raw.githubusercontent.com/google/fonts/99c71a05dd6b9e1224bd42d3ecef52ad91f72f65/";
fn file(id: &str) -> PathBuf {
    config().with_file_name("fonts").join(format!("{id}.ttf"))
}
unsafe fn add(path: &PathBuf) -> bool {
    AddFontResourceExW(wide(path).as_ptr(), FR_PRIVATE, null()) > 0
}
pub unsafe fn restore() {
    if let Ok(entries) = fs::read_dir(config().with_file_name("fonts")) {
        for item in entries.flatten() {
            let path = item.path();
            if path.extension().is_some_and(|s| s == "ttf") {
                add(&path);
            }
        }
    }
}
unsafe extern "system" fn collect(
    f: *const LOGFONTW,
    _: *const TEXTMETRICW,
    _: u32,
    data: isize,
) -> i32 {
    let buf = &(*f).lfFaceName;
    let s = String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())]);
    if !s.starts_with('@') && !s.is_empty() {
        (*(data as *mut Vec<String>)).push(s);
    }
    1
}
#[derive(Default)]
pub struct Browser {
    pub icons: bool,
    pub web: bool,
    pub query: String,
    pub offset: usize,
    pub local: Vec<String>,
    pub entries: Vec<(String, &'static str)>,
    pub message: String,
    pending: Option<Receiver<Option<(String, PathBuf, bool)>>>,
}
impl Browser {
    pub fn pending(&self) -> bool {
        self.pending.is_some()
    }
    pub unsafe fn load(&mut self) {
        let dc = GetDC(nil());
        let mut f: LOGFONTW = zeroed();
        f.lfCharSet = DEFAULT_CHARSET;
        EnumFontFamiliesExW(
            dc,
            &f,
            Some(collect),
            &mut self.local as *mut Vec<String> as isize,
            0,
        );
        ReleaseDC(nil(), dc);
        self.local.sort_by_cached_key(|s| s.to_lowercase());
        self.local.dedup();
        self.filter()
    }
    pub fn filter(&mut self) {
        self.offset = 0;
        let q = self.query.to_lowercase();
        self.entries.clear();
        if self.web {
            for line in CATALOG.lines() {
                let family = line.split('\t').next().unwrap();
                if family.to_lowercase().contains(&q) {
                    self.entries.push((family.into(), line))
                }
            }
        } else {
            for family in &self.local {
                if family.to_lowercase().contains(&q) {
                    self.entries.push((family.clone(), ""))
                }
            }
        }
    }
    pub fn step(&mut self, dir: i32) {
        self.offset = (self.offset as i32 + dir * 5)
            .clamp(0, (self.entries.len().saturating_sub(1) / 5 * 5) as i32)
            as usize;
    }
    pub unsafe fn choose(&mut self, i: usize) -> Option<(String, bool)> {
        if self.pending.is_some() {
            return None;
        }
        let (family, line) = self.entries.get(i + self.offset)?.clone();
        if line.is_empty() || self.local.contains(&family) {
            self.message.clear();
            return Some((family, self.icons));
        }
        let mut data = line.split('\t');
        let path = data.nth(1)?;
        let hash = data.next()?;
        let size = data.next()?;
        let dest = file(hash);
        if dest.exists() && add(&dest) {
            self.local.push(family.clone());
            return Some((family, self.icons));
        }
        let (tx, rx) = channel();
        self.pending = Some(rx);
        let target = self.icons;
        self.message = format!("Downloading {family}…");
        std::thread::spawn(move || {
            let temp = dest.with_extension("part");
            let ok = fs::create_dir_all(dest.parent().unwrap()).is_ok()
                && widgets::powershell(include_str!("font.ps1"))
                    .env("RF_FONT_URL", format!("{SOURCE}{path}"))
                    .env("RF_FONT_ID", hash)
                    .env("RF_FONT_SIZE", size)
                    .env("RF_FONT_FILE", &temp)
                    .output()
                    .is_ok_and(|o| o.status.success())
                && fs::rename(&temp, &dest).is_ok();
            let _ = tx.send(ok.then_some((family, dest, target)));
        });
        None
    }
    pub unsafe fn poll(&mut self) -> Option<(String, bool)> {
        let data = match self.pending.as_ref()?.try_recv() {
            Ok(v) => v,
            Err(TryRecvError::Empty) => return None,
            Err(_) => None,
        };
        self.pending = None;
        if let Some((family, dest, target)) = data {
            if add(&dest) {
                self.local.push(family.clone());
                self.message = format!("Loaded {family} for RustyFences");
                return Some((family, target));
            }
        }
        self.message = "Font unavailable. Check your connection or try another family.".into();
        None
    }
}
