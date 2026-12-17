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
const SOURCE: &str = "/google/fonts/99c71a05dd6b9e1224bd42d3ecef52ad91f72f65/";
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
    pending: HashMap<String, Receiver<Option<Vec<u8>>>>,
    previews: HashMap<String, Preview>,
    failed: Vec<String>,
    wanted: Option<(String, bool)>,
}
struct Preview(HANDLE, Vec<u8>);
impl Drop for Preview {
    fn drop(&mut self) {
        unsafe {
            RemoveFontMemResourceEx(self.0);
        }
    }
}
fn download(line: &'static str) -> Option<Vec<u8>> {
    use sha1::{Digest, Sha1};
    let mut parts = line.split('\t');
    let path = parts.nth(1)?;
    let hash = parts.next()?;
    let size: usize = parts.next()?.parse().ok()?;
    let bytes = updates::fetch(&format!("{SOURCE}{path}"), size as u64).ok()?;
    if bytes.len() != size {
        return None;
    }
    let digest = Sha1::new()
        .chain_update(format!("blob {size}\0"))
        .chain_update(&bytes)
        .finalize();
    (format!("{digest:x}") == hash).then_some(bytes)
}
impl Browser {
    pub fn cancel(&mut self) {
        self.wanted = None;
        self.message.clear();
    }
    pub fn pending(&self) -> bool {
        !self.pending.is_empty()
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
        self.failed.clear();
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
    pub fn ready(&self, family: &str) -> bool {
        self.previews.contains_key(family) || self.local.iter().any(|s| s == family)
    }
    pub fn loading(&self, family: &str) -> bool {
        self.pending.contains_key(family)
    }
    pub fn preload(&mut self) {
        if !self.web {
            return;
        }
        for i in 0..5 {
            if self.pending.len() >= 3 {
                break;
            }
            if let Some((family, line)) = self.entries.get(self.offset + i).cloned() {
                if !self.failed.contains(&family) {
                    self.start(family, line);
                }
            }
        }
    }
    fn start(&mut self, family: String, line: &'static str) {
        if self.ready(&family) || self.loading(&family) {
            return;
        }
        let (tx, rx) = channel();
        self.pending.insert(family, rx);
        std::thread::spawn(move || {
            let _ = tx.send(download(line));
        });
    }
    pub unsafe fn choose(&mut self, i: usize) -> Option<(String, bool)> {
        let (family, line) = self.entries.get(i + self.offset)?.clone();
        self.wanted = None;
        self.message.clear();
        if self.local.contains(&family) {
            return Some((family, self.icons));
        }
        if self.ready(&family) {
            return self.apply(family, self.icons);
        }
        self.wanted = Some((family.clone(), self.icons));
        self.message = format!("Loading {family}…");
        self.start(family, line);
        None
    }
    unsafe fn apply(&mut self, family: String, icons: bool) -> Option<(String, bool)> {
        let dest = file(
            CATALOG
                .lines()
                .find(|s| s.split('\t').next() == Some(&family))?
                .split('\t')
                .nth(2)?,
        );
        let tmp = dest.with_extension("part");
        let bytes = &self.previews.get(&family)?.1;
        if fs::create_dir_all(dest.parent()?)
            .and_then(|_| fs::write(&tmp, bytes))
            .and_then(|_| fs::rename(tmp, &dest))
            .is_err()
            || !add(&dest)
        {
            self.message = "Could not save the selected font.".into();
            return None;
        }
        self.previews.remove(&family);
        self.local.push(family.clone());
        self.message = format!("Loaded {family} for RustyFences");
        Some((family, icons))
    }
    pub unsafe fn poll(&mut self) -> Option<(String, bool)> {
        let (family, data) = self
            .pending
            .iter()
            .find_map(|(f, rx)| match rx.try_recv() {
                Ok(data) => Some((f.clone(), data)),
                Err(TryRecvError::Disconnected) => Some((f.clone(), None)),
                _ => None,
            })?;
        self.pending.remove(&family);
        let selected = self.wanted.as_ref().is_some_and(|v| v.0 == family);
        if let Some(bytes) = data {
            let mut n = 0;
            let handle =
                AddFontMemResourceEx(bytes.as_ptr().cast(), bytes.len() as u32, null(), &mut n);
            if !handle.is_null() {
                self.previews.retain(|key, _| {
                    self.entries
                        .iter()
                        .skip(self.offset)
                        .take(5)
                        .any(|v| &v.0 == key)
                });
                self.previews.insert(family.clone(), Preview(handle, bytes));
                if selected {
                    let (_, icons) = self.wanted.take()?;
                    return self.apply(family, icons);
                }
                return None;
            }
        }
        self.failed.push(family);
        if selected {
            self.wanted = None;
            self.message = "Font unavailable. Click to retry.".into();
        }
        None
    }
}
