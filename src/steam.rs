// Steam game icons: finding the game behind a shortcut, searching Steam's store by name with a
// tolerance for typos, working out where each kind of artwork lives, and turning a downloaded
// picture into a square icon. Nothing here touches Windows or the network, so it is all tested.
//
// SteamDB has no public interface and does not allow scraping. The same pictures come straight
// from Steam: the store search (store.steampowered.com) and Steam's own image servers.
use serde::Deserialize;
use std::io::Cursor;

/// The only servers the picker ever contacts.
const HOSTS: [&str; 9] = [
    "store.steampowered.com",
    "steamcommunity.com",
    "media.steampowered.com",
    "cdn.fastly.steamstatic.com",
    "cdn.cloudflare.steamstatic.com",
    "cdn.akamai.steamstatic.com",
    "shared.akamai.steamstatic.com",
    "shared.fastly.steamstatic.com",
    "shared.cloudflare.steamstatic.com",
];
/// Side of the finished icon, in pixels.
pub const SIDE: usize = 256;
const LARGEST_PICTURE: usize = 12 * 1024 * 1024;
const LARGEST_SIDE: usize = 4096;

/// Whether `host` and `path` are somewhere the picker may fetch from.
pub fn allowed(host: &str, path: &str) -> bool {
    HOSTS.contains(&host)
        && path.starts_with('/')
        && !path.contains("..")
        && path.len() < 300
        && path
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"/_.-?=&%~".contains(&c))
}

/// Where a `Location:` answer from `host` points: `(host, path)`, or `None` if it is not an
/// ordinary https address.
pub fn resolve(host: &str, location: &str) -> Option<(String, String)> {
    let location = location.trim();
    if location.starts_with('/') && !location.starts_with("//") {
        return Some((host.to_owned(), location.to_owned()));
    }
    let rest = location.strip_prefix("https://")?;
    let (to, path) = rest.split_once('/').unwrap_or((rest, ""));
    (!to.contains(['@', ':', '\\'])).then(|| (to.to_ascii_lowercase(), format!("/{path}")))
}

// ---------------------------------------------------------------- finding the game

/// The app id in a Steam link such as `steam://rungameid/1086940`. Shortcuts for games that
/// are not on Steam use enormous ids, which are not store apps, so they give nothing.
pub fn appid_from_uri(uri: &str) -> Option<u32> {
    let uri = uri.trim().trim_matches('"').trim();
    let rest = uri.get(..8).filter(|s| s.eq_ignore_ascii_case("steam://"))?;
    let rest = &uri[rest.len()..];
    let parts: Vec<&str> = rest.split('/').collect();
    let at = match parts.first()?.to_ascii_lowercase().as_str() {
        "rungameid" | "run" | "launch" | "install" | "uninstall" | "gameproperties" | "store"
        | "validate" => 1,
        "nav" if parts.get(1).is_some_and(|v| v.eq_ignore_ascii_case("games")) => 3,
        _ => return None,
    };
    let digits: String = parts
        .get(at)?
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse::<u64>().ok().filter(|n| (1..=u32::MAX as u64).contains(n)).map(|n| n as u32)
}
/// The app id in the arguments of a shortcut to steam.exe: `-applaunch 1086940` or a link.
pub fn appid_from_args(args: &str) -> Option<u32> {
    let mut parts = args.split_whitespace();
    while let Some(p) = parts.next() {
        if p.eq_ignore_ascii_case("-applaunch") {
            return parts
                .next()
                .and_then(|v| v.parse::<u32>().ok())
                .filter(|n| *n > 0);
        }
        if let Some(id) = appid_from_uri(p) {
            return Some(id);
        }
    }
    None
}
/// The app id behind an internet shortcut (`.url`) file.
pub fn appid_from_url_file(bytes: &[u8]) -> Option<u32> {
    let text = if let Some(data) = bytes.strip_prefix(&[255, 254]) {
        String::from_utf16_lossy(
            &data
                .chunks_exact(2)
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
                .collect::<Vec<_>>(),
        )
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    };
    let mut section = false;
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if line.starts_with('[') {
            section = line.eq_ignore_ascii_case("[InternetShortcut]");
        } else if section {
            if let Some((key, value)) = line.split_once('=') {
                if key.trim().eq_ignore_ascii_case("URL") {
                    return appid_from_uri(value);
                }
            }
        }
    }
    None
}
/// A game's name from its shortcut's file name, ready to search for.
pub fn game_name(stem: &str) -> String {
    let mut name = stem.replace('_', " ");
    for tail in [" - Shortcut", " – Shortcut", " - shortcut"] {
        if let Some(v) = name.strip_suffix(tail) {
            name = v.to_owned();
        }
    }
    name.trim_end_matches(['™', '®', ' ']).trim().to_owned()
}

// ---------------------------------------------------------------- searching by name

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    pub id: u32,
    pub name: String,
}
#[derive(Deserialize)]
struct Reply {
    #[serde(default)]
    items: Vec<Item>,
}
#[derive(Deserialize)]
struct Item {
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    id: u64,
}
/// The games in a reply from Steam's store search.
pub fn parse_search(json: &[u8]) -> Vec<Game> {
    let Ok(reply) = serde_json::from_slice::<Reply>(json) else {
        return vec![];
    };
    reply
        .items
        .into_iter()
        .filter(|i| (i.kind.is_empty() || i.kind == "app") && (1..=u32::MAX as u64).contains(&i.id))
        .filter(|i| !i.name.is_empty() && i.name.len() <= 160 && !i.name.chars().any(char::is_control))
        .map(|i| Game {
            id: i.id as u32,
            name: i.name,
        })
        .take(50)
        .collect()
}
/// Lower case words only: punctuation and accents out of the way of the comparison.
pub fn normalize(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        let c = match c {
            'à'..='å' | 'À'..='Å' => 'a',
            'è'..='ë' | 'È'..='Ë' => 'e',
            'ì'..='ï' | 'Ì'..='Ï' => 'i',
            'ò'..='ö' | 'Ò'..='Ö' => 'o',
            'ù'..='ü' | 'Ù'..='Ü' => 'u',
            'ç' | 'Ç' => 'c',
            'ñ' | 'Ñ' => 'n',
            c => c,
        };
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.ends_with(' ') && !out.is_empty() {
            out.push(' ');
        }
    }
    out.trim_end().to_owned()
}
/// Searches to ask the store. It matches the starts of words and forgives nothing, so a typed
/// name is also asked as its words and as shorter beginnings, which is what lets
/// "skyrm" still find Skyrim. Results are sorted out afterwards by `rank`.
pub fn queries(text: &str) -> Vec<String> {
    let full = normalize(text);
    if full.is_empty() {
        return vec![];
    }
    let mut out = vec![full.clone()];
    let mut words: Vec<&str> = full.split(' ').filter(|w| w.chars().count() >= 3).collect();
    words.sort_by_key(|w| std::cmp::Reverse(w.chars().count()));
    for w in words.iter().take(2) {
        out.push((*w).to_owned());
    }
    if let Some(longest) = words.first() {
        let letters: Vec<char> = longest.chars().collect();
        for keep in (3.max(letters.len().saturating_sub(3))..letters.len()).rev() {
            out.push(letters[..keep].iter().collect());
        }
    }
    // One long word may be two run together ("wardogs"). Ask for a few ways of splitting it.
    let letters: Vec<char> = full.chars().collect();
    if !full.contains(' ') && (6..=14).contains(&letters.len()) {
        let splits: Vec<String> = (3..=5.min(letters.len() - 3))
            .map(|at| {
                let (a, b): (String, String) =
                    (letters[..at].iter().collect(), letters[at..].iter().collect());
                format!("{a} {b}")
            })
            .collect();
        out.splice(1..1, splits);
    }
    let mut seen = vec![];
    out.retain(|q| {
        let fresh = !seen.contains(q);
        seen.push(q.clone());
        fresh
    });
    out.truncate(8);
    out
}
/// Percent-encodes a search term for a URL.
pub fn encode(term: &str) -> String {
    term.bytes()
        .map(|c| {
            if c.is_ascii_alphanumeric() || b"-_.~".contains(&c) {
                (c as char).to_string()
            } else {
                format!("%{c:02X}")
            }
        })
        .collect()
}
/// The path that asks the store for games called `term`.
pub fn search_path(term: &str) -> String {
    format!(
        "/api/storesearch/?term={}&l=english&cc=US",
        encode(term)
    )
}
/// Edit distance counting a swap of two neighbouring letters as one mistake.
fn distance(a: &[char], b: &[char]) -> usize {
    let mut rows = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in 0..=a.len() {
        rows[i][0] = i;
    }
    for j in 0..=b.len() {
        rows[0][j] = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (rows[i - 1][j] + 1)
                .min(rows[i][j - 1] + 1)
                .min(rows[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(rows[i - 2][j - 2] + 1);
            }
            rows[i][j] = best;
        }
    }
    rows[a.len()][b.len()]
}
/// How well one typed word matches one word of a name, 0 to 1. A word that is only the start
/// of the name's word counts almost fully, so typing part of a title works.
fn word_match(typed: &str, word: &str) -> f32 {
    let (t, w): (Vec<char>, Vec<char>) = (typed.chars().collect(), word.chars().collect());
    if t.is_empty() || w.is_empty() {
        return 0.;
    }
    let mut best = 0f32;
    // Against the whole word, and against its beginning as long as what was typed (give or
    // take a letter), since a word being typed is not finished yet.
    for len in [w.len(), t.len().saturating_sub(1), t.len(), t.len() + 1] {
        if len == 0 || len > w.len() {
            continue;
        }
        let head = &w[..len];
        let d = distance(&t, head);
        let longest = t.len().max(head.len()) as f32;
        let mut sim = 1. - d as f32 / longest;
        if len < w.len() {
            sim *= 0.92;
        }
        best = best.max(sim);
    }
    best.max(0.)
}
const EXTRAS: [&str; 9] = [
    "soundtrack", "dlc", "demo", "playtest", "bundle", "artbook", "upgrade", "dedicated server",
    "sdk",
];
/// How well `name` matches what was typed. Higher is better.
pub fn score(typed: &str, name: &str) -> u32 {
    let (q, n) = (normalize(typed), normalize(name));
    if q.is_empty() || n.is_empty() {
        return 0;
    }
    // "wardogs" is "War Dogs": spaces are not part of what makes a name.
    let (qs, ns) = (q.replace(' ', ""), n.replace(' ', ""));
    if q == n || qs == ns {
        return 1000;
    }
    let base = if n.starts_with(&q) {
        800
    } else if ns.starts_with(&qs) {
        790
    } else if n.contains(&q) {
        650
    } else if ns.contains(&qs) {
        640
    } else {
        0
    };
    let name_words: Vec<&str> = n.split(' ').collect();
    let typed_words: Vec<&str> = q.split(' ').collect();
    let total: f32 = typed_words
        .iter()
        .map(|t| {
            name_words
                .iter()
                .map(|w| word_match(t, w))
                .fold(0., f32::max)
        })
        .sum();
    let mut score = base.max((total / typed_words.len() as f32 * 500.) as i32);
    if qs.chars().count() >= 5 {
        score = score.max((word_match(&qs, &ns) * 500.) as i32);
    }
    // Several names often share the same words; the plainer one is the likelier one.
    score -= ((n.chars().count() as i32 - q.chars().count() as i32).max(0)).min(60) / 3;
    if EXTRAS.iter().any(|e| n.contains(e) && !q.contains(e)) {
        score -= 250;
    }
    score.max(0) as u32
}
/// The best matches first, without repeats. `limit` games at most.
pub fn rank(typed: &str, games: Vec<Game>, limit: usize) -> Vec<Game> {
    let mut seen = vec![];
    let mut scored: Vec<(u32, Game)> = games
        .into_iter()
        .filter(|g| {
            let fresh = !seen.contains(&g.id);
            seen.push(g.id);
            fresh
        })
        .map(|g| (score(typed, &g.name), g))
        .collect();
    scored.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then(a.1.name.len().cmp(&b.1.name.len()))
            .then(a.1.id.cmp(&b.1.id))
    });
    // Drop things that barely resemble the search, but always keep a few.
    let keep: Vec<_> = scored
        .iter()
        .enumerate()
        .filter(|(i, v)| *i < 3 || v.0 >= 200)
        .map(|(_, v)| v.1.clone())
        .take(limit)
        .collect();
    keep
}

// ---------------------------------------------------------------- where the artwork is

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fit {
    /// Crop to a square around a point `focus` of the way down the picture.
    Fill(f32),
    /// Keep the whole picture, on a transparent square.
    Whole,
}
pub struct Variant {
    pub label: &'static str,
    /// File names to try, in order.
    pub files: &'static [&'static str],
    pub fit: Fit,
}
/// The kinds of artwork shown for every game, besides its Steam community icon.
pub const VARIANTS: [Variant; 5] = [
    Variant {
        label: "Poster",
        files: &["library_600x900.jpg"],
        fit: Fit::Fill(0.3),
    },
    Variant {
        label: "Logo",
        files: &["logo.png", "library_logo.png"],
        fit: Fit::Whole,
    },
    Variant {
        label: "Banner",
        files: &["header.jpg"],
        fit: Fit::Fill(0.5),
    },
    Variant {
        label: "Capsule",
        files: &["capsule_616x353.jpg", "capsule_467x181.jpg"],
        fit: Fit::Fill(0.5),
    },
    Variant {
        label: "Hero",
        files: &["library_hero.jpg"],
        fit: Fit::Fill(0.5),
    },
];
/// Every place a store picture may be, as (host, path), newest server first.
pub fn art_sources(id: u32, files: &[&str]) -> Vec<(String, String)> {
    let mut out = vec![];
    for file in files {
        for (host, dir) in [
            ("shared.akamai.steamstatic.com", "/store_item_assets/steam/apps"),
            ("cdn.akamai.steamstatic.com", "/steam/apps"),
            ("cdn.cloudflare.steamstatic.com", "/steam/apps"),
        ] {
            out.push((host.to_owned(), format!("{dir}/{id}/{file}")));
        }
    }
    out
}
/// The game's page in the Steam community, which shows its icon.
pub fn hub_path(id: u32) -> String {
    format!("/app/{id}?l=english")
}
/// The icon's file name (40 hex digits) in the HTML of a game's community page.
pub fn community_icon(html: &[u8], id: u32) -> Option<String> {
    let text = String::from_utf8_lossy(html);
    let marker = format!("steamcommunity/public/images/apps/{id}/");
    let mut from = 0;
    while let Some(at) = text[from..].find(&marker) {
        let start = from + at + marker.len();
        let hash: String = text[start..]
            .chars()
            .take_while(char::is_ascii_hexdigit)
            .collect();
        if hash.len() == 40 && text[start + 40..].starts_with(".jpg") {
            return Some(hash.to_ascii_lowercase());
        }
        from = start;
    }
    None
}
pub fn icon_sources(id: u32, hash: &str) -> Vec<(String, String)> {
    if hash.len() != 40 || !hash.bytes().all(|c| c.is_ascii_hexdigit()) {
        return vec![];
    }
    [
        "cdn.fastly.steamstatic.com",
        "cdn.cloudflare.steamstatic.com",
        "media.steampowered.com",
    ]
    .into_iter()
    .map(|h| {
        (
            h.to_owned(),
            format!("/steamcommunity/public/images/apps/{id}/{hash}.jpg"),
        )
    })
    .collect()
}

// ---------------------------------------------------------------- the finished icon

/// A downloaded picture as a `SIDE` by `SIDE` icon, premultiplied `0xAARRGGBB`. Pictures that
/// are not JPEG or PNG, or are far too big, give nothing.
pub fn picture(bytes: &[u8], fit: Fit) -> Option<Vec<u32>> {
    if bytes.len() > LARGEST_PICTURE {
        return None;
    }
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        // Pictures with a see-through background are always kept whole.
        return crate::artwork::decode(bytes, SIDE as i32);
    }
    if bytes.starts_with(&[0, 0, 1, 0]) {
        return crate::ico::decode(bytes, SIDE as i32);
    }
    if !bytes.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let mut decoder = jpeg_decoder::Decoder::new(Cursor::new(bytes));
    decoder.read_info().ok()?;
    let info = decoder.info()?;
    let (w, h) = (info.width as usize, info.height as usize);
    if w == 0 || h == 0 || w > LARGEST_SIDE || h > LARGEST_SIDE {
        return None;
    }
    let data = decoder.decode().ok()?;
    let pixels: Vec<u32> = match info.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => data
            .chunks_exact(3)
            .map(|c| 0xff000000 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32)
            .collect(),
        jpeg_decoder::PixelFormat::L8 => data
            .iter()
            .map(|&v| 0xff000000 | (v as u32) * 0x010101)
            .collect(),
        _ => return None,
    };
    if pixels.len() != w * h {
        return None;
    }
    Some(square(&pixels, w, h, fit))
}
fn square(pixels: &[u32], w: usize, h: usize, fit: Fit) -> Vec<u32> {
    match fit {
        Fit::Fill(focus) => {
            let side = w.min(h);
            let x0 = (w - side) / 2;
            let y0 = ((h - side) as f32 * focus.clamp(0., 1.)) as usize;
            let mut crop = Vec::with_capacity(side * side);
            for row in y0..y0 + side {
                crop.extend_from_slice(&pixels[row * w + x0..row * w + x0 + side]);
            }
            crate::raster::scale_frame(&crop, side, side, SIDE, SIDE)
        }
        Fit::Whole => {
            let side = w.max(h);
            let mut canvas = vec![0u32; side * side];
            let (x0, y0) = ((side - w) / 2, (side - h) / 2);
            for row in 0..h {
                canvas[(row + y0) * side + x0..(row + y0) * side + x0 + w]
                    .copy_from_slice(&pixels[row * w..(row + 1) * w]);
            }
            crate::raster::scale_frame(&canvas, side, side, SIDE, SIDE)
        }
    }
}

/// Where things sit in the picker window. All plain numbers, so it can be tested.
///
/// The window lists rows (a game, or a folder). A row has a heading and then its pictures, six
/// to a line. `slots` below is how many places each row needs: its pictures, plus one for a
/// "finding pictures…" note while there is nothing else to show.
pub mod grid {
    pub const WIDTH: i32 = 880;
    pub const HEIGHT: i32 = 640;
    /// Top of the scrolling area (under the search box) and its height.
    pub const TOP: i32 = 92;
    pub const FOOT: i32 = 62;
    pub const VIEW: i32 = HEIGHT - TOP - FOOT;
    pub const THUMB: i32 = 120;
    pub const MARGIN: i32 = 20;
    pub const PITCH: i32 = THUMB + 14;
    /// Pictures on one line.
    pub const PER: usize = 6;
    /// Height of a row's heading.
    pub const HEAD: i32 = 28;
    /// A line of pictures: the picture, its caption, some air.
    pub const LINE: i32 = THUMB + 24 + 14;
    pub fn height(slots: usize) -> i32 {
        HEAD + slots.div_ceil(PER).max(1) as i32 * LINE
    }
    /// Where a row starts, when not scrolled.
    pub fn top(slots: &[usize], row: usize) -> i32 {
        TOP + slots.iter().take(row).map(|&n| height(n)).sum::<i32>()
    }
    pub fn content(slots: &[usize]) -> i32 {
        slots.iter().map(|&n| height(n)).sum()
    }
    pub fn clamp(scroll: i32, slots: &[usize]) -> i32 {
        scroll.clamp(0, (content(slots) - VIEW).max(0))
    }
    /// Top left corner of a picture on screen.
    pub fn tile(slots: &[usize], row: usize, col: usize, scroll: i32) -> (i32, i32) {
        (
            MARGIN + (col % PER) as i32 * PITCH,
            top(slots, row) + HEAD + (col / PER) as i32 * LINE - scroll,
        )
    }
    /// The picture (row, column) under a point, if any. `tiles` is the pictures in each row.
    pub fn hit(x: i32, y: i32, scroll: i32, slots: &[usize], tiles: &[usize]) -> Option<(usize, usize)> {
        if !(TOP..TOP + VIEW).contains(&y) {
            return None;
        }
        for (row, &n) in tiles.iter().enumerate() {
            for col in 0..n {
                let (l, t) = tile(slots, row, col, scroll);
                if (l..l + THUMB).contains(&x) && (t..t + THUMB + 22).contains(&y) {
                    return Some((row, col));
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn games(names: &[&str]) -> Vec<Game> {
        names
            .iter()
            .enumerate()
            .map(|(i, n)| Game {
                id: i as u32 + 1,
                name: (*n).into(),
            })
            .collect()
    }
    #[test]
    fn app_ids_from_steam_links() {
        for (uri, id) in [
            ("steam://rungameid/1086940", Some(1086940)),
            ("\"steam://rungameid/489830\"", Some(489830)),
            ("STEAM://run/12", Some(12)),
            ("steam://launch/570/Dialog", Some(570)),
            ("steam://rungameid/1867240//-windowed", Some(1867240)),
            ("steam://nav/games/details/440", Some(440)),
            ("steam://store/620", Some(620)),
            // Games added to Steam by hand have enormous ids, and are not in the store.
            ("steam://rungameid/12605119805404307456", None),
            ("steam://rungameid/0", None),
            ("steam://open/library", None),
            ("steam://", None),
            ("https://example.com/steam://run/4", None),
            ("steam://rungameid/abc", None),
        ] {
            assert_eq!(appid_from_uri(uri), id, "{uri}");
        }
        assert_eq!(appid_from_args("-applaunch 1245620 -windowed"), Some(1245620));
        assert_eq!(appid_from_args("\"steam://run/12\""), Some(12));
        assert_eq!(appid_from_args("-silent"), None);
        assert_eq!(appid_from_args("-applaunch 0"), None);
    }
    #[test]
    fn app_ids_from_url_files() {
        let file = "[InternetShortcut]\r\nURL=steam://rungameid/1867240\r\nIconFile=C:\\Steam\\a.ico\r\n";
        assert_eq!(appid_from_url_file(file.as_bytes()), Some(1867240));
        let wide: Vec<u8> = [255u8, 254]
            .into_iter()
            .chain(file.encode_utf16().flat_map(|c| c.to_le_bytes()))
            .collect();
        assert_eq!(appid_from_url_file(&wide), Some(1867240));
        assert_eq!(
            appid_from_url_file(b"\xef\xbb\xbf[internetshortcut]\nIconFile=\xff\n URL = steam://run/9"),
            Some(9)
        );
        assert_eq!(appid_from_url_file(b"[Other]\nURL=steam://run/4"), None);
        assert_eq!(appid_from_url_file(b"[InternetShortcut]\nURL=https://example.org"), None);
    }
    #[test]
    fn names_from_shortcut_files() {
        assert_eq!(game_name("Hades"), "Hades");
        assert_eq!(game_name("Elden_Ring - Shortcut"), "Elden Ring");
        assert_eq!(game_name("Portal™ "), "Portal");
    }
    #[test]
    fn reads_the_store_search_reply() {
        let reply = br#"{"total":3,"items":[{"type":"app","name":"The Elder Scrolls V: Skyrim Special Edition","id":489830,"price":{"currency":"USD","initial":3999,"final":799},"tiny_image":"https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/489830/capsule_231x87.jpg?t=1786648247","metascore":"74","platforms":{"windows":true},"streamingvideo":false},{"type":"sub","name":"A bundle","id":5},{"type":"app","name":"","id":6}]}"#;
        let found = parse_search(reply);
        assert_eq!(
            found,
            vec![Game {
                id: 489830,
                name: "The Elder Scrolls V: Skyrim Special Edition".into()
            }]
        );
        assert!(parse_search(b"not json").is_empty());
        assert!(parse_search(br#"{"total":0,"items":[]}"#).is_empty());
    }
    #[test]
    fn a_typed_name_is_asked_several_ways() {
        assert_eq!(queries("skyrm"), ["skyrm", "skyr", "sky"]);
        assert_eq!(queries("  Elden   Ring "), ["elden ring", "elden", "ring", "elde", "eld"]);
        assert!(queries("   ").is_empty());
        assert!(queries("a b").contains(&"a b".to_string()));
        assert!(queries("Witcher 3: Wild Hunt").len() <= 8);
        assert_eq!(search_path("elden ring"), "/api/storesearch/?term=elden%20ring&l=english&cc=US");
    }
    #[test]
    fn misspelled_names_still_find_the_game() {
        let found = games(&[
            "Sky: Children of the Light",
            "The Elder Scrolls V: Skyrim Special Edition",
            "The Elder Scrolls V: Skyrim Anniversary Upgrade",
            "Skyscraper Simulator",
        ]);
        let ranked = rank("skyrm", found.clone(), 8);
        assert_eq!(ranked[0].name, "The Elder Scrolls V: Skyrim Special Edition");
        // Missing, extra and swapped letters.
        for typed in ["skyirm", "skyrimm", "skirim", "elder scrolls skyrm", "skyrim"] {
            let best = rank(typed, found.clone(), 8);
            assert!(best[0].name.contains("Skyrim"), "{typed}: {:?}", best[0]);
            assert!(!best[0].name.contains("Upgrade"), "{typed}");
        }
    }
    #[test]
    fn exact_and_partial_names_rank_sensibly() {
        let found = games(&["Hades II", "Hades", "Hades' Star", "Hades Soundtrack"]);
        let ranked = rank("hades", found, 8);
        assert_eq!(ranked[0].name, "Hades");
        assert_eq!(ranked.last().unwrap().name, "Hades Soundtrack");
        let found = games(&["Portal 2", "Portal", "Portal Stories: Mel"]);
        assert_eq!(rank("portal", found.clone(), 8)[0].name, "Portal");
        assert_eq!(rank("portal 2", found, 8)[0].name, "Portal 2");
        // The same game found by several searches is shown once.
        let twice = vec![
            Game { id: 7, name: "Hades".into() },
            Game { id: 7, name: "Hades".into() },
        ];
        assert_eq!(rank("hades", twice, 8).len(), 1);
    }
    #[test]
    fn unrelated_names_are_dropped_but_a_few_stay() {
        let found = games(&["Hades", "Zebra Crossing", "Quantum Soup", "Banana Farm", "Moon Chess", "Pixel Cat"]);
        let ranked = rank("hades", found, 8);
        assert_eq!(ranked[0].name, "Hades");
        assert!(ranked.len() <= 3);
        assert!(rank("hades", vec![], 8).is_empty());
        assert!(rank("x", games(&["a", "b", "c", "d", "e"]), 2).len() <= 2);
    }
    #[test]
    fn only_steam_servers_are_contacted() {
        assert!(allowed("store.steampowered.com", "/api/storesearch/?term=a%20b&l=english&cc=US"));
        assert!(allowed("cdn.fastly.steamstatic.com", "/steamcommunity/public/images/apps/1/abc.jpg"));
        assert!(!allowed("example.com", "/x"));
        assert!(!allowed("store.steampowered.com.evil.com", "/x"));
        assert!(!allowed("store.steampowered.com", "/../etc"));
        assert!(!allowed("store.steampowered.com", "x"));
        assert!(!allowed("store.steampowered.com", "/a b"));
        assert!(!allowed("store.steampowered.com", "/a\r\nHost: x"));
        for v in VARIANTS.iter() {
            for (host, path) in art_sources(489830, v.files) {
                assert!(allowed(&host, &path), "{host}{path}");
            }
        }
        assert!(allowed("steamcommunity.com", &hub_path(489830)));
    }
    #[test]
    fn finds_the_community_icon_on_the_game_page() {
        let hash = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";
        let html = format!(
            "<img src=\"https://cdn.fastly.steamstatic.com/steamcommunity/public/images/apps/489830/{hash}.jpg\">"
        );
        assert_eq!(community_icon(html.as_bytes(), 489830), Some(hash.into()));
        // Another game's icon, a short name, or no .jpg is not it.
        assert_eq!(community_icon(html.as_bytes(), 440), None);
        let short = "steamcommunity/public/images/apps/5/abc123.jpg";
        assert_eq!(community_icon(short.as_bytes(), 5), None);
        let other = format!("steamcommunity/public/images/apps/5/{hash}.png");
        assert_eq!(community_icon(other.as_bytes(), 5), None);
        let sources = icon_sources(489830, hash);
        assert_eq!(sources.len(), 3);
        assert!(sources.iter().all(|(h, p)| allowed(h, p)));
        assert!(icon_sources(1, "nothex").is_empty());
    }
    /// 96 by 64 pixels: red on the left half, blue on the right.
    fn jpeg() -> &'static [u8] {
        include_bytes!("../tests/pictures/split.jpg")
    }
    #[test]
    fn a_wide_picture_is_cropped_to_a_square_icon() {
        // split.jpg is 96 by 64: red on the left half and blue on the right.
        let icon = picture(jpeg(), Fit::Fill(0.5)).unwrap();
        assert_eq!(icon.len(), SIDE * SIDE);
        // A square from the middle: both colours are there, and nothing is see-through.
        assert!(icon.iter().all(|c| c >> 24 == 255));
        let (left, right) = (icon[SIDE * 128 + 20], icon[SIDE * 128 + SIDE - 20]);
        assert!((left >> 16) & 255 > 200 && left & 255 < 60, "{left:08x}");
        assert!(right & 255 > 200 && (right >> 16) & 255 < 60, "{right:08x}");
    }
    #[test]
    fn a_whole_picture_keeps_its_shape_on_a_clear_square() {
        let icon = picture(jpeg(), Fit::Whole).unwrap();
        assert_eq!(icon.len(), SIDE * SIDE);
        // The picture is wider than tall, so the top and bottom edges stay clear.
        assert_eq!(icon[SIDE * 2 + 128] >> 24, 0);
        assert_eq!(icon[SIDE * (SIDE - 3) + 128] >> 24, 0);
        assert_eq!(icon[SIDE * 128 + 128] >> 24, 255);
    }
    #[test]
    fn pictures_that_are_not_pictures_give_nothing() {
        assert!(picture(b"", Fit::Whole).is_none());
        assert!(picture(b"<html>Not found</html>", Fit::Whole).is_none());
        assert!(picture(&[0xff, 0xd8, 0xff, 0x00, 0x01], Fit::Whole).is_none());
        assert!(picture(&vec![0u8; LARGEST_PICTURE + 1], Fit::Whole).is_none());
    }
    #[test]
    fn png_pictures_are_kept_whole() {
        let px = vec![0xff335577u32; 64 * 32];
        let mut wide = vec![0u32; 64 * 64];
        wide[16 * 64..48 * 64].copy_from_slice(&px);
        let png = crate::artwork::encode(&wide, 64).unwrap();
        let icon = picture(&png, Fit::Fill(0.5)).unwrap();
        assert_eq!(icon.len(), SIDE * SIDE);
        assert!(icon.iter().any(|c| c >> 24 == 255));
    }
    #[test]
    fn the_grid_finds_pictures_under_the_pointer() {
        // Rows of 6, 3 and 14 pictures; the last wraps onto three lines.
        let tiles = [6, 3, 14];
        let slots = tiles;
        for (row, &n) in tiles.iter().enumerate() {
            for col in 0..n {
                let (x, y) = grid::tile(&slots, row, col, 0);
                // Only what is on screen can be hit.
                let shown = y >= grid::TOP && y + grid::THUMB <= grid::TOP + grid::VIEW;
                if shown {
                    assert_eq!(grid::hit(x + 5, y + 5, 0, &slots, &tiles), Some((row, col)));
                    assert_eq!(
                        grid::hit(x + grid::THUMB - 1, y + grid::THUMB - 1, 0, &slots, &tiles),
                        Some((row, col))
                    );
                }
            }
        }
        // Between pictures and past the last one is nothing.
        let (x, y) = grid::tile(&slots, 0, 0, 0);
        assert_eq!(grid::hit(x + grid::THUMB + 3, y + 5, 0, &slots, &tiles), None);
        let (x, y) = grid::tile(&slots, 1, 3, 0);
        assert_eq!(grid::hit(x + 5, y + 5, 0, &slots, &tiles), None);
        // A long row wraps: its seventh picture is on the next line, under the first.
        let (a, b) = (grid::tile(&slots, 2, 0, 0), grid::tile(&slots, 2, grid::PER, 0));
        assert_eq!((b.0, b.1 - a.1), (a.0, grid::LINE));
        // Scrolling moves everything up.
        let scroll = grid::height(6) + grid::height(3);
        let (x, y) = grid::tile(&slots, 2, 4, scroll);
        assert_eq!(grid::hit(x + 5, y + 5, scroll, &slots, &tiles), Some((2, 4)));
        // Nothing above the scrolling area or under it is part of the grid.
        assert_eq!(grid::hit(30, grid::TOP - 5, 0, &slots, &tiles), None);
        assert_eq!(grid::hit(30, grid::TOP + grid::VIEW + 5, 0, &slots, &tiles), None);
    }
    #[test]
    fn scrolling_stays_inside_the_content() {
        assert_eq!(grid::clamp(500, &[3]), 0);
        assert_eq!(grid::clamp(-30, &[6; 9]), 0);
        assert_eq!(grid::clamp(100000, &[6; 9]), grid::content(&[6; 9]) - grid::VIEW);
        assert_eq!(grid::clamp(40, &[6; 9]), 40);
        // An empty row still has room for its note.
        assert_eq!(grid::height(0), grid::height(1));
        assert_eq!(grid::height(7), grid::height(12));
        assert!(grid::height(13) > grid::height(12));
        // Six pictures in a line fit across the window.
        assert!(grid::tile(&[6], 0, 5, 0).0 + grid::THUMB + grid::MARGIN <= grid::WIDTH);
    }
    #[test]
    fn run_together_names_find_their_game() {
        let found = games(&["Ward", "War Dogs: Red's Return", "War Dogs", "Wardens of the Deep", "Wardrobe"]);
        for typed in ["wardogs", "Wardogs", "war dogs", "wardog", "wardgos"] {
            let best = rank(typed, found.clone(), 8);
            assert_eq!(best[0].name, "War Dogs", "{typed}: {:?}", best);
        }
        // Names run together are asked as two words as well.
        let asked = queries("wardogs");
        assert_eq!(asked[0], "wardogs");
        assert!(asked.contains(&"war dogs".to_string()), "{asked:?}");
        assert!(asked.len() <= 8);
        // Short or multi-word searches are not split.
        assert!(!queries("hades").iter().any(|q| q.contains(' ')));
        assert!(!queries("elden ring").iter().any(|q| q == "eld en ring"));
        assert_eq!(score("halflife", "Half-Life"), 1000);
        assert!(score("counterstrike", "Counter-Strike 2") > score("counterstrike", "Counter Pick"));
    }
    #[test]
    fn moved_pages_are_followed_only_to_steam() {
        let to = |h: &str, l: &str| resolve(h, l).filter(|(h, p)| allowed(h, p));
        assert_eq!(
            to("steamcommunity.com", "/app/489830/"),
            Some(("steamcommunity.com".into(), "/app/489830/".into()))
        );
        assert_eq!(
            to("steamcommunity.com", "https://store.steampowered.com/app/1/?x=1"),
            Some(("store.steampowered.com".into(), "/app/1/?x=1".into()))
        );
        assert_eq!(to("steamcommunity.com", "https://evil.example/app/1"), None);
        assert_eq!(to("steamcommunity.com", "http://store.steampowered.com/"), None);
        assert_eq!(to("steamcommunity.com", "//evil.example/x"), None);
        assert_eq!(to("steamcommunity.com", "https://store.steampowered.com@evil.example/x"), None);
        assert_eq!(to("steamcommunity.com", "https://store.steampowered.com:8443/x"), None);
        assert_eq!(to("steamcommunity.com", ""), None);
    }
}
