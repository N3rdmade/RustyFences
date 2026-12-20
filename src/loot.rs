// RustyLoot's public, read-only offer models. No account or checkout access.
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const KIND: u8 = 3;
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Offer {
    pub id: String,
    pub title: String,
    pub platform: String,
    pub url: String,
    pub worth: String,
    pub starts: String,
    pub ends: String,
    pub upcoming: bool,
    pub membership: bool,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub owned: bool,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Claim {
    pub offer: Offer,
    pub recorded_at: String,
    #[serde(default)]
    pub confirmed: bool,
}
fn field<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("").trim()
}
fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(180).collect()
}
// Only open HTTPS pages on known giveaway/store domains. No arbitrary protocol,
// credentials, executable command, port, or backslash can enter the shell.
pub fn safe_url(s: &str) -> bool {
    if s.len() > 2048 || s.chars().any(|c| c.is_whitespace() || c.is_control() || c == '\\') {
        return false;
    }
    let Some(rest) = s.strip_prefix("https://") else { return false };
    let host = rest.split('/').next().unwrap_or("");
    matches!(host, "store.epicgames.com" | "store.steampowered.com" | "www.gog.com"
        | "gog.com" | "gaming.amazon.com" | "luna.amazon.com" | "www.indiegala.com"
        | "freebies.indiegala.com" | "www.gamerpower.com" | "www.gamerpower.net"
        | "gamerpower.com" | "gamerpower.net" | "itch.io" | "www.microsoft.com"
        | "www.xbox.com" | "www.humblebundle.com" | "gaming.amazon.co.uk" | "gaming.amazon.de" | "luna.amazon.co.uk" | "luna.amazon.de" | "luna.amazon.ca")
}
// Epic publishes UTC timestamps, including its announced future promotion windows.
// 'now' is a UTC ISO timestamp, whose first 19 characters compare chronologically.
pub fn parse_epic(v: &Value, now: &str) -> Option<Vec<Offer>> {
    let entries = v["data"]["Catalog"]["searchStore"]["elements"].as_array()?;
    let mut offers = Vec::new();
    for g in entries {
        let title = clean(field(g, "title"));
        let id = field(g, "id");
        if title.is_empty() || id.is_empty() { continue; }
        let price = &g["price"]["totalPrice"];
        let original = price["originalPrice"].as_u64().unwrap_or(0);
        if original == 0 { continue; }
        let slug = g["catalogNs"]["mappings"].as_array().and_then(|m| m.first())
            .map(|m| field(m, "pageSlug")).filter(|s| !s.is_empty())
            .or_else(|| Some(field(g, "productSlug")).filter(|s| !s.is_empty()))
            .unwrap_or("").trim_end_matches("/home");
        let url = if !slug.is_empty() && slug.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            format!("https://store.epicgames.com/en-US/p/{slug}")
        } else { "https://store.epicgames.com/en-US/free-games".into() };
        for (key, upcoming) in [("promotionalOffers", false), ("upcomingPromotionalOffers", true)] {
            let Some(groups) = g["promotions"][key].as_array() else {continue};
            for group in groups {
                let Some(promos) = group["promotionalOffers"].as_array() else {continue};
                for promo in promos {
                    let start = field(promo, "startDate");
                    let end = field(promo, "endDate");
                    let (Some(a), Some(b)) = (start.get(..19), end.get(..19)) else {continue};
                    if promo["discountSetting"]["discountPercentage"].as_u64() != Some(0) ||
                        b <= now || a >= b {continue}
                    if upcoming {
                        if a <= now {continue}
                    } else if a > now || price["discountPrice"].as_u64() != Some(0) {continue}
                    let offer = Offer { id: format!("epic:{id}"), title: title.clone(),
                        platform: "Epic".into(), url: url.clone(),
                        worth: clean(field(&price["fmtPrice"], "originalPrice")),
                        starts: start.to_owned(), ends: end.to_owned(), upcoming, membership: false,
                        image: epic_image(g), owned: false };
                    if !offers.iter().any(|old: &Offer| old.id == offer.id && old.upcoming == upcoming) {
                        offers.push(offer);
                    }
                }
            }
        }
    }
    Some(offers)
}
fn epic_image(game: &Value) -> String {
    let Some(images) = game["keyImages"].as_array() else { return String::new() };
    ["OfferImageWide", "DieselStoreFrontWide", "Thumbnail", "OfferImageTall"]
        .iter().find_map(|kind| images.iter().find(|i| field(i, "type") == *kind)
            .map(|i| field(i, "url")).filter(|url| image_url(url).is_some()))
        .unwrap_or("").to_string()
}
pub fn image_url(s: &str) -> Option<(&str, &str)> {
    if s.len() > 2048 || s.chars().any(|c| c.is_whitespace() || c.is_control() || c == '\\') {
        return None;
    }
    let (host, path) = s.strip_prefix("https://")?.split_once('/')?;
    let allowed = ["epicgames.com", "steamstatic.com", "gog-statics.com",
        "media-amazon.com", "ssl-images-amazon.com", "indiegala.com"]
        .iter().any(|d| host == *d || host.strip_suffix(*d).is_some_and(|p| p.ends_with('.')));
    if !allowed || host.contains('@') || host.contains(':') || host.contains('%') { return None; }
    Some((host, path))
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Snapshot {
    pub updated: String,
    pub checked: String,
    pub busy: bool,
    pub auto_claim: bool,
    pub games: Vec<Offer>,
    pub claims: Vec<Claim>,
}
impl Snapshot {
    pub fn validate(&mut self) {
        fn good(o: &Offer) -> bool {
            !o.title.trim().is_empty() && o.title.len() <= 512 && o.id.len() <= 2048 &&
                matches!(o.platform.as_str(), "Epic" | "Steam" | "GOG" | "Prime Gaming" | "IndieGala") &&
                (o.url.is_empty() || safe_url(&o.url))
        }
        self.games.retain(|o| good(o) && !o.url.is_empty());
        self.games.truncate(250);
        self.claims.retain(|c| good(&c.offer) && c.confirmed);
        self.claims.truncate(2000);
    }
}
fn title_key(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}
pub fn same(a: &Offer, b: &Offer) -> bool {
    a.id == b.id || (a.platform == b.platform && title_key(&a.title) == title_key(&b.title))
}
pub fn merge(epic: &[Offer], other: &[Offer]) -> Vec<Offer> {
    let mut out = epic.to_vec();
    for offer in other {
        if !out.iter().any(|o| o.upcoming == offer.upcoming && same(o, offer)) {
            out.push(offer.clone());
        }
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn blocks_unknown_or_tricky_urls() {
        assert!(safe_url("https://store.steampowered.com/app/12/test"));
        for u in ["http://www.gog.com/game/x", "https://www.gog.com.evil/x",
            "https://www.gog.com@evil/x", "https://www.gog.com:443/x", "file:///a.exe",
            "https://www.gog.com\\evil/x", "https://www.gog.com/a b"] {
            assert!(!safe_url(u), "{u}");
        }
    }
    #[test]
    fn epic_windows_and_price() {
        let mut game = json!({"title":"Adventure","id":"a","productSlug":"adventure",
            "price":{"totalPrice":{"originalPrice":2000,"discountPrice":0}},
            "promotions":{"promotionalOffers":[{"promotionalOffers":[{"startDate":"2026-01-01T00:00:00Z",
                "endDate":"2026-01-08T00:00:00Z","discountSetting":{"discountPercentage":0}}]}],
                "upcomingPromotionalOffers":[{"promotionalOffers":[{"startDate":"2026-01-08T00:00:00Z",
                "endDate":"2026-01-15T00:00:00Z","discountSetting":{"discountPercentage":0}}]}]}});
        let wrap = |g: Value| json!({"data":{"Catalog":{"searchStore":{"elements":[g]}}}});
        let a = parse_epic(&wrap(game.clone()), "2026-01-03T00:00:00").unwrap();
        assert_eq!(a.len(),2);
        assert!(!a[0].upcoming && a[1].upcoming);
        game["price"]["totalPrice"]["discountPrice"] = json!(100);
        assert_eq!(parse_epic(&wrap(game), "2026-01-03T00:00:00").unwrap().len(),1);
    }
}
