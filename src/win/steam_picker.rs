// "Change icon" for a Steam game: a window that shows the game's artwork from Steam and lets you
// search other games by name, typos allowed. The choice is saved as a PNG in the icon library.
//
// Everything that waits on the network runs on worker threads. They never touch the window:
// they put results in a queue and post one wake-up message, and the window reads the queue.
use super::*;
use crate::steam::{self, grid, Fit, Game};
use std::{
    cell::RefCell,
    collections::VecDeque,
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

pub enum Pick {
    Icon(PathBuf),
    /// The person asked for the ordinary file chooser instead.
    Browse,
    Cancel,
}

const CLASS: &str = "RustyFencesSteamIcons";
const WAKE: u32 = WM_APP + 7;
const LOOK: usize = 8;
const WORKERS: usize = 4;
const SEARCH_TIMER: usize = 1;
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

// ---------------------------------------------------------------- work done off the window thread

enum Task {
    Search {
        gen: usize,
        term: String,
    },
    /// The icon from the game's Steam community page.
    Icon {
        gen: usize,
        id: u32,
    },
    Art {
        gen: usize,
        id: u32,
        order: usize,
        label: &'static str,
        sources: Vec<(String, String)>,
        fit: Fit,
    },
}
impl Task {
    /// Tasks for the game the shortcut starts have generation 0 and outlive every search.
    fn gen(&self) -> usize {
        match self {
            Task::Search { gen, .. } | Task::Icon { gen, .. } | Task::Art { gen, .. } => *gen,
        }
    }
}
enum Event {
    Found {
        gen: usize,
        games: Vec<Game>,
        ok: bool,
    },
    Tile {
        gen: usize,
        id: u32,
        order: usize,
        label: &'static str,
        icon: Option<Vec<u32>>,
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
    window: isize,
}
impl Hub {
    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(|e| e.into_inner())
    }
}
fn fetch(host: &str, path: &str, limit: u64) -> Option<Vec<u8>> {
    let (mut host, mut path) = (host.to_owned(), path.to_owned());
    // Steam sometimes answers with "it moved". Follow that a couple of times, but only to
    // another Steam address.
    for _ in 0..3 {
        if !steam::allowed(&host, &path) {
            return None;
        }
        match net::get(&host, &path, limit, false) {
            Ok(data) => return Some(data),
            Err(net::Failure::Moved(to)) => {
                (host, path) = steam::resolve(&host, &to)?;
            }
            Err(_) => return None,
        }
    }
    None
}
fn first_picture(sources: &[(String, String)], fit: Fit) -> Option<Vec<u32>> {
    sources.iter().find_map(|(host, path)| {
        let bytes = fetch(host, path, 12 * 1024 * 1024)?;
        steam::picture(&bytes, fit)
    })
}
fn run(task: Task) -> Event {
    match task {
        Task::Search { gen, term } => {
            let reply = fetch("store.steampowered.com", &steam::search_path(&term), 1 << 20);
            Event::Found {
                gen,
                ok: reply.is_some(),
                games: reply.map(|v| steam::parse_search(&v)).unwrap_or_default(),
            }
        }
        Task::Icon { gen, id } => {
            let icon = fetch("steamcommunity.com", &steam::hub_path(id), 3 << 20)
                .and_then(|page| steam::community_icon(&page, id))
                .and_then(|hash| first_picture(&steam::icon_sources(id, &hash), Fit::Fill(0.5)));
            Event::Tile {
                gen,
                id,
                order: 0,
                label: "Icon",
                icon,
            }
        }
        Task::Art {
            gen,
            id,
            order,
            label,
            sources,
            fit,
        } => Event::Tile {
            gen,
            id,
            order,
            label,
            icon: first_picture(&sources, fit),
        },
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
        let event = run(task);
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

// ---------------------------------------------------------------- what the window shows

struct Tile {
    order: usize,
    label: &'static str,
    icon: Vec<u32>,
    thumb: Vec<u32>,
}
struct Row {
    id: u32,
    name: String,
    tiles: Vec<Tile>,
    /// Pictures still being fetched.
    pending: usize,
}
#[derive(Clone, Copy, PartialEq)]
enum Button {
    Browse,
    Cancel,
    Use,
}
struct Ui {
    window: HWND,
    edit: HWND,
    hub: Arc<Hub>,
    /// The game the shortcut starts, and the name its file gave it.
    own: u32,
    own_text: String,
    gen: usize,
    typed: String,
    found: Vec<Game>,
    queries_left: usize,
    queries_failed: usize,
    rows: Vec<Row>,
    shown: Vec<u32>,
    scroll: i32,
    hot: Option<(usize, usize)>,
    hot_button: Option<Button>,
    picked: Option<(u32, usize)>,
    message: String,
    result: Option<Pick>,
}
thread_local! {static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };}
/// Runs `f` on the picker, unless it is not there or already busy (a window message that
/// arrives while the picker is being changed is simply dropped).
fn with_ui<R>(f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    UI.with(|u| u.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}
fn buttons() -> [(Button, RECT, &'static str); 3] {
    let (w, h) = (grid::WIDTH, grid::HEIGHT);
    [
        (Button::Browse, rect(20, h - 48, 250, h - 16), "Use another icon file…"),
        (Button::Cancel, rect(w - 300, h - 48, w - 200, h - 16), "Cancel"),
        (Button::Use, rect(w - 190, h - 48, w - 20, h - 16), "Use this icon"),
    ]
}
impl Ui {
    fn row(&mut self, id: u32) -> Option<&mut Row> {
        self.rows.iter_mut().find(|r| r.id == id)
    }
    fn shows_own(&self) -> bool {
        let typed = steam::normalize(&self.typed);
        typed.is_empty() || typed == steam::normalize(&self.own_text)
    }
    /// Starts fetching every kind of picture for a game.
    fn start_row(&mut self, id: u32, name: String, gen: usize) {
        if self.rows.iter().any(|r| r.id == id) {
            return;
        }
        let mut q = self.hub.lock();
        q.tasks.push_back(Task::Icon { gen, id });
        for (i, v) in steam::VARIANTS.iter().enumerate() {
            q.tasks.push_back(Task::Art {
                gen,
                id,
                order: i + 1,
                label: v.label,
                sources: steam::art_sources(id, v.files),
                fit: v.fit,
            });
        }
        drop(q);
        self.rows.push(Row {
            id,
            name,
            tiles: vec![],
            pending: steam::VARIANTS.len() + 1,
        });
    }
    /// Searches for what is typed. The game the shortcut starts keeps its pictures.
    fn search(&mut self, text: &str) {
        self.typed = text.trim().to_owned();
        self.gen += 1;
        self.found.clear();
        self.queries_failed = 0;
        self.rows.retain(|r| r.id == self.own);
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
                });
            }
        }
        self.scroll = 0;
        self.rebuild();
    }
    /// Works out which games to list, best match first, from what has been found so far.
    fn rebuild(&mut self) {
        let ranked = steam::rank(&self.typed, self.found.clone(), LOOK);
        let mut shown = vec![];
        if self.shows_own() {
            shown.push(self.own);
        }
        for g in ranked {
            if g.id == self.own {
                if let Some(row) = self.row(g.id) {
                    row.name = g.name.clone();
                }
                continue;
            }
            self.start_row(g.id, g.name, self.gen);
            shown.push(g.id);
        }
        // A game the shortcut starts that Steam names differently is still the same game.
        if let Some(g) = self.found.iter().find(|g| g.id == self.own).cloned() {
            if let Some(row) = self.row(self.own) {
                row.name = g.name;
            }
        }
        self.shown = shown;
        if !self.shown.contains(&self.picked.map_or(0, |p| p.0)) {
            self.picked = None;
        }
        self.hot = None;
        self.scroll = grid::clamp(self.scroll, self.shown.len());
        self.message = if self.typed.is_empty() {
            "Type a game name to search Steam.".into()
        } else if self.queries_left > 0 && self.shown.is_empty() {
            "Searching Steam…".into()
        } else if self.queries_left == 0
            && self.queries_failed > 0
            && self.found.is_empty()
            && self.queries_failed >= steam::queries(&self.typed).len()
        {
            "Could not reach Steam. Check your connection and try again.".into()
        } else if self.queries_left == 0 && self.shown.is_empty() {
            "No games found. Try fewer letters.".into()
        } else {
            String::new()
        };
    }
    fn on_event(&mut self, event: Event) {
        match event {
            Event::Found { gen, games, ok } => {
                if gen != self.gen {
                    return;
                }
                self.queries_left = self.queries_left.saturating_sub(1);
                self.queries_failed += usize::from(!ok);
                self.found.extend(games);
                self.rebuild();
            }
            Event::Tile {
                gen,
                id,
                order,
                label,
                icon,
            } => {
                if gen != 0 && gen != self.gen {
                    return;
                }
                let Some(row) = self.row(id) else { return };
                row.pending = row.pending.saturating_sub(1);
                if let Some(icon) = icon {
                    let thumb = raster::scale_frame(
                        &icon,
                        steam::SIDE,
                        steam::SIDE,
                        grid::THUMB as usize,
                        grid::THUMB as usize,
                    );
                    let at = row.tiles.partition_point(|t| t.order < order);
                    if !row.tiles.iter().any(|t| t.order == order) {
                        row.tiles.insert(
                            at,
                            Tile {
                                order,
                                label,
                                icon,
                                thumb,
                            },
                        );
                    }
                }
            }
        }
    }
    fn counts(&self) -> Vec<usize> {
        self.shown
            .iter()
            .map(|id| self.rows.iter().find(|r| r.id == *id).map_or(0, |r| r.tiles.len()))
            .collect()
    }
    fn at(&self, row: usize, col: usize) -> Option<(&Row, &Tile)> {
        let r = self.rows.iter().find(|r| Some(&r.id) == self.shown.get(row))?;
        Some((r, r.tiles.get(col)?))
    }
    fn pick_at(&mut self, x: i32, y: i32) -> Option<(usize, usize)> {
        let hit = grid::hit(x, y, self.scroll, &self.counts())?;
        let key = {
            let (row, tile) = self.at(hit.0, hit.1)?;
            (row.id, tile.order)
        };
        self.picked = Some(key);
        Some(hit)
    }
    /// Saves the chosen picture as an icon.
    unsafe fn save(&mut self) -> Option<PathBuf> {
        let (id, order) = self.picked?;
        let row = self.rows.iter().find(|r| r.id == id)?;
        let tile = row.tiles.iter().find(|t| t.order == order)?;
        let bytes = artwork::encode(&tile.icon, steam::SIDE)?;
        artwork::store(&config().with_file_name("Icons"), &bytes)
    }
    unsafe fn apply(&mut self) {
        if self.picked.is_none() {
            self.message = "Click a picture first, then choose Use this icon.".into();
            InvalidateRect(self.window, null(), 0);
            return;
        }
        match self.save() {
            Some(path) => self.result = Some(Pick::Icon(path)),
            None => {
                self.message = "Could not save that icon. Try another picture.".into();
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
unsafe fn draw(ui: &mut Ui, dc: HDC, pixels: &mut [u32]) {
    let (w, h) = (grid::WIDTH, grid::HEIGHT);
    fill(dc, rect(0, 0, w, h), BACK);
    // The scrolling area.
    let area = rect(0, grid::TOP, w, grid::TOP + grid::VIEW);
    let saved = SaveDC(dc);
    IntersectClipRect(dc, area.left, area.top, area.right, area.bottom);
    let mut placed: Vec<(i32, i32, usize, usize)> = vec![];
    for (i, id) in ui.shown.clone().into_iter().enumerate() {
        let Some(row) = ui.rows.iter().find(|r| r.id == id) else {
            continue;
        };
        let top = grid::TOP + i as i32 * grid::ROW - ui.scroll;
        if top + grid::ROW < grid::TOP || top > grid::TOP + grid::VIEW {
            continue;
        }
        let title = if id == ui.own && ui.shows_own() {
            format!("{}   ·   your shortcut", row.name)
        } else {
            row.name.clone()
        };
        label(dc, &title, rect(grid::MARGIN, top + 2, w - 40, top + 26), TEXT, true, false);
        for (j, tile) in row.tiles.iter().enumerate() {
            let (x, y) = grid::tile(i, j, ui.scroll);
            let picked = ui.picked == Some((id, tile.order));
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
                tile.label,
                rect(x, y + grid::THUMB + 2, x + grid::THUMB, y + grid::THUMB + 22),
                if picked { BLUE } else { DIM },
                false,
                true,
            );
            placed.push((x, y, i, j));
        }
        if row.tiles.is_empty() || row.pending > 0 {
            let (x, y) = grid::tile(i, row.tiles.len(), ui.scroll);
            let note = if row.pending > 0 {
                "Finding pictures…"
            } else {
                "No pictures found for this game."
            };
            label(
                dc,
                note,
                rect(x, y + 44, x + 360, y + 76),
                DIM,
                false,
                false,
            );
        }
    }
    if !ui.message.is_empty() {
        label(
            dc,
            &ui.message,
            rect(grid::MARGIN, grid::TOP + 8 + ui.shown.len() as i32 * grid::ROW - ui.scroll, w - 40, grid::TOP + 40 + ui.shown.len() as i32 * grid::ROW - ui.scroll),
            DIM,
            false,
            false,
        );
    }
    // A slim scroll bar.
    let total = grid::content(ui.shown.len());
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
        "Search Steam by game name. Small spelling mistakes are fine.",
        rect(20, 56, w - 20, 82),
        DIM,
        false,
        false,
    );
    for (button, r, text) in buttons() {
        let enabled = button != Button::Use || ui.picked.is_some();
        let hot = ui.hot_button == Some(button) && enabled;
        let (bg, fg) = match (button, enabled) {
            (Button::Use, true) => (BLUE, 0x161618),
            (_, false) => (CARD, 0x707074),
            _ if hot => (0x434347, TEXT),
            _ => (PANEL, TEXT),
        };
        round(dc, r, bg, None, 6);
        label(dc, text, r, fg, false, true);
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
            with_ui(|ui| ui.scroll = grid::clamp(ui.scroll - steps * 70, ui.shown.len()));
            InvalidateRect(win, null(), 0);
            return 0;
        }
        WM_MOUSEMOVE => {
            let changed = with_ui(|ui| {
                let hot = grid::hit(x, y, ui.scroll, &ui.counts());
                let button = buttons()
                    .into_iter()
                    .find(|(_, r, _)| (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y))
                    .map(|v| v.0);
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
            with_ui(|ui| {
                if let Some(button) = buttons()
                    .into_iter()
                    .find(|(_, r, _)| (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y))
                    .map(|v| v.0)
                {
                    match button {
                        Button::Browse => ui.result = Some(Pick::Browse),
                        Button::Cancel => ui.result = Some(Pick::Cancel),
                        Button::Use => ui.apply(),
                    }
                } else if ui.pick_at(x, y).is_some() && msg == WM_LBUTTONDBLCLK {
                    ui.apply();
                }
            });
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
unsafe fn search_now(win: HWND) {
    let edit = with_ui(|ui| ui.edit);
    let Some(edit) = edit else { return };
    let mut buf = [0u16; 160];
    let n = GetWindowTextW(edit, buf.as_mut_ptr(), 160);
    let text = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
    with_ui(|ui| {
        if steam::normalize(&text) != steam::normalize(&ui.typed) {
            ui.search(&text);
        }
    });
    InvalidateRect(win, null(), 0);
}

/// Opens the picker for a shortcut, if it starts a Steam game. Waits until it is closed.
/// `None` means the shortcut is not a Steam game, so the ordinary chooser applies.
pub unsafe fn choose(owner: HWND, item: &Path) -> Option<Pick> {
    let own = game_of(item)?;
    let stem = item.file_stem()?.to_string_lossy().into_owned();
    let name = steam::game_name(&stem);
    let name = if name.is_empty() { format!("App {own}") } else { name };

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
    let win = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        class.as_ptr(),
        wide(format!("Steam icons  ·  {name}")).as_ptr(),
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
        return Some(Pick::Browse);
    }
    let edit = CreateWindowExW(
        WS_EX_CLIENTEDGE,
        wide("EDIT").as_ptr(),
        wide(&name).as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
        20,
        16,
        grid::WIDTH - 40,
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
    SendMessageW(edit, 0x1501, 1, wide("Search Steam games…").as_ptr() as isize);
    SendMessageW(edit, 0xc5, 120, 0);
    let dark = 1u32;
    DwmSetWindowAttribute(win, 20, (&dark as *const u32).cast(), 4);

    let hub = Arc::new(Hub {
        queue: Mutex::new(Queue::default()),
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
        own,
        own_text: name.clone(),
        gen: 0,
        typed: String::new(),
        found: vec![],
        queries_left: 0,
        queries_failed: 0,
        rows: vec![],
        shown: vec![],
        scroll: 0,
        hot: None,
        hot_button: None,
        picked: None,
        message: String::new(),
        result: None,
    };
    // The shortcut's own game goes first and is fetched before anything else.
    ui.start_row(own, name.clone(), 0);
    ui.search(&name);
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
