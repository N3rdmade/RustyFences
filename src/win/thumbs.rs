// Pictures of what is in a file, in place of its icon: the same thumbnails Explorer shows for
// pictures, video, documents, 3D models and whatever else Windows has a handler for, plus SVG.
//
// Making a thumbnail can take a while (a video has to be opened) and some handlers misbehave, so
// it is never done while a fence is painting. A fence shows the file's icon at once, and the
// picture replaces it when a background thread has it. Pictures already in Windows' thumbnail
// cache are used straight away.
use super::*;
use std::{
    path::Path,
    sync::{mpsc, Arc, Mutex, OnceLock},
};

/// Posted to a fence when finished pictures are waiting for it.
pub const READY: u32 = WM_APP + 150;

struct Job {
    window: usize,
    path: PathBuf,
    n: i32,
}
struct Done {
    window: usize,
    path: PathBuf,
    n: i32,
    pixels: Vec<u32>,
}
static DONE: Mutex<Vec<Done>> = Mutex::new(Vec::new());
static ASKED: Mutex<Vec<(usize, PathBuf, i32)>> = Mutex::new(Vec::new());
static QUEUE: OnceLock<mpsc::Sender<Job>> = OnceLock::new();
const WORKERS: usize = 3;

/// Whether a file's picture should be looked for: a plain local file that is really on this PC
/// (reading a cloud placeholder would download it) and might have one.
pub unsafe fn wanted(path: &Path) -> bool {
    if !items::may_have_thumbnail(path) || path.to_string_lossy().starts_with(r"\\") {
        return false;
    }
    let a = GetFileAttributesW(wide(path).as_ptr());
    const OFFLINE: u32 = 0x1000;
    const RECALL_ON_OPEN: u32 = 0x40000;
    const RECALL_ON_DATA_ACCESS: u32 = 0x400000;
    a != INVALID_FILE_ATTRIBUTES
        && a & (FILE_ATTRIBUTE_DIRECTORY | OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) == 0
}
/// The picture if Windows already has it ready.
pub unsafe fn cached(path: &Path, n: i32) -> Option<icons::Icon> {
    if items::suffix(path, "svg") {
        return None;
    }
    icons::shell_thumbnail(path, n, true).map(icons::Icon::from_pixels)
}
/// Makes the picture in the background and tells the fence `h` when it is ready.
pub unsafe fn request(h: HWND, path: PathBuf, n: i32) {
    let window = h as usize;
    {
        let mut asked = ASKED.lock().unwrap();
        if asked.iter().any(|(w, p, k)| *w == window && *p == path && *k == n) {
            return;
        }
        asked.push((window, path.clone(), n));
    }
    let queue = QUEUE.get_or_init(|| {
        let (send, receive) = mpsc::channel::<Job>();
        let receive = Arc::new(Mutex::new(receive));
        for _ in 0..WORKERS {
            let receive = receive.clone();
            std::thread::spawn(move || worker(receive));
        }
        send
    });
    let _ = queue.send(Job { window, path, n });
}
fn worker(jobs: Arc<Mutex<mpsc::Receiver<Job>>>) {
    unsafe {
        windows_sys::Win32::System::Com::CoInitializeEx(
            null(),
            windows_sys::Win32::System::Com::COINIT_MULTITHREADED as u32,
        );
    }
    loop {
        let job = match jobs.lock().unwrap().recv() {
            Ok(job) => job,
            Err(_) => return,
        };
        let pixels = unsafe { make(&job.path, job.n) };
        ASKED
            .lock()
            .unwrap()
            .retain(|(w, p, k)| !(*w == job.window && *p == job.path && *k == job.n));
        let Some(pixels) = pixels else { continue };
        DONE.lock().unwrap().push(Done {
            window: job.window,
            path: job.path,
            n: job.n,
            pixels,
        });
        unsafe {
            if PostMessageW(job.window as HWND, READY, 0, 0) == 0 {
                // The fence is gone: nothing is waiting for these.
                DONE.lock().unwrap().retain(|d| d.window != job.window);
            }
        }
    }
}
unsafe fn make(path: &Path, n: i32) -> Option<Vec<u32>> {
    use std::io::Read;
    if items::suffix(path, "svg") {
        let mut bytes = vec![];
        fs::File::open(path).ok()?.take(1 << 20).read_to_end(&mut bytes).ok()?;
        let (pixels, w, h) = svg::render(&bytes, n.clamp(8, 1024) as u32)?;
        return Some(raster::fit_square(pixels, w, h, n as usize));
    }
    icons::shell_thumbnail(path, n, false)
}
/// Puts the pictures that have been made for fence `h` on its icons.
pub unsafe fn deliver(h: HWND) {
    let mine: Vec<Done> = {
        let mut all = DONE.lock().unwrap();
        let (mine, rest) = std::mem::take(&mut *all)
            .into_iter()
            .partition(|d| d.window == h as usize);
        *all = rest;
        mine
    };
    if mine.is_empty() {
        return;
    }
    state(h, |s| {
        for d in mine {
            // Only for the size the fence still shows, and only for a file it still holds.
            if s.cached_size == d.n && !s.p.extra.no_thumbs && s.files.contains(&d.path) {
                s.icons.insert(d.path, icons::Icon::from_pixels(d.pixels));
            }
        }
    });
    InvalidateRect(h, null(), 0);
}
