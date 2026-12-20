use super::*;
use crate::loot::{self, Claim, Offer};
use serde_json::Value;
use std::sync::mpsc::{self, Receiver, TryRecvError};

type ResultSet = (Option<Vec<Offer>>, Option<Vec<Offer>>);
const POLL: u64 = 30 * 60 * 1000;
const RETRY: u64 = 5 * 60 * 1000;
const ROW: i32 = 64;
const TOP: i32 = HEADER + 62;

fn utc_now() -> String {
    unsafe {
        let mut t: SYSTEMTIME = zeroed();
        windows_sys::Win32::System::SystemInformation::GetSystemTime(&mut t);
        format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            t.wYear,t.wMonth,t.wDay,t.wHour,t.wMinute,t.wSecond)
    }
}
fn fetch() -> ResultSet {
    fn json(host: &str, path: &str) -> Option<Value> {
        serde_json::from_slice(&net::get(host, path, 8 * 1024 * 1024, true).ok()?).ok()
    }
    let epic = json("store-site-backend-static-ipv4.ak.epicgames.com",
        "/freeGamesPromotions?locale=en-US")
        .and_then(|v| loot::parse_epic(&v, &utc_now()));
    let other = json("www.gamerpower.net", "/api/giveaways?type=game")
        .and_then(|v| loot::parse_gamerpower(&v));
    (epic, other)
}
#[derive(Default)]
pub struct Loot {
    epic: Vec<Offer>,
    other: Vec<Offer>,
    rx: Option<Receiver<ResultSet>>,
    next: u64,
    offset: usize,
    tab: usize,
    status: String,
}
impl Loot {
    pub fn refresh(&mut self) { self.next = 0; }
    pub fn tick(&mut self) -> bool {
        let now = unsafe {GetTickCount64()};
        if let Some(rx) = &self.rx {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => {
                    self.status = "Feed unavailable · retrying".into();
                    self.next = now + RETRY;
                }
                Ok((epic, other)) => {
                    let failed = epic.is_none() || other.is_none();
                    if let Some(e) = epic { self.epic = e; }
                    if let Some(o) = other { self.other = o; }
                    self.next = now + if failed { RETRY } else { POLL };
                    self.status = if failed { "Some feeds unavailable · cached results".into() }
                        else { "Updated · free game offers".into() };
                }
            }
            self.rx = None;
            return true;
        }
        if now >= self.next {
            let (tx,rx) = mpsc::channel();
            if std::thread::Builder::new().name("rustyloot".into()).spawn(move || {
                let _ = tx.send(fetch());
            }).is_ok() {
                self.rx = Some(rx);
                self.status = "Checking offers…".into();
            } else {
                self.status = "Could not start refresh".into();
                self.next = now + RETRY;
            }
            return true;
        }
        false
    }
    fn list(&self, p: &Panel) -> Vec<Offer> {
        if self.tab == 2 {
            return p.extra.loot_claims.iter().map(|c| c.offer.clone()).collect();
        }
        let now = utc_now();
        let mut list: Vec<_> = loot::merge(&self.epic, &self.other).into_iter()
            .filter(|o| o.upcoming == (self.tab == 1))
            .filter(|o| {
                if !o.id.starts_with("epic:") { return true; }
                let valid = o.ends.get(..19).is_some_and(|end| end > now.as_str());
                let future = o.starts.get(..19).is_some_and(|start| start > now.as_str());
                valid && future == o.upcoming
            }).collect();
        list.sort_by_key(|o| {
            let claimed = p.extra.loot_claims.iter().any(|c| loot::same(&c.offer, o));
            let date = if o.upcoming { &o.starts } else { &o.ends };
            (claimed, if date.len() >= 10 { date.clone() } else { "9999".into() }, o.title.clone())
        });
        list
    }
    pub fn scroll(&mut self, p: &Panel, delta: i32) {
        self.offset = (self.offset as i32 - delta).clamp(0, self.list(p).len().saturating_sub(1) as i32) as usize;
    }
    fn offset_for(&self, len: usize, b: i32) -> usize {
        let visible = ((b - TOP - 22) / ROW).max(1) as usize;
        self.offset.min(len.saturating_sub(visible))
    }
}
fn date(s: &str) -> &str { s.get(..10).filter(|d| d.as_bytes().get(4) == Some(&b'-')).unwrap_or("Not announced") }
pub unsafe fn draw(dc: HDC, s: &State, b: i32, fg: u32, accent: u32) {
    let p = &s.p;
    let a = &s.widget.loot;
    let w = p.w;
    let step = (w - 8) / 4;
    for (i, title) in ["Current", "Upcoming", "History", "Refresh"].iter().enumerate() {
        let x = 4 + i as i32 * step;
        label(dc, title, rect(x, HEADER+4, x+step, HEADER+32),
            if i == a.tab { accent } else { fg }, i == a.tab, true);
        if i == a.tab { fill(dc, rect(x+5,HEADER+32,x+step-5,HEADER+34),accent); }
    }
    label(dc, &a.status, rect(8, HEADER+35, w-8, TOP-4), fg, false, false);
    let list = a.list(p);
    if list.is_empty() {
        let msg = match a.tab {
            1 => "No announced upcoming games",
            2 => "No manually recorded claims",
            _ if a.rx.is_some() => "Loading free games…",
            _ => "No current offers from these feeds",
        };
        label(dc, msg, rect(8, TOP, w-8, (TOP+35).min(b)), fg, false, true);
    }
    let offset = a.offset_for(list.len(), b);
    for (i, offer) in list.iter().skip(offset).enumerate() {
        let y = TOP + i as i32 * ROW;
        if y + ROW > b - 22 { break; }
        let claimed = p.extra.loot_claims.iter().find(|c| loot::same(&c.offer, offer));
        label(dc, &offer.title, rect(10,y,w-10,y+25), fg, true, false);
        let detail = if a.tab == 2 {
            format!("{} · Recorded {}", offer.platform, claimed.map(|c|date(&c.recorded_at)).unwrap_or(""))
        } else {
            format!("{} · {} {}",offer.platform, if a.tab == 1 {"Starts"} else {"Ends"},
                date(if a.tab == 1 { &offer.starts } else { &offer.ends }))
        };
        label(dc, &detail, rect(10,y+24,w-10,y+44),fg,false,false);
        let worth = if offer.membership {"Prime required".into()} else if offer.worth.is_empty() || offer.worth == "N/A" {"Free offer".into()} else {format!("Free · was {}",offer.worth)};
        label(dc, &worth, rect(10,y+43,w-166,y+62),accent,false,false);
        label(dc, "Open", rect(w-154,y+42,w-92,y+62),accent,true,true);
        let action = if a.tab == 2 {"Undo"} else if claimed.is_some() {"Recorded"} else if a.tab == 1 {""} else {"Mark claimed"};
        label(dc, action, rect(w-94,y+42,w-4,y+62),accent,false,true);
        fill(dc, rect(8,y+63,w-8,y+64),accent);
    }
    if b > HEADER+22 {
        label(dc, "GamerPower ↗ · Epic · manual claim records", rect(8,b-22,w-8,b),fg,false,true);
    }
}
pub unsafe fn click(h: HWND, x: i32, y: i32) {
    let (url, changed) = state(h, |s| {
        let w = s.p.w;
        let a = &mut s.widget.loot;
        if y < HEADER+35 {
            let step = (w-8)/4;
            let i = ((x-4).max(0)/step).min(3) as usize;
            if i == 3 { a.refresh(); } else { a.tab = i; a.offset = 0; }
            return (None,false);
        }
        if y >= s.roll.height - 22 { return (Some("https://www.gamerpower.net/".into()),false); }
        if y < TOP { return (None,false); }
        let list = a.list(&s.p);
        let i = a.offset_for(list.len(),s.roll.height) + ((y-TOP)/ROW) as usize;
        let Some(offer) = list.get(i) else {return (None,false)};
        if (y-TOP)%ROW < 42 || TOP+((y-TOP)/ROW+1)*ROW > s.roll.height-22 {return (None,false)}
        if x >= w-154 && x < w-94 && loot::safe_url(&offer.url) { return (Some(offer.url.clone()),false); }
        if x >= w-94 && a.tab != 1 {
            let claims = &mut s.p.extra.loot_claims;
            if a.tab == 2 {
                claims.retain(|c| !loot::same(&c.offer,offer));
                return (None,true);
            }
            if !claims.iter().any(|c| loot::same(&c.offer,offer)) {
                claims.insert(0,Claim {offer:offer.clone(),recorded_at:utc_now()});
                claims.truncate(2000);
                return (None,true);
            }
        }
        (None,false)
    });
    if changed { save(); }
    if let Some(url) = url { open(h, &url); }
    InvalidateRect(h,null(),0);
}
unsafe fn open(h: HWND, url: &str) {
    if !loot::safe_url(url) { return; }
    let result = ShellExecuteW(h,wide("open").as_ptr(),wide(url).as_ptr(),null(),null(),SW_SHOWNORMAL);
    if result as isize <= 32 { alert(h,"Could not open the giveaway in your browser."); }
}
