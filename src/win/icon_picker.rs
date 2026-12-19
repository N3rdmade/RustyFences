// The icon picker: a window for choosing the icon of anything, with two tabs.
//
//   Saved icons    the pictures in the person's icon folder, filtered by file name as they type
//   Steam games    icons for a game, searched by name with typos allowed. They come from
//                  SteamGridDB (community icons, needs the person's own free key) and from
//                  Steam itself (store art, no key). SteamDB has no public interface.
//
// The choice is saved as a PNG in the icon library. Everything that waits on the network or on
// the disk runs on worker threads. They never touch the window: they put results in a queue
// and post one wake-up message, and the window reads the queue.
use super::*;
use crate::{
    sgdb,
    steam::{self, grid, Fit, Game},
};
use std::{
    cell::RefCell,
    collections::VecDeque,
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

pub enum Pick {
    Icon(PathBuf),
    Cancel,
}

const CLASS: &str = "RustyFencesIconPicker";
const WAKE: u32 = WM_APP + 7;
/// Games listed at most for one search.
const LOOK: usize = 6;
const WORKERS: usize = 4;
const SEARCH_TIMER: usize = 1;
/// Pictures listed at most from a folder.
const FILES: usize = 240;
/// Community icons shown for the shortcut's own game, for the best match, and for the rest.
const OWN_ICONS: usize = 30;
const BEST_ICONS: usize = 24;
const OTHER_ICONS: usize = 6;
const BACK: u32 = 0x1b1b1e;
const CARD: u32 = 0x272729;
const WELL: u32 = 0x1f1f21;
const PANEL: u32 = 0x353537;
const TEXT: u32 = 0xf1f5fb;
const DIM: u32 = 0xb4b4bb;
const BLUE: u32 = 0x79cbff;

// ---------------------------------------------------------------- the Steam game behind a shortcut

/// The Steam game a shortcut starts, or `None` if it is something else.
pub unsafe fn game_of(path: &Path) -> Option<u32> {
    use std::io::Read;
    if items::suffix(path, "url") {
        let mut data = Vec::new();
        fs::File::open(path)
            .ok()?
            .take(65536)
            .read_to_end(&mut data)
            .ok()?;
        return steam::appid_from_url_file(&data);
    }
    if !items::suffix(path, "lnk") {
        return None;
    }
    use windows::{
        core::{Interface, PCWSTR},
        Win32::{
            System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ},
            UI::Shell::{IShellLinkW, ShellLink},
        },
    };
    // Read the shortcut without following it or starting anything.
    let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
    link.cast::<IPersistFile>()
        .ok()?
        .Load(PCWSTR(wide(path).as_ptr()), STGM_READ)
        .ok()?;
    let mut buf = [0u16; 2048];
    link.GetPath(&mut buf, nil(), 0).ok()?;
    let target = String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0)?]);
    if let Some(id) = steam::appid_from_uri(&target) {
        return Some(id);
    }
    if !Path::new(&target)
        .file_name()?
        .eq_ignore_ascii_case("steam.exe")
    {
        return None;
    }
    buf.fill(0);
    link.GetArguments(&mut buf).ok()?;
    steam::appid_from_args(&String::from_utf16_lossy(
        &buf[..buf.iter().position(|&c| c == 0)?],
    ))
}

// ---------------------------------------------------------------- the key

fn key_file() -> PathBuf {
    config().with_file_name("steamgriddb.key")
}
/// The SteamGridDB key the person saved, if there is a usable one.
fn saved_key() -> Option<String> {
    sgdb::valid_key(&fs::read_to_string(key_file()).ok()?)
}
unsafe fn clipboard_text(win: HWND) -> Option<String> {
    use windows_sys::Win32::System::{
        DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard},
        Memory::{GlobalLock, GlobalUnlock},
    };
    if OpenClipboard(win) == 0 {
        return None;
    }
    let mut text = None;
    // 13 is plain Unicode text.
    let data = GetClipboardData(13);
    if !data.is_null() {
        let p = GlobalLock(data).cast::<u16>();
        if !p.is_null() {
            let mut n = 0;
            while n < 512 && *p.add(n) != 0 {
                n += 1;
            }
            text = Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, n)));
            GlobalUnlock(data);
        }
    }
    CloseClipboard();
    text
}

// ---------------------------------------------------------------- work done off the window thread

/// What a row of pictures belongs to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Key {
    /// A game on Steam, by app id.
    Steam(u32),
    /// A game on SteamGridDB, by its own id.
    Grid(u32),
    /// The icon folder.
    Folder,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Saved,
    Steam,
}
enum Verdict {
    Good,
    Bad,
    Offline,
}
enum Task {
    Search {
        gen: usize,
        term: String,
        grid: bool,
    },
    /// The SteamGridDB game behind a Steam app.
    Resolve {
        appid: u32,
    },
    /// Whether SteamGridDB accepts a key.
    Verify {
        key: String,
    },
    /// The list of community icons of a game.
    Icons {
        gen: usize,
        key: Key,
        target: sgdb::Target,
    },
    /// The icon from the game's Steam community page.
    Community {
        gen: usize,
        appid: u32,
    },
    Art {
        gen: usize,
        key: Key,
        order: usize,
        label: String,
        sources: Vec<(String, String)>,
        fit: Fit,
    },
    Local {
        gen: usize,
        order: usize,
        label: String,
        path: PathBuf,
    },
}
impl Task {
    /// Tasks for the game the shortcut starts have generation 0 and outlive every search.
    fn gen(&self) -> usize {
        match self {
            Task::Resolve { .. } | Task::Verify { .. } => 0,
            Task::Search { gen, .. }
            | Task::Icons { gen, .. }
            | Task::Community { gen, .. }
            | Task::Art { gen, .. }
            | Task::Local { gen, .. } => *gen,
        }
    }
}
enum Event {
    Found {
        gen: usize,
        grid: bool,
        games: Vec<Game>,
        ok: bool,
        denied: bool,
    },
    Resolved {
        appid: u32,
        game: Option<Game>,
    },
    Verified {
        key: String,
        verdict: Verdict,
    },
    Listed {
        gen: usize,
        key: Key,
        icons: Vec<sgdb::Icon>,
        denied: bool,
    },
    Tile {
        gen: usize,
        key: Key,
        order: usize,
        label: String,
        icon: Option<Vec<u32>>,
        path: Option<PathBuf>,
    },
}
#[derive(Default)]
struct Queue {
    gen: usize,
    closed: bool,
    tasks: VecDeque<Task>,
    events: Vec<Event>,
}
struct Hub {
    queue: Mutex<Queue>,
    key: Mutex<Option<String>>,
    window: isize,
}
impl Hub {
    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(|e| e.into_inner())
    }
}
/// Downloads from Steam or SteamGridDB, and from nowhere else. The key goes only to the
/// SteamGridDB interface, never along a redirect to somewhere else.
fn fetch(host: &str, path: &str, limit: u64, key: Option<&str>) -> Result<Vec<u8>, net::Failure> {
    let (mut host, mut path) = (host.to_owned(), path.to_owned());
    // A server sometimes answers with "it moved". Follow that a couple of times, but only to
    // another address on the list.
    for _ in 0..3 {
        if !(steam::allowed(&host, &path) || sgdb::allowed(&host, &path)) {
            return Err(net::Failure::Network);
        }
        let headers = match key {
            Some(key) if host == sgdb::HOST => {
                format!("Authorization: Bearer {key}\r\nAccept: application/json\r\n")
            }
            _ => String::new(),
        };
        match net::get_with(&host, &path, limit, false, &headers) {
            Err(net::Failure::Moved(to)) => {
                (host, path) = steam::resolve(&host, &to).ok_or(net::Failure::Network)?;
            }
            other => return other,
        }
    }
    Err(net::Failure::Network)
}
fn first_picture(sources: &[(String, String)], fit: Fit) -> Option<Vec<u32>> {
    sources.iter().find_map(|(host, path)| {
        let bytes = fetch(host, path, 12 * 1024 * 1024, None).ok()?;
        steam::picture(&bytes, fit)
    })
}
fn run(task: Task, key: Option<String>) -> Event {
    let key = key.as_deref();
    match task {
        Task::Search { gen, term, grid } => {
            let reply = if grid {
                fetch(sgdb::HOST, &sgdb::search_path(&term), 1 << 20, key)
            } else {
                fetch("store.steampowered.com", &steam::search_path(&term), 1 << 20, None)
            };
            let denied = matches!(reply, Err(net::Failure::Denied));
            Event::Found {
                gen,
                grid,
                ok: reply.is_ok(),
                denied,
                games: reply
                    .map(|v| if grid { sgdb::parse_games(&v) } else { steam::parse_search(&v) })
                    .unwrap_or_default(),
            }
        }
        Task::Resolve { appid } => Event::Resolved {
            appid,
            game: fetch(sgdb::HOST, &sgdb::game_path(appid), 1 << 20, key)
                .ok()
                .and_then(|v| sgdb::parse_game(&v)),
        },
        Task::Verify { key } => {
            let verdict = match fetch(sgdb::HOST, &sgdb::search_path("halo"), 1 << 20, Some(&key)) {
                Ok(_) => Verdict::Good,
                Err(net::Failure::Denied) => Verdict::Bad,
                Err(_) => Verdict::Offline,
            };
            Event::Verified { key, verdict }
        }
        Task::Icons { gen, key: row, target } => {
            let reply = fetch(sgdb::HOST, &sgdb::icons_path(target), 4 << 20, key);
            Event::Listed {
                gen,
                key: row,
                denied: matches!(reply, Err(net::Failure::Denied)),
                icons: reply.map(|v| sgdb::parse_icons(&v)).unwrap_or_default(),
            }
        }
        Task::Community { gen, appid } => {
            let icon = fetch("steamcommunity.com", &steam::hub_path(appid), 3 << 20, None)
                .ok()
                .and_then(|page| steam::community_icon(&page, appid))
                .and_then(|hash| first_picture(&steam::icon_sources(appid, &hash), Fit::Fill(0.5)));
            Event::Tile {
                gen,
                key: Key::Steam(appid),
                order: 1000,
                label: "Steam icon".into(),
                icon,
                path: None,
            }
        }
        Task::Art {
            gen,
            key: row,
            order,
            label,
            sources,
            fit,
        } => Event::Tile {
            gen,
            key: row,
            order,
            label,
            icon: first_picture(&sources, fit),
            path: None,
        },
        Task::Local {
            gen,
            order,
            label,
            path,
        } => {
            let icon = fs::metadata(&path)
                .ok()
                .filter(|m| m.len() <= 8 * 1024 * 1024)
                .and_then(|_| fs::read(&path).ok())
                .and_then(|bytes| steam::picture(&bytes, Fit::Whole));
            Event::Tile {
                gen,
                key: Key::Folder,
                order,
                label,
                icon,
                path: Some(path),
            }
        }
    }
}
fn worker(hub: Arc<Hub>) {
    loop {
        let task = {
            let mut q = hub.lock();
            if q.closed {
                return;
            }
            let current = q.gen;
            loop {
                match q.tasks.pop_front() {
                    Some(t) if t.gen() == 0 || t.gen() == current => break Some(t),
                    Some(_) => continue,
                    None => break None,
                }
            }
        };
        let Some(task) = task else {
            std::thread::sleep(Duration::from_millis(30));
            continue;
        };
        let key = hub.key.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let event = run(task, key);
        let mut q = hub.lock();
        if q.closed {
            return;
        }
        q.events.push(event);
        drop(q);
        unsafe {
            PostMessageW(hub.window as HWND, WAKE, 0, 0);
        }
    }
}

// ---------------------------------------------------------------- the pictures in a folder

fn is_hashed(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    name.len() == 68 && name.ends_with(".png") && name.bytes().take(64).all(|v| v.is_ascii_hexdigit())
}
fn list_icons(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .take(5000)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.path())
        .filter(|p| items::suffix(p, "png") || items::suffix(p, "ico"))
        .collect();
    files.sort_by_cached_key(|p| {
        p.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
    });
    files
}
fn caption(path: &Path, index: usize) -> String {
    if is_hashed(path) {
        return format!("Saved icon {}", index + 1);
    }
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    if stem.chars().count() > 16 {
        format!("{}…", stem.chars().take(15).collect::<String>())
    } else {
        stem.into_owned()
    }
}

// ---------------------------------------------------------------- what the window shows

struct Tile {
    order: usize,
    label: String,
    thumb: Vec<u32>,
    /// The finished icon, for pictures from the internet. Folder pictures are read again when
    /// chosen, which keeps hundreds of them cheap to list.
    icon: Option<Vec<u32>>,
    path: Option<PathBuf>,
}
struct Row {
    key: Key,
    name: String,
    tiles: Vec<Tile>,
    /// Pictures still being fetched.
    pending: usize,
    /// Community icons known about but not fetched yet, with their place in the list.
    spare: VecDeque<(usize, sgdb::Icon)>,
    /// Community icons fetched so far, or being fetched.
    asked: usize,
}
impl Row {
    fn new(key: Key, name: String, pending: usize) -> Self {
        Row {
            key,
            name,
            tiles: vec![],
            pending,
            spare: VecDeque::new(),
            asked: 0,
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Button {
    Tab(Tab),
    Browse,
    Folder,
    Library,
    GetKey,
    PasteKey,
    Cancel,
    Use,
}
struct Ui {
    window: HWND,
    edit: HWND,
    hub: Arc<Hub>,
    tab: Tab,
    /// The Steam game the shortcut starts, the name its file gave it, and the same game on
    /// SteamGridDB once that is known.
    own: Option<u32>,
    own_text: String,
    own_grid: Option<u32>,
    own_listed: bool,
    /// The SteamGridDB key, whether SteamGridDB refused it, and whether SteamGridDB could not
    /// be reached (Steam's own pictures are shown instead).
    key: Option<String>,
    key_bad: bool,
    use_store: bool,
    gen: usize,
    // The Steam tab.
    typed: String,
    found: Vec<Game>,
    found_grid: bool,
    queries_left: usize,
    queries_failed: usize,
    // The Saved icons tab.
    filter: String,
    dir: PathBuf,
    files: Vec<PathBuf>,
    rows: Vec<Row>,
    shown: Vec<Key>,
    scroll: i32,
    hot: Option<(usize, usize)>,
    hot_button: Option<Button>,
    picked: Option<(Key, usize)>,
    /// A line under the pictures about the search, and a line on top about what was just done.
    message: String,
    notice: String,
    result: Option<Pick>,
}
thread_local! {static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };}
/// Runs `f` on the picker, unless it is not there or already busy (a window message that
/// arrives while the picker is being changed is simply dropped).
fn with_ui<R>(f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    UI.with(|u| u.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}
fn queue_art(q: &mut Queue, gen: usize, appid: u32) -> usize {
    q.tasks.push_back(Task::Community { gen, appid });
    for (i, v) in steam::VARIANTS.iter().enumerate() {
        q.tasks.push_back(Task::Art {
            gen,
            key: Key::Steam(appid),
            order: 1001 + i,
            label: v.label.to_owned(),
            sources: steam::art_sources(appid, v.files),
            fit: v.fit,
        });
    }
    1 + steam::VARIANTS.len()
}
impl Ui {
    fn buttons(&self) -> Vec<(Button, RECT, &'static str)> {
        let (w, h) = (grid::WIDTH, grid::HEIGHT);
        let (top, bottom) = (h - 48, h - 16);
        let mut all = vec![
            (Button::Tab(Tab::Saved), rect(20, 12, 170, 44), "Saved icons"),
            (Button::Tab(Tab::Steam), rect(176, 12, 346, 44), "Steam games"),
            (Button::Browse, rect(20, top, 180, bottom), "Browse for a file…"),
        ];
        match self.tab {
            Tab::Saved => {
                all.push((Button::Folder, rect(190, top, 360, bottom), "Choose icon folder…"));
                all.push((Button::Library, rect(370, top, 500, bottom), "Icon library"));
            }
            Tab::Steam if self.grid_key().is_none() => {
                all.push((Button::GetKey, rect(190, top, 390, bottom), "Get a free key…"));
                all.push((Button::PasteKey, rect(400, top, 540, bottom), "Paste key"));
            }
            Tab::Steam => {
                all.push((Button::PasteKey, rect(190, top, 350, bottom), "Paste new key"));
            }
        }
        all.push((Button::Cancel, rect(w - 300, top, w - 200, bottom), "Cancel"));
        all.push((Button::Use, rect(w - 190, top, w - 20, bottom), "Use this icon"));
        all
    }
    fn button_at(&self, x: i32, y: i32) -> Option<Button> {
        self.buttons()
            .into_iter()
            .find(|(_, r, _)| (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y))
            .map(|v| v.0)
    }
    /// The key, if SteamGridDB may be asked.
    fn grid_key(&self) -> Option<&str> {
        self.key.as_deref().filter(|_| !self.key_bad)
    }
    fn grid_mode(&self) -> bool {
        self.grid_key().is_some() && !self.use_store
    }
    fn own_key(&self) -> Option<Key> {
        self.own.map(Key::Steam)
    }
    fn row(&mut self, key: Key) -> Option<&mut Row> {
        self.rows.iter_mut().find(|r| r.key == key)
    }
    fn shows_own(&self) -> bool {
        let typed = steam::normalize(&self.typed);
        self.own.is_some() && (typed.is_empty() || typed == steam::normalize(&self.own_text))
    }
    /// The row for the game the shortcut starts, fetched before anything else.
    fn start_own(&mut self) {
        let Some(id) = self.own else { return };
        let mut pending = 0;
        let listed = self.grid_key().is_some();
        {
            let mut q = self.hub.lock();
            if listed {
                q.tasks.push_back(Task::Icons {
                    gen: 0,
                    key: Key::Steam(id),
                    target: sgdb::Target::Steam(id),
                });
                q.tasks.push_back(Task::Resolve { appid: id });
                pending += 1;
            }
            pending += queue_art(&mut q, 0, id);
        }
        self.own_listed = listed;
        self.rows
            .push(Row::new(Key::Steam(id), self.own_text.clone(), pending));
    }
    /// A game found in Steam's store, with Steam's own pictures.
    fn start_store_row(&mut self, id: u32, name: String) {
        if self.rows.iter().any(|r| r.key == Key::Steam(id)) {
            return;
        }
        let pending = queue_art(&mut self.hub.lock(), self.gen, id);
        self.rows.push(Row::new(Key::Steam(id), name, pending));
    }
    /// A game found on SteamGridDB, with its community icons.
    fn start_grid_row(&mut self, id: u32, name: String) {
        if self.rows.iter().any(|r| r.key == Key::Grid(id)) {
            return;
        }
        self.hub.lock().tasks.push_back(Task::Icons {
            gen: self.gen,
            key: Key::Grid(id),
            target: sgdb::Target::Game(id),
        });
        self.rows.push(Row::new(Key::Grid(id), name, 1));
    }
    /// How many community icons a row is worth: the shortcut's own game most, then the best
    /// match, then the rest.
    fn icons_for(&self, key: Key) -> usize {
        if Some(key) == self.own_key() {
            OWN_ICONS
        } else if self.shown.first() == Some(&key) {
            BEST_ICONS
        } else {
            OTHER_ICONS
        }
    }
    /// Fetches more of the community icons of the rows that are on show.
    fn top_up(&mut self) {
        let wanted: Vec<(Key, usize)> = self.shown.iter().map(|&k| (k, self.icons_for(k))).collect();
        for (key, cap) in wanted {
            let gen = if Some(key) == self.own_key() { 0 } else { self.gen };
            let Some(row) = self.rows.iter_mut().find(|r| r.key == key) else {
                continue;
            };
            let mut q = self.hub.lock();
            while row.asked < cap {
                let Some((order, icon)) = row.spare.pop_front() else {
                    break;
                };
                q.tasks.push_back(Task::Art {
                    gen,
                    key,
                    order,
                    label: icon.label,
                    sources: icon.sources,
                    fit: Fit::Whole,
                });
                row.pending += 1;
                row.asked += 1;
            }
        }
    }
    /// Searches Steam for what is typed. The game the shortcut starts keeps its pictures.
    fn search(&mut self, text: &str) {
        self.typed = text.trim().to_owned();
        self.gen += 1;
        self.found.clear();
        self.queries_failed = 0;
        let own = self.own_key();
        self.rows.retain(|r| Some(r.key) == own);
        self.found_grid = self.grid_mode();
        let terms = steam::queries(&self.typed);
        self.queries_left = terms.len();
        {
            let mut q = self.hub.lock();
            q.gen = self.gen;
            q.tasks.retain(|t| t.gen() == 0);
            for term in terms {
                q.tasks.push_back(Task::Search {
                    gen: self.gen,
                    term,
                    grid: self.found_grid,
                });
            }
        }
        self.scroll = 0;
        self.rebuild();
    }
    /// Works out which games to list, best match first, from what has been found so far.
    fn rebuild(&mut self) {
        let ranked = steam::rank(&self.typed, self.found.clone(), LOOK);
        let own = self.own_key();
        let mut shown: Vec<Key> = vec![];
        if self.shows_own() {
            shown.extend(own);
        }
        for g in ranked {
            let own_game = if self.found_grid { self.own_grid } else { self.own };
            if let (Some(k), true) = (own, Some(g.id) == own_game) {
                // The game the shortcut starts, found again under Steam's or the site's name.
                if let Some(row) = self.row(k) {
                    row.name = g.name.clone();
                }
                if !shown.contains(&k) {
                    shown.push(k);
                }
                continue;
            }
            if self.found_grid {
                self.start_grid_row(g.id, g.name);
                shown.push(Key::Grid(g.id));
            } else {
                self.start_store_row(g.id, g.name);
                shown.push(Key::Steam(g.id));
            }
        }
        self.shown = shown;
        if !self.shown.iter().any(|k| Some(*k) == self.picked.map(|p| p.0)) {
            self.picked = None;
        }
        self.hot = None;
        self.scroll = grid::clamp(self.scroll, &self.slots());
        self.top_up();
        let site = if self.found_grid { "SteamGridDB" } else { "Steam" };
        self.message = if self.typed.is_empty() {
            "Type a game name to search.".into()
        } else if self.queries_left > 0 && self.shown.is_empty() {
            format!("Searching {site}…")
        } else if self.queries_left == 0
            && self.queries_failed > 0
            && self.found.is_empty()
            && self.queries_failed >= steam::queries(&self.typed).len()
        {
            format!("Could not reach {site}. Check your connection and try again.")
        } else if self.queries_left == 0 && self.shown.is_empty() {
            "No games found. Try fewer letters.".into()
        } else {
            String::new()
        };
    }
    /// Lists the pictures in the icon folder whose names fit what is typed.
    fn refresh_local(&mut self) {
        self.gen += 1;
        {
            let mut q = self.hub.lock();
            q.gen = self.gen;
            q.tasks.retain(|t| t.gen() == 0);
        }
        let own = self.own_key();
        self.rows.retain(|r| Some(r.key) == own);
        let words: Vec<String> = steam::normalize(&self.filter)
            .split(' ')
            .filter(|w| !w.is_empty())
            .map(str::to_owned)
            .collect();
        let fits = |p: &Path| {
            words.is_empty()
                || (!is_hashed(p) && {
                    let name = steam::normalize(&p.file_stem().unwrap_or_default().to_string_lossy());
                    words.iter().all(|w| name.contains(w.as_str()))
                })
        };
        let matching: Vec<(usize, &PathBuf)> = self
            .files
            .iter()
            .enumerate()
            .filter(|(_, p)| fits(p))
            .collect();
        let total = matching.len();
        let chosen: Vec<(usize, PathBuf, String)> = matching
            .into_iter()
            .take(FILES)
            .map(|(i, p)| (i, p.clone(), caption(p, i)))
            .collect();
        {
            let mut q = self.hub.lock();
            for (order, (_, path, label)) in chosen.iter().cloned().enumerate() {
                q.tasks.push_back(Task::Local {
                    gen: self.gen,
                    order,
                    label,
                    path,
                });
            }
        }
        let folder = if self.dir == gallery::library() {
            "Saved icons".to_owned()
        } else {
            self.dir
                .file_name()
                .map_or_else(|| self.dir.display().to_string(), |n| n.to_string_lossy().into_owned())
        };
        self.rows.push(Row::new(
            Key::Folder,
            format!("{folder}   ·   {total} icon{}", if total == 1 { "" } else { "s" }),
            chosen.len(),
        ));
        self.shown = vec![Key::Folder];
        if !self.shown.iter().any(|k| Some(*k) == self.picked.map(|p| p.0)) {
            self.picked = None;
        }
        self.hot = None;
        self.scroll = 0;
        self.message = if self.files.is_empty() {
            "There are no PNG or ICO icons in this folder. Choose another folder, or browse for a file.".into()
        } else if total == 0 {
            "No icons have that name.".into()
        } else if total > FILES {
            format!("Showing the first {FILES}. Type to narrow it down.")
        } else {
            String::new()
        };
    }
    fn on_event(&mut self, event: Event) {
        match event {
            Event::Found { gen, grid, games, ok, denied } => {
                if gen != self.gen || self.tab != Tab::Steam {
                    return;
                }
                if denied && grid {
                    // SteamGridDB does not take the key. Steam's own pictures instead.
                    self.key_bad = true;
                    self.own_listed = false;
                    self.notice = "SteamGridDB did not accept your key. Choose Paste key with a new one.".into();
                    let typed = self.typed.clone();
                    self.search(&typed);
                    return;
                }
                self.queries_left = self.queries_left.saturating_sub(1);
                self.queries_failed += usize::from(!ok);
                self.found.extend(games);
                if grid
                    && self.queries_left == 0
                    && self.found.is_empty()
                    && self.queries_failed >= steam::queries(&self.typed).len()
                {
                    // SteamGridDB could not be reached at all.
                    self.use_store = true;
                    self.notice = "SteamGridDB could not be reached, so Steam's own pictures are shown.".into();
                    let typed = self.typed.clone();
                    self.search(&typed);
                    return;
                }
                self.rebuild();
            }
            Event::Resolved { appid, game } => {
                if self.own != Some(appid) {
                    return;
                }
                if let Some(game) = game {
                    self.own_grid = Some(game.id);
                    if let Some(row) = self.row(Key::Steam(appid)) {
                        row.name = game.name;
                    }
                    if self.tab == Tab::Steam {
                        self.rebuild();
                    }
                }
            }
            Event::Verified { key, verdict } => match verdict {
                Verdict::Good => {
                    if fs::write(key_file(), &key).is_err() {
                        self.notice = "The key works, but it could not be saved.".into();
                    } else {
                        self.notice = "Key saved. Community icons from SteamGridDB are on.".into();
                    }
                    *self.hub.key.lock().unwrap_or_else(|e| e.into_inner()) = Some(key.clone());
                    self.key = Some(key);
                    self.key_bad = false;
                    self.use_store = false;
                    if let (Some(id), false) = (self.own, self.own_listed) {
                        let mut q = self.hub.lock();
                        q.tasks.push_back(Task::Icons {
                            gen: 0,
                            key: Key::Steam(id),
                            target: sgdb::Target::Steam(id),
                        });
                        q.tasks.push_back(Task::Resolve { appid: id });
                        drop(q);
                        self.own_listed = true;
                        if let Some(row) = self.row(Key::Steam(id)) {
                            row.pending += 1;
                        }
                    }
                    if self.tab == Tab::Steam {
                        let typed = self.typed.clone();
                        self.search(&typed);
                    }
                }
                Verdict::Bad => self.notice = "SteamGridDB did not accept that key.".into(),
                Verdict::Offline => self.notice = "Could not reach SteamGridDB to check the key.".into(),
            },
            Event::Listed { gen, key, icons, denied } => {
                if gen != 0 && gen != self.gen {
                    return;
                }
                if denied && !self.key_bad {
                    self.key_bad = true;
                    self.own_listed = false;
                    self.notice = "SteamGridDB did not accept your key. Choose Paste key with a new one.".into();
                    if self.tab == Tab::Steam {
                        let typed = self.typed.clone();
                        self.search(&typed);
                    }
                    return;
                }
                let Some(row) = self.row(key) else { return };
                row.pending = row.pending.saturating_sub(1);
                row.spare.extend(icons.into_iter().enumerate());
                self.top_up();
            }
            Event::Tile { gen, key, order, label, icon, path } => {
                if gen != 0 && gen != self.gen {
                    return;
                }
                let Some(row) = self.row(key) else { return };
                row.pending = row.pending.saturating_sub(1);
                if let Some(icon) = icon {
                    let thumb = raster::scale_frame(
                        &icon,
                        steam::SIDE,
                        steam::SIDE,
                        grid::THUMB as usize,
                        grid::THUMB as usize,
                    );
                    if !row.tiles.iter().any(|t| t.order == order) {
                        let at = row.tiles.partition_point(|t| t.order < order);
                        let keep = path.is_none().then_some(icon);
                        row.tiles.insert(at, Tile { order, label, thumb, icon: keep, path });
                    }
                }
            }
        }
    }
    /// Places each row needs, and the pictures in each, for the rows on show.
    fn slots(&self) -> Vec<usize> {
        self.shown
            .iter()
            .map(|k| {
                self.rows.iter().find(|r| r.key == *k).map_or(1, |r| {
                    r.tiles.len() + usize::from(r.pending > 0 || r.tiles.is_empty())
                })
            })
            .collect()
    }
    fn counts(&self) -> Vec<usize> {
        self.shown
            .iter()
            .map(|k| self.rows.iter().find(|r| r.key == *k).map_or(0, |r| r.tiles.len()))
            .collect()
    }
    fn at(&self, row: usize, col: usize) -> Option<(&Row, &Tile)> {
        let r = self.rows.iter().find(|r| Some(&r.key) == self.shown.get(row))?;
        Some((r, r.tiles.get(col)?))
    }
    fn pick_at(&mut self, x: i32, y: i32) -> Option<(usize, usize)> {
        let hit = grid::hit(x, y, self.scroll, &self.slots(), &self.counts())?;
        let key = {
            let (row, tile) = self.at(hit.0, hit.1)?;
            (row.key, tile.order)
        };
        self.picked = Some(key);
        self.notice.clear();
        Some(hit)
    }
    /// Saves the chosen picture as an icon in the library.
    unsafe fn save(&self) -> Option<PathBuf> {
        let (key, order) = self.picked?;
        let row = self.rows.iter().find(|r| r.key == key)?;
        let tile = row.tiles.iter().find(|t| t.order == order)?;
        let library = gallery::library();
        let pixels = match (&tile.icon, &tile.path) {
            (Some(icon), _) => icon.clone(),
            // Already stored here as an icon.
            (None, Some(path)) if path.parent() == Some(library.as_path()) && is_hashed(path) => {
                return Some(path.clone())
            }
            (None, Some(path)) => steam::picture(&fs::read(path).ok()?, Fit::Whole)?,
            _ => return None,
        };
        artwork::store(&library, &artwork::encode(&pixels, steam::SIDE)?)
    }
    unsafe fn apply(&mut self) {
        if self.picked.is_none() {
            self.notice = "Click a picture first, then choose Use this icon.".into();
            InvalidateRect(self.window, null(), 0);
            return;
        }
        match self.save() {
            Some(path) => self.result = Some(Pick::Icon(path)),
            None => {
                self.notice = "Could not save that icon. Try another picture.".into();
                InvalidateRect(self.window, null(), 0);
            }
        }
    }
}

// ---------------------------------------------------------------- drawing

unsafe fn round(dc: HDC, r: RECT, fill: u32, line: Option<(u32, i32)>, radius: i32) {
    let brush = CreateSolidBrush(rgb(fill));
    let old = SelectObject(dc, brush);
    let pen = match line {
        Some((c, w)) => CreatePen(PS_SOLID as i32, w, rgb(c)),
        None => GetStockObject(NULL_PEN),
    };
    let was = SelectObject(dc, pen);
    RoundRect(dc, r.left, r.top, r.right, r.bottom, radius * 2, radius * 2);
    SelectObject(dc, was);
    if line.is_some() {
        DeleteObject(pen);
    }
    SelectObject(dc, old);
    DeleteObject(brush);
}
unsafe fn paint(win: HWND) {
    let mut ps = zeroed();
    let out = BeginPaint(win, &mut ps);
    let (w, h) = (grid::WIDTH, grid::HEIGHT);
    let dc = CreateCompatibleDC(out);
    let mut info: BITMAPINFO = zeroed();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -h;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut bits = nil();
    let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, nil(), 0);
    if bmp.is_null() || bits.is_null() {
        DeleteDC(dc);
        EndPaint(win, &ps);
        return;
    }
    let old = SelectObject(dc, bmp);
    let pixels = std::slice::from_raw_parts_mut(bits.cast::<u32>(), (w * h) as usize);
    with_ui(|ui| draw(ui, dc, pixels));
    BitBlt(out, 0, 0, w, h, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    EndPaint(win, &ps);
}
fn hint(ui: &Ui) -> String {
    if !ui.notice.is_empty() {
        return ui.notice.clone();
    }
    match ui.tab {
        Tab::Saved => format!(
            "Pictures in this folder. Type to filter by file name{}.",
            if ui.dir == gallery::library() { "" } else { ", or choose Icon library to go back" }
        ),
        Tab::Steam if ui.grid_key().is_none() => {
            "Steam's own artwork. Get a free SteamGridDB key (bottom left) to see community-made icons.".into()
        }
        Tab::Steam if ui.use_store => "Steam's own artwork. SteamGridDB could not be reached.".into(),
        Tab::Steam => "Community icons from SteamGridDB. Small spelling mistakes are fine.".into(),
    }
}
unsafe fn draw(ui: &mut Ui, dc: HDC, pixels: &mut [u32]) {
    let (w, h) = (grid::WIDTH, grid::HEIGHT);
    fill(dc, rect(0, 0, w, h), BACK);
    let slots = ui.slots();
    // The scrolling area.
    let area = rect(0, grid::TOP, w, grid::TOP + grid::VIEW);
    let saved = SaveDC(dc);
    IntersectClipRect(dc, area.left, area.top, area.right, area.bottom);
    let mut placed: Vec<(i32, i32, usize, usize)> = vec![];
    for (i, key) in ui.shown.clone().into_iter().enumerate() {
        let Some(row) = ui.rows.iter().find(|r| r.key == key) else {
            continue;
        };
        let top = grid::top(&slots, i) - ui.scroll;
        if top + grid::height(slots[i]) < grid::TOP || top > grid::TOP + grid::VIEW {
            continue;
        }
        let title = if Some(key) == ui.own_key() && ui.shows_own() {
            format!("{}   ·   your shortcut", row.name)
        } else {
            row.name.clone()
        };
        label(dc, &title, rect(grid::MARGIN, top + 2, w - 40, top + 26), TEXT, true, false);
        for (j, tile) in row.tiles.iter().enumerate() {
            let (x, y) = grid::tile(&slots, i, j, ui.scroll);
            let picked = ui.picked == Some((key, tile.order));
            let hot = ui.hot == Some((i, j));
            round(
                dc,
                rect(x - 4, y - 4, x + grid::THUMB + 4, y + grid::THUMB + 4),
                if hot { PANEL } else { WELL },
                picked.then_some((BLUE, 3)),
                8,
            );
            label(
                dc,
                &tile.label,
                rect(x, y + grid::THUMB + 2, x + grid::THUMB, y + grid::THUMB + 22),
                if picked { BLUE } else { DIM },
                false,
                true,
            );
            placed.push((x, y, i, j));
        }
        if row.tiles.is_empty() || row.pending > 0 {
            let (x, y) = grid::tile(&slots, i, row.tiles.len(), ui.scroll);
            let note = if row.pending > 0 {
                "Finding pictures…"
            } else {
                "No pictures found for this game."
            };
            if x + 360 <= w {
                label(dc, note, rect(x, y + 44, x + 360, y + 76), DIM, false, false);
            } else {
                label(dc, note, rect(x, y + 44, w - 20, y + 76), DIM, false, false);
            }
        }
    }
    if !ui.message.is_empty() {
        let y = grid::TOP + grid::content(&slots) - ui.scroll + 8;
        label(dc, &ui.message, rect(grid::MARGIN, y, w - 40, y + 32), DIM, false, false);
    }
    // A slim scroll bar.
    let total = grid::content(&slots);
    if total > grid::VIEW {
        let track = grid::VIEW;
        let bar = (track * grid::VIEW / total).max(30);
        let at = grid::TOP + (track - bar) * ui.scroll / (total - grid::VIEW).max(1);
        round(dc, rect(w - 10, at, w - 5, at + bar), PANEL, None, 3);
    }
    RestoreDC(dc, saved);
    // The header and the buttons at the bottom.
    fill(dc, rect(0, 0, w, grid::TOP), BACK);
    fill(dc, rect(0, grid::TOP + grid::VIEW, w, h), BACK);
    fill(dc, rect(0, grid::TOP + grid::VIEW, w, grid::TOP + grid::VIEW + 1), PANEL);
    label(
        dc,
        &hint(ui),
        rect(20, 56, w - 20, 82),
        if ui.notice.is_empty() { DIM } else { BLUE },
        false,
        false,
    );
    for (button, r, text) in ui.buttons() {
        let enabled = button != Button::Use || ui.picked.is_some();
        let hot = ui.hot_button == Some(button) && enabled;
        let (bg, fg) = match (button, enabled) {
            (Button::Tab(t), _) if t == ui.tab => (BLUE, 0x161618),
            (Button::Use, true) => (BLUE, 0x161618),
            (_, false) => (CARD, 0x707074),
            _ if hot => (0x434347, TEXT),
            _ => (PANEL, TEXT),
        };
        round(dc, r, bg, None, 6);
        label(dc, text, r, fg, matches!(button, Button::Tab(_)), true);
    }
    GdiFlush();
    // Put the pictures on top (they have see-through parts), inside the scrolling area only.
    for (x, y, i, j) in placed {
        let Some((_, tile)) = ui.at(i, j) else { continue };
        let n = grid::THUMB;
        for row in 0..n {
            let py = y + row;
            if py < grid::TOP || py >= grid::TOP + grid::VIEW {
                continue;
            }
            let start = (py * w + x) as usize;
            for (d, &c) in pixels[start..start + n as usize]
                .iter_mut()
                .zip(&tile.thumb[(row * n) as usize..])
            {
                *d = raster::composite(c, *d);
            }
        }
    }
}

// ---------------------------------------------------------------- the window

enum Act {
    Button(Button),
    Apply,
    Nothing,
}
unsafe extern "system" fn proc(win: HWND, msg: u32, w: usize, l: isize) -> isize {
    let (x, y) = (l as i16 as i32, (l >> 16) as i16 as i32);
    match msg {
        WM_CTLCOLOREDIT => {
            let dc = w as HDC;
            SetTextColor(dc, rgb(TEXT));
            SetBkColor(dc, rgb(CARD));
            SetDCBrushColor(dc, rgb(CARD));
            return GetStockObject(DC_BRUSH) as isize;
        }
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            paint(win);
            return 0;
        }
        // Typing in the search box searches a moment after the last key.
        WM_COMMAND if (w >> 16) == EN_CHANGE as usize => {
            SetTimer(win, SEARCH_TIMER, 400, None);
            return 0;
        }
        WM_TIMER if w == SEARCH_TIMER => {
            KillTimer(win, SEARCH_TIMER);
            search_now(win);
            return 0;
        }
        WAKE => {
            with_ui(|ui| {
                let events = std::mem::take(&mut ui.hub.lock().events);
                for e in events {
                    ui.on_event(e);
                }
            });
            InvalidateRect(win, null(), 0);
            return 0;
        }
        WM_MOUSEWHEEL => {
            let steps = ((w >> 16) as i16 as i32) / 120;
            with_ui(|ui| ui.scroll = grid::clamp(ui.scroll - steps * 80, &ui.slots()));
            InvalidateRect(win, null(), 0);
            return 0;
        }
        WM_MOUSEMOVE => {
            let changed = with_ui(|ui| {
                let hot = grid::hit(x, y, ui.scroll, &ui.slots(), &ui.counts());
                let button = ui.button_at(x, y);
                let changed = hot != ui.hot || button != ui.hot_button;
                ui.hot = hot;
                ui.hot_button = button;
                changed
            });
            if changed == Some(true) {
                InvalidateRect(win, null(), 0);
            }
            return 0;
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            // Anything that opens another window or waits runs outside the borrow of the
            // picker, so the picker can still be redrawn and fed meanwhile.
            let act = with_ui(|ui| {
                if let Some(button) = ui.button_at(x, y) {
                    Act::Button(button)
                } else if ui.pick_at(x, y).is_some() && msg == WM_LBUTTONDBLCLK {
                    Act::Apply
                } else {
                    Act::Nothing
                }
            });
            match act {
                Some(Act::Button(button)) => press(win, button),
                Some(Act::Apply) => {
                    with_ui(|ui| ui.apply());
                }
                _ => {}
            }
            InvalidateRect(win, null(), 0);
            return 0;
        }
        WM_CLOSE => {
            with_ui(|ui| ui.result = Some(Pick::Cancel));
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(win, msg, w, l)
}
unsafe fn edit_text(edit: HWND) -> String {
    let mut buf = [0u16; 160];
    let n = GetWindowTextW(edit, buf.as_mut_ptr(), 160);
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}
unsafe fn search_now(win: HWND) {
    let Some(edit) = with_ui(|ui| ui.edit) else { return };
    let text = edit_text(edit);
    with_ui(|ui| match ui.tab {
        Tab::Steam => {
            if steam::normalize(&text) != steam::normalize(&ui.typed) {
                ui.search(&text);
            }
        }
        Tab::Saved => {
            if steam::normalize(&text) != steam::normalize(&ui.filter) {
                ui.filter = text.trim().to_owned();
                ui.refresh_local();
            }
        }
    });
    InvalidateRect(win, null(), 0);
}
unsafe fn cue(edit: HWND, tab: Tab) {
    let text = match tab {
        Tab::Saved => "Filter these icons by file name…",
        Tab::Steam => "Search games by name…",
    };
    SendMessageW(edit, 0x1501, 1, wide(text).as_ptr() as isize);
}
unsafe fn switch_tab(win: HWND, tab: Tab) {
    let Some(edit) = with_ui(|ui| ui.edit) else { return };
    let current = edit_text(edit);
    let next = with_ui(|ui| {
        if ui.tab == tab {
            return None;
        }
        match ui.tab {
            Tab::Steam => ui.typed = current.trim().to_owned(),
            Tab::Saved => ui.filter = current.trim().to_owned(),
        }
        ui.tab = tab;
        ui.picked = None;
        ui.notice.clear();
        match tab {
            Tab::Steam => {
                let text = ui.typed.clone();
                ui.search(&text);
                Some(text)
            }
            Tab::Saved => {
                ui.files = list_icons(&ui.dir);
                ui.refresh_local();
                Some(ui.filter.clone())
            }
        }
    })
    .flatten();
    if let Some(text) = next {
        SetWindowTextW(edit, wide(&text).as_ptr());
        cue(edit, tab);
        SetFocus(edit);
    }
    InvalidateRect(win, null(), 0);
}
unsafe fn press(win: HWND, button: Button) {
    match button {
        Button::Tab(tab) => switch_tab(win, tab),
        Button::Cancel => {
            with_ui(|ui| ui.result = Some(Pick::Cancel));
        }
        Button::Use => {
            with_ui(|ui| ui.apply());
        }
        Button::Browse => {
            let Some(file) = rusty::pick(win, "Choose icon", "*.png;*.ico;*.exe;*.lnk") else {
                return;
            };
            match gallery::import(&file, &gallery::library()) {
                Some(path) => {
                    with_ui(|ui| ui.result = Some(Pick::Icon(path)));
                }
                None => alert(win, "Could not use that file. Try a PNG or ICO file."),
            }
        }
        Button::Folder => {
            let Some(folder) = rusty::pick(win, "Choose icon folder", "") else {
                return;
            };
            gallery::remember(&folder);
            with_ui(|ui| {
                ui.dir = folder;
                ui.files = list_icons(&ui.dir);
                ui.refresh_local();
            });
        }
        Button::Library => {
            with_ui(|ui| {
                ui.dir = gallery::library();
                ui.files = list_icons(&ui.dir);
                ui.refresh_local();
            });
        }
        Button::GetKey => {
            let opened = ShellExecuteW(
                win,
                wide("open").as_ptr(),
                wide(sgdb::KEY_PAGE).as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            ) as isize
                > 32;
            with_ui(|ui| {
                ui.notice = if opened {
                    "Sign in with Steam, open API, copy your key, then choose Paste key here.".into()
                } else {
                    format!("Open {} in your browser to get a key.", sgdb::KEY_PAGE)
                }
            });
        }
        Button::PasteKey => {
            let text = clipboard_text(win);
            let key = text.as_deref().and_then(sgdb::valid_key);
            with_ui(|ui| match key {
                Some(key) => {
                    ui.notice = "Checking the key with SteamGridDB…".into();
                    ui.hub.lock().tasks.push_back(Task::Verify { key });
                }
                None => {
                    ui.notice = "That is not a SteamGridDB key. Copy the key from the site first, then choose Paste key.".into();
                }
            });
        }
    }
}

/// Opens the picker and waits until it is closed. `item` is the shortcut whose icon is being
/// changed, if there is one: a Steam game's own pictures are listed first. `None` if the window
/// could not be made.
unsafe fn open(owner: HWND, item: Option<&Path>) -> Option<Pick> {
    let own = item.and_then(|p| game_of(p));
    let stem = item
        .and_then(Path::file_stem)
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut name = steam::game_name(&stem);
    if name.is_empty() {
        if let Some(id) = own {
            name = format!("App {id}");
        }
    }

    let class = wide(CLASS);
    let mut wc: WNDCLASSW = zeroed();
    wc.lpszClassName = class.as_ptr();
    wc.lpfnWndProc = Some(proc);
    wc.hInstance = GetModuleHandleW(null());
    wc.hCursor = LoadCursorW(nil(), IDC_ARROW);
    wc.style = CS_DBLCLKS;
    RegisterClassW(&wc);

    let mut at = zeroed();
    GetWindowRect(owner, &mut at);
    let area = work(&at);
    let style = WS_CAPTION | WS_SYSMENU | WS_POPUP | WS_CLIPCHILDREN;
    let mut bounds = rect(0, 0, grid::WIDTH, grid::HEIGHT);
    AdjustWindowRectEx(&mut bounds, style, 0, WS_EX_TOOLWINDOW);
    let (width, height) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
    let x = (area.0 + (area.2 - area.0 - width) / 2).max(area.0);
    let y = (area.1 + (area.3 - area.1 - height) / 2).max(area.1);
    let title = if name.is_empty() {
        "Choose an icon".to_owned()
    } else {
        format!("Choose an icon  ·  {name}")
    };
    let win = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        class.as_ptr(),
        wide(title).as_ptr(),
        style,
        x,
        y,
        width,
        height,
        owner,
        nil(),
        wc.hInstance,
        nil(),
    );
    if win.is_null() {
        return None;
    }
    let tab = if own.is_some() { Tab::Steam } else { Tab::Saved };
    let edit = CreateWindowExW(
        WS_EX_CLIENTEDGE,
        wide("EDIT").as_ptr(),
        wide(if tab == Tab::Steam { name.as_str() } else { "" }).as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
        358,
        12,
        grid::WIDTH - 358 - 20,
        32,
        win,
        nil(),
        wc.hInstance,
        nil(),
    );
    let font = CreateFontW(
        -17,
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide("Segoe UI").as_ptr(),
    );
    SendMessageW(edit, WM_SETFONT, font as usize, 1);
    cue(edit, tab);
    SendMessageW(edit, 0xc5, 120, 0);
    let dark = 1u32;
    DwmSetWindowAttribute(win, 20, (&dark as *const u32).cast(), 4);

    let key = saved_key();
    let hub = Arc::new(Hub {
        queue: Mutex::new(Queue::default()),
        key: Mutex::new(key.clone()),
        window: win as isize,
    });
    for _ in 0..WORKERS {
        let hub = hub.clone();
        std::thread::spawn(move || worker(hub));
    }
    let mut ui = Ui {
        window: win,
        edit,
        hub: hub.clone(),
        tab,
        own,
        own_text: name.clone(),
        own_grid: None,
        own_listed: false,
        key,
        key_bad: false,
        use_store: false,
        gen: 0,
        typed: name.clone(),
        found: vec![],
        found_grid: false,
        queries_left: 0,
        queries_failed: 0,
        filter: String::new(),
        dir: gallery::folder(),
        files: vec![],
        rows: vec![],
        shown: vec![],
        scroll: 0,
        hot: None,
        hot_button: None,
        picked: None,
        message: String::new(),
        notice: String::new(),
        result: None,
    };
    // The shortcut's own game goes first and is fetched before anything else.
    ui.start_own();
    match tab {
        Tab::Steam => ui.search(&name),
        Tab::Saved => {
            ui.files = list_icons(&ui.dir);
            ui.refresh_local();
        }
    }
    UI.with(|u| *u.borrow_mut() = Some(ui));

    let owner_was_on = !owner.is_null() && IsWindowEnabled(owner) != 0;
    if owner_was_on {
        EnableWindow(owner, 0);
    }
    ShowWindow(win, SW_SHOW);
    SetForegroundWindow(win);
    SetFocus(edit);
    SendMessageW(edit, 0xb1, 0, -1);
    let mut msg: MSG = zeroed();
    loop {
        if with_ui(|ui| ui.result.is_some()).unwrap_or(true) {
            break;
        }
        let got = GetMessageW(&mut msg, nil(), 0, 0);
        if got <= 0 {
            if got == 0 {
                PostQuitMessage(msg.wParam as i32);
            }
            with_ui(|ui| ui.result = Some(Pick::Cancel));
            break;
        }
        if msg.message == WM_KEYDOWN && (msg.hwnd == win || IsChild(win, msg.hwnd) != 0) {
            match msg.wParam as u16 {
                VK_ESCAPE => {
                    with_ui(|ui| ui.result = Some(Pick::Cancel));
                    continue;
                }
                VK_RETURN if msg.hwnd == edit => {
                    KillTimer(win, SEARCH_TIMER);
                    search_now(win);
                    continue;
                }
                VK_RETURN => {
                    with_ui(|ui| ui.apply());
                    continue;
                }
                _ => {}
            }
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    hub.lock().closed = true;
    let result = UI
        .with(|u| u.borrow_mut().take())
        .and_then(|ui| ui.result)
        .unwrap_or(Pick::Cancel);
    if owner_was_on {
        EnableWindow(owner, 1);
    }
    DestroyWindow(win);
    DeleteObject(font);
    if !owner.is_null() {
        SetForegroundWindow(owner);
    }
    Some(result)
}

/// Lets the person choose an icon, in the picker window. `item` is the shortcut that is getting
/// the icon, if any. The icon is saved in the icon library; `None` means nothing was chosen.
pub unsafe fn choose_icon(owner: HWND, item: Option<&Path>) -> Option<PathBuf> {
    match open(owner, item) {
        Some(Pick::Icon(path)) => Some(path),
        Some(Pick::Cancel) => None,
        // The window could not be made: the plain menu still works.
        None => gallery::choose(owner),
    }
}
