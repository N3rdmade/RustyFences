// SteamGridDB (steamgriddb.com): community-made icons for games. Its API needs a free key from
// the person's own account, sent as `Authorization: Bearer <key>`. Nothing here touches Windows
// or the network, so it is all tested.
//
//   GET /api/v2/search/autocomplete/{term}   games by name        -> data: [{id, name, ...}]
//   GET /api/v2/games/steam/{appid}          a game by Steam id   -> data: {id, name, ...}
//   GET /api/v2/icons/game/{id}              icons of a game      -> data: [{url, thumb, style, mime, ...}]
//   GET /api/v2/icons/steam/{appid}          the same, by Steam id
use crate::steam::{self, Game};
use serde_json::Value;

pub const HOST: &str = "www.steamgriddb.com";
/// Where a person makes their key.
pub const KEY_PAGE: &str = "https://www.steamgriddb.com/profile/preferences";

/// A key as pasted: letters, digits, `-` and `_` only, so nothing else can ever travel in a
/// request header.
pub fn valid_key(text: &str) -> Option<String> {
    let key = text.trim().trim_matches('"');
    let ok = (16..=64).contains(&key.len())
        && key
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_');
    ok.then(|| key.to_owned())
}

/// Picture servers are `cdn.steamgriddb.com`, `cdn2.steamgriddb.com` and so on.
fn picture_server(host: &str) -> bool {
    host.strip_suffix(".steamgriddb.com")
        .and_then(|name| name.strip_prefix("cdn"))
        .is_some_and(|rest| rest.len() <= 3 && rest.bytes().all(|c| c.is_ascii_digit()))
}
/// Whether `host` and `path` are somewhere the picker may fetch from.
pub fn allowed(host: &str, path: &str) -> bool {
    let plain = path.starts_with('/')
        && !path.contains("..")
        && path.len() < 400
        && path
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"/_.-?=&%~".contains(&c));
    plain && ((host == HOST && path.starts_with("/api/v2/")) || picture_server(host))
}

pub fn search_path(term: &str) -> String {
    format!("/api/v2/search/autocomplete/{}", steam::encode(term))
}
pub fn game_path(appid: u32) -> String {
    format!("/api/v2/games/steam/{appid}")
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// A SteamGridDB game id.
    Game(u32),
    /// A Steam app id.
    Steam(u32),
}
pub fn icons_path(target: Target) -> String {
    match target {
        Target::Game(id) => format!("/api/v2/icons/game/{id}"),
        Target::Steam(id) => format!("/api/v2/icons/steam/{id}"),
    }
}

fn data(json: &[u8]) -> Option<Value> {
    let mut reply: Value = serde_json::from_slice(json).ok()?;
    if reply.get("success") == Some(&Value::Bool(false)) {
        return None;
    }
    Some(reply.get_mut("data")?.take())
}
fn game(item: &Value) -> Option<Game> {
    let id = item.get("id")?.as_u64().filter(|&v| (1..=u32::MAX as u64).contains(&v))?;
    let name = item.get("name")?.as_str()?;
    (!name.is_empty() && name.len() <= 160 && !name.chars().any(char::is_control)).then(|| Game {
        id: id as u32,
        name: name.to_owned(),
    })
}
/// The games in a reply to a search.
pub fn parse_games(json: &[u8]) -> Vec<Game> {
    data(json)
        .and_then(|d| Some(d.as_array()?.iter().filter_map(game).take(50).collect()))
        .unwrap_or_default()
}
/// The game in a reply to a lookup by Steam id.
pub fn parse_game(json: &[u8]) -> Option<Game> {
    game(&data(json)?)
}

/// One icon on offer: where to get it (the full picture, then its small preview) and a caption.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Icon {
    pub label: String,
    pub sources: Vec<(String, String)>,
}
/// `https://host/path` as (host, path), if it is a picture server and nothing else.
pub fn picture_source(url: &str) -> Option<(String, String)> {
    let (host, path) = steam::resolve("", url).filter(|_| url.starts_with("https://"))?;
    allowed(&host, &path).then_some((host, path))
}
/// The icons in a reply to a request for a game's icons. Official ones come first, and
/// pictures that are not PNG, ICO or JPEG, or are marked for adults or as a joke, are left out.
pub fn parse_icons(json: &[u8]) -> Vec<Icon> {
    let Some(Value::Array(items)) = data(json) else {
        return vec![];
    };
    let mut icons: Vec<(bool, Icon)> = vec![];
    for item in items.iter().take(100) {
        let flag = |name: &str| item.get(name).and_then(Value::as_bool).unwrap_or(false);
        if flag("nsfw") || flag("humor") || flag("epilepsy") {
            continue;
        }
        let mime = item.get("mime").and_then(Value::as_str).unwrap_or("image/png");
        if !["image/png", "image/vnd.microsoft.icon", "image/x-icon", "image/jpeg"].contains(&mime) {
            continue;
        }
        let sources: Vec<(String, String)> = ["url", "thumb"]
            .iter()
            .filter_map(|k| picture_source(item.get(*k)?.as_str()?))
            .collect();
        if sources.is_empty() {
            continue;
        }
        let style = item.get("style").and_then(Value::as_str).unwrap_or("");
        let label = match style {
            "" => "Icon".to_owned(),
            s => {
                let mut c = s.chars();
                c.next()
                    .map(|f| f.to_uppercase().chain(c).take(12).collect())
                    .unwrap_or_default()
            }
        };
        icons.push((style == "official", Icon { label, sources }));
    }
    // Stable: the site's own order (best rated first) is kept within each group.
    icons.sort_by_key(|(official, _)| !*official);
    icons.into_iter().map(|(_, i)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_checked_before_they_are_sent() {
        let key = "0123456789abcdef0123456789abcdef";
        assert_eq!(valid_key(key).as_deref(), Some(key));
        assert_eq!(valid_key(&format!("  {key}\r\n")).as_deref(), Some(key));
        assert_eq!(valid_key(&format!("\"{key}\"")).as_deref(), Some(key));
        assert_eq!(valid_key("short"), None);
        assert_eq!(valid_key(&format!("{key}\r\nX-Evil: 1")), None);
        assert_eq!(valid_key(&format!("{key} {key}")), None);
        assert_eq!(valid_key(&"a".repeat(65)), None);
        assert_eq!(valid_key("https://www.steamgriddb.com/profile/preferences/api"), None);
    }
    #[test]
    fn only_steamgriddb_is_contacted() {
        assert!(allowed(HOST, "/api/v2/search/autocomplete/war%20dogs"));
        assert!(allowed(HOST, "/api/v2/icons/steam/489830"));
        assert!(allowed("cdn2.steamgriddb.com", "/icon/abc.png"));
        assert!(allowed("cdn.steamgriddb.com", "/icon_thumb/abc.png?x=1"));
        assert!(!allowed(HOST, "/profile/preferences"));
        assert!(!allowed(HOST, "/api/v2/../x"));
        assert!(!allowed("steamgriddb.com", "/api/v2/x"));
        assert!(!allowed("cdn.steamgriddb.com.evil.example", "/x.png"));
        assert!(!allowed("cdnx.steamgriddb.com", "/x.png"));
        assert!(!allowed("evil.example", "/api/v2/x"));
        assert!(!allowed("cdn2.steamgriddb.com", "/a b.png"));
    }
    #[test]
    fn request_paths() {
        assert_eq!(search_path("War Dogs"), "/api/v2/search/autocomplete/War%20Dogs");
        assert_eq!(game_path(489830), "/api/v2/games/steam/489830");
        assert_eq!(icons_path(Target::Game(5)), "/api/v2/icons/game/5");
        assert_eq!(icons_path(Target::Steam(5)), "/api/v2/icons/steam/5");
        assert!(allowed(HOST, &search_path("Pokémon / Red & Blue?")));
    }
    #[test]
    fn reads_a_search_reply() {
        let reply = br#"{"success":true,"data":[{"id":5254,"name":"War Dogs","types":["steam"],"verified":true},{"id":5255,"name":"","types":[]},{"id":0,"name":"Zero"},{"id":7,"name":"Warhammer: Vermintide 2","types":["steam","gog"],"verified":false}]}"#;
        assert_eq!(
            parse_games(reply),
            vec![
                Game { id: 5254, name: "War Dogs".into() },
                Game { id: 7, name: "Warhammer: Vermintide 2".into() },
            ]
        );
        assert!(parse_games(br#"{"success":false,"errors":["Unauthorized"]}"#).is_empty());
        assert!(parse_games(b"<html>").is_empty());
        assert!(parse_games(br#"{"success":true,"data":null}"#).is_empty());
    }
    #[test]
    fn reads_a_game_reply() {
        let reply = br#"{"success":true,"data":{"id":5254,"name":"War Dogs","types":["steam"],"verified":true}}"#;
        assert_eq!(parse_game(reply), Some(Game { id: 5254, name: "War Dogs".into() }));
        assert_eq!(parse_game(br#"{"success":false,"errors":["Game not found"]}"#), None);
    }
    #[test]
    fn reads_an_icon_reply() {
        let reply = br#"{"success":true,"page":0,"total":5,"limit":50,"data":[
            {"id":1,"score":0,"style":"custom","width":256,"height":256,"nsfw":false,"humor":false,"mime":"image/png","url":"https://cdn2.steamgriddb.com/icon/aaa.png","thumb":"https://cdn2.steamgriddb.com/icon_thumb/aaa.png","author":{"name":"x"}},
            {"id":2,"style":"official","nsfw":false,"humor":false,"mime":"image/vnd.microsoft.icon","url":"https://cdn2.steamgriddb.com/icon/bbb.ico","thumb":"https://cdn2.steamgriddb.com/icon_thumb/bbb.png"},
            {"id":3,"style":"custom","nsfw":true,"mime":"image/png","url":"https://cdn2.steamgriddb.com/icon/ccc.png"},
            {"id":4,"style":"custom","mime":"image/webp","url":"https://cdn2.steamgriddb.com/icon/ddd.webp"},
            {"id":5,"style":"custom","mime":"image/png","url":"https://evil.example/icon/eee.png"},
            {"id":6,"style":"custom","mime":"image/png","url":"http://cdn2.steamgriddb.com/icon/fff.png"},
            {"id":7,"mime":"image/png","url":"https://cdn2.steamgriddb.com/icon/ggg.png"}
        ]}"#;
        let icons = parse_icons(reply);
        let labels: Vec<_> = icons.iter().map(|i| i.label.as_str()).collect();
        // The official one is first; adult, webp and foreign-server pictures are gone.
        assert_eq!(labels, ["Official", "Custom", "Icon"]);
        assert_eq!(
            icons[0].sources,
            vec![
                ("cdn2.steamgriddb.com".to_owned(), "/icon/bbb.ico".to_owned()),
                ("cdn2.steamgriddb.com".to_owned(), "/icon_thumb/bbb.png".to_owned()),
            ]
        );
        assert!(parse_icons(br#"{"success":true,"data":[]}"#).is_empty());
        assert!(parse_icons(br#"{"success":false}"#).is_empty());
    }
    #[test]
    fn picture_addresses() {
        assert_eq!(
            picture_source("https://cdn2.steamgriddb.com/icon/a.png"),
            Some(("cdn2.steamgriddb.com".into(), "/icon/a.png".into()))
        );
        assert_eq!(picture_source("https://cdn2.steamgriddb.com@evil.example/a.png"), None);
        assert_eq!(picture_source("//cdn2.steamgriddb.com/a.png"), None);
        assert_eq!(picture_source("/icon/a.png"), None);
    }
}
