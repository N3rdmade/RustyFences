// RustyLoot's public, read-only offer models. No account or checkout access.
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const KIND: u8 = 3;

#[derive(Clone,Debug,Default,Serialize,Deserialize,PartialEq,Eq)]
pub struct SteamTraits{
    pub mature:bool,
    pub disclosed:bool,
    pub rating:Option<u8>,
    pub tags:Vec<String>,
}
impl SteamTraits{
    pub fn product(&mut self,html:&str){
        self.disclosed=html.contains("AI Generated Content Disclosure") || html.contains("AI-Generated Content Disclosure");
        self.mature|=html.contains("Mature Content Description");
        self.tags=html.split("<a ").skip(1).filter_map(|part|{
            let (tag,body)=part.split_once('>')?;
            if !attr(tag,"class")?.split_ascii_whitespace().any(|v|v=="app_tag"){return None}
            Some(entities(body.split('<').next()?.trim()).to_lowercase())
        }).take(30).collect();
    }
    pub fn skip(&self,ai:bool,mature:bool,min:u8,tags:&str)->bool{
        (ai && self.disclosed) || (mature && self.mature) ||
        (min>0 && self.rating.map_or(true,|rating|rating<min)) ||
        tags.split(',').map(str::trim).filter(|t|!t.is_empty()).any(|t|self.tags.contains(&t.to_lowercase()))
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Offer {
    #[serde(default)]
    pub dlc: bool,
    #[serde(default)]
    pub description: String,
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
    pub review: bool,
    #[serde(default)]
    pub image: String,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub image_fallback: Option<String>,
    #[serde(default)]
    pub owned: bool,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub steam: Option<SteamTraits>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Claim {
    pub offer: Offer,
    pub recorded_at: String,
    #[serde(default)]
    pub confirmed: bool,
    #[serde(default)]
    pub code_saved: bool,
    #[serde(default)]
    pub already_owned: bool,
}
impl Offer {
    pub fn addon(&self)->bool {
        self.dlc || self.title.starts_with("DLC · ") ||
            self.title.to_ascii_lowercase().split(|c:char|!c.is_alphanumeric()).any(|s|s=="dlc")
    }
    pub fn collectable(&self)->bool { !self.upcoming && !self.review && !self.owned }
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
        if g["countriesBlacklist"].as_array().is_some_and(|a|a.iter().any(|v|v=="US")) {continue}
        if title.is_empty() || id.is_empty() { continue; }
        let dlc=matches!(field(g,"offerType"),"DLC"|"ADD_ON"|"ADDON") ||
            g["categories"].as_array().is_some_and(|a|a.iter().any(|v|matches!(field(v,"path"),"addons"|"dlc"|"addons/dlc")));
        if field(g,"offerType")=="DEMO"{continue}
        let description=clean(field(g,"description"));
        let price = &g["price"]["totalPrice"];
        let original = price["originalPrice"].as_u64().unwrap_or(0);

        let mappings=if dlc{[g["offerMappings"].as_array(),None]}else{[g["catalogNs"]["mappings"].as_array(),g["offerMappings"].as_array()]};
        let slug = mappings
            .into_iter().flatten().flatten().map(|m| field(m, "pageSlug"))
            .chain(std::iter::once(field(g,"productSlug")))
            .map(|s| s.trim_matches('/').split('/').next().unwrap_or(""))
            .find(|s| !s.is_empty() && *s != "home" && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .unwrap_or("");
        let route=if g["categories"].as_array().is_some_and(|a|a.iter().any(|v| field(v,"path")=="bundles")){"bundle"}else{"p"};
        let url = if !slug.is_empty() && slug.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            format!("https://store.epicgames.com/en-US/{route}/{slug}")
        } else { "https://store.epicgames.com/en-US/free-games".into() };
        let total_zero=price["discountPrice"].as_u64()==Some(0);
        let normal=original>0;
        if normal && total_zero && (dlc || matches!(field(g,"offerType"),"BASE_GAME"|"BUNDLE"))
            && !slug.is_empty() && !slug.ends_with("-mobile") && !slug.ends_with("-ios") && !slug.ends_with("-android") {
            let end=g["price"]["lineOffers"].as_array().into_iter().flatten()
                .flat_map(|line|line["appliedRules"].as_array().into_iter().flatten())
                .map(|rule|field(rule,"endDate")).filter(|end|end.get(..19).is_some_and(|t|t>now)).min();
            if let Some(end)=end {
                offers.push(Offer{dlc,description:description.clone(),id:format!("epic:{id}"),title:title.clone(),platform:"Epic".into(),url:url.clone(),
                    worth:epic_value(price),ends:end.into(),image:epic_image(g),..Default::default()});
            }
        }
        for (key, upcoming) in [("promotionalOffers", false), ("upcomingPromotionalOffers", true)] {
            let Some(groups) = g["promotions"][key].as_array() else {continue};
            for group in groups {
                let Some(promos) = group["promotionalOffers"].as_array() else {continue};
                for promo in promos {
                    let start = field(promo, "startDate");
                    let end = field(promo, "endDate");
                    let (Some(a), Some(b)) = (start.get(..19), end.get(..19)) else {continue};
                    if (upcoming && promo["discountSetting"]["discountPercentage"].as_u64() != Some(0)) ||
                        b <= now || a >= b {continue}
                    if upcoming {
                        if a <= now {continue}
                    } else if a > now || (!normal && promo["discountSetting"]["discountPercentage"].as_u64()!=Some(0)) || slug.is_empty() || price["discountPrice"].as_u64() != Some(0) {continue}
                    let offer = Offer { dlc, description:description.clone(), id: format!("epic:{id}"), title: title.clone(),
                        platform: "Epic".into(), url: url.clone(),
                        worth: epic_value(price),
                        starts: start.to_owned(), ends: end.to_owned(), upcoming, membership: false, review:false,
                        image: epic_image(g), image_fallback:None, owned: false, steam:None };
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
    ["OfferImageWide", "DieselStoreFrontWide", "VaultClosed", "Thumbnail", "OfferImageTall"]
        .iter().find_map(|kind| images.iter().find(|i| field(i, "type") == *kind)
            .map(|i| field(i, "url")).filter(|url| image_url(url).is_some()))
        .unwrap_or("").to_string()
}
pub fn image_url(s: &str) -> Option<(&str, &str)> {
    if s.len() > 2048 || s.chars().any(|c| c.is_whitespace() || c.is_control() || c == '\\') {
        return None;
    }
    let (host, path) = s.strip_prefix("https://")?.split_once('/')?;
    let allowed = ["epicgames.com", "unrealengine.com", "steamstatic.com", "gog-statics.com",
        "media-amazon.com", "ssl-images-amazon.com", "amazon.com", "amazon-luna.com",
        "cloudfront.net","twitchcdn.net","jtvnw.net","twitch.tv","twitch.com","amazonaws.com","images-amazon.com", "indiegala.com", "www.indiegalacdn.com"]
        .iter().any(|d| host == *d || host.strip_suffix(*d).is_some_and(|p| p.ends_with('.')));
    let grid=host!="www.steamgriddb.com" && crate::sgdb::allowed(host,&format!("/{path}"));
    if (!allowed && !grid) || host.contains('@') || host.contains(':') || host.contains('%') { return None; }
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
        self.claims.retain(|c| good(&c.offer));
        self.claims.truncate(2000);
    }
}
pub(crate) fn title_key(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}
pub(crate) fn prime_title(s:&str)->String{
    title_key(&s.replace(['™','®','©'],""))
}
pub(crate) fn prime_destination(o:&Offer)->&'static str{
    let slug=o.url.split("/claims/").nth(1).unwrap_or("").split('/').next().unwrap_or("").to_ascii_lowercase();
    if slug.ends_with("-epic")||slug.ends_with("-epic-games"){"Epic"}else if slug.ends_with("-gog"){"GOG"}
    else if slug.ends_with("-microsoft"){"Microsoft"}else if slug.ends_with("-legacy"){"Legacy Games"}
    else if slug.ends_with("-aga") || slug=="home"{"Amazon Games"}else{"Prime Gaming"}
}
pub fn same(a: &Offer, b: &Offer) -> bool {
    if a.platform!=b.platform{return false}
    if a.platform=="Prime Gaming" && prime_destination(a)!=prime_destination(b){return false}
    if !a.id.is_empty() && a.id==b.id{return true}
    if a.addon()!=b.addon(){return false}
    if a.platform=="Steam" && !a.id.is_empty() && !b.id.is_empty(){return false}
    if a.platform=="Prime Gaming"{
        // Direct Amazon claims can appear as both /home and a product page.
        // A matching title alone must never hide another store's entitlement.
        if a.url==b.url && !a.url.is_empty() && !a.url.ends_with("/claims/home"){return true}
        let dest=prime_destination(a);
        let title=prime_title(&a.title);
        return dest!="Prime Gaming" && dest==prime_destination(b) &&
            !title.is_empty() && title==prime_title(&b.title);
    }
    let key=prime_title(&a.title);
    !key.is_empty() && key==prime_title(&b.title)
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

// Source adapters independently implemented from public store pages, informed by
// spin311/website's MIT-licensed free-games adapters. See RUSTYLOOT-SOURCES.md.
fn entities(s: &str) -> String {
    s.replace("&amp;", "&").replace("&quot;", "\"").replace("&#39;", "'")
        .replace("&lt;", "<").replace("&gt;", ">").replace("&nbsp;", " ")
}
fn attr<'a>(tag: &'a str, key: &str) -> Option<&'a str> {
    let pattern=format!("{key}=\"");
    let value=tag.split_once(&pattern)?.1;
    value.split_once('"').map(|v|v.0)
}
fn tag_text<'a>(html: &'a str, class: &str) -> Option<&'a str> {
    let i=html.find(&format!("class=\"{class}\""))?;
    let rest=html[i..].split_once('>')?.1;
    Some(rest.split_once('<')?.0.trim())
}
/// Games and DLC in the actual 100%-off, zero-final-price search results.
pub fn parse_steam(html: &str) -> Option<Vec<Offer>> {
    if !html.contains("search_result_container") {return None}
    let mut out=Vec::new();
    for piece in html.split("<a").skip(1) {
        let Some((tag,body))=piece.split_once('>') else{continue};
        if !attr(tag,"class").is_some_and(|s|s.split_whitespace().any(|x|x=="search_result_row")) {continue}
        let row=body.split("</a>").next().unwrap_or("");
        let Some(discount)=row.split('<').find(|t|t.contains("search_discount_block")&&t.contains("data-discount="))else{continue};
        let discount=discount.split('>').next().unwrap_or("");
        if attr(discount,"data-discount")!=Some("100")||attr(discount,"data-price-final")!=Some("0"){continue}
        let Some(id)=attr(tag,"data-ds-appid").filter(|s|!s.is_empty()&&s.bytes().all(|c|c.is_ascii_digit()))else{continue};
        let Some(title)=tag_text(row,"title") else{continue};
        let title=clean(&entities(title));if title.is_empty(){continue}
        let worth=tag_text(row,"discount_original_price").map(entities).unwrap_or_default();
        
        let image= row.split("<img").nth(1).and_then(|s|s.split('>').next()).and_then(|s|attr(s,"src"))
          .map(|s|entities(s.split('?').next().unwrap_or("")).replace("capsule_sm_120.jpg","header.jpg")).filter(|s|image_url(s).is_some()).unwrap_or_default();
        let mature=attr(tag,"data-ds-descids").is_some_and(|ids|ids.bytes().any(|c|c.is_ascii_digit()));
        let rating=row.split_once("% of the") .and_then(|(before,_)|before.rsplit(|c:char|!c.is_ascii_digit()).next()?.parse::<u8>().ok()).filter(|x|*x<=100);
        let steam=Some(SteamTraits{mature,rating,..Default::default()});
        out.push(Offer{id:format!("steam:{id}"),title,steam,platform:"Steam".into(),url:format!("https://store.steampowered.com/app/{id}/"),worth,image,..Default::default()});
    }
    Some(out)
}
/// Free weekends and demos are never included as free-to-keep. Require an explicit
/// permanent-offer message on the product page before displaying a Steam candidate.
pub fn steam_permanent(html:&str)->bool {
    let lower=html.to_ascii_lowercase();
    lower.contains("free to keep") || lower.contains("keep this game forever") ||
        lower.contains("keep the game forever") || lower.contains("keep it forever") ||
        lower.contains("free to keep if")
}
pub fn parse_gog(html:&str, now:&str)->Option<Vec<Offer>> {
    let script=html.split("id=\"gogcom-store-state\"").nth(1)?.split_once('>')?.1.split_once("</script>")?.0;
    let state:Value=serde_json::from_str(script).ok()?;
    let map=state.as_object()?;
    let sections=map.iter().find(|(k,_)|k.split('?').next().unwrap_or("").contains("/v1/pages/")&&!k.split('?').next().unwrap_or("").contains("/sections/"))?.1["body"]["sections"].as_array()?;
    let Some(section)=sections.iter().find(|x|field(x,"sectionType")=="GIVEAWAY_SECTION")else{return Some(vec![])};
    let id=field(section,"sectionId");if id.is_empty(){return None}
    let suffix=format!("/sections/{id}");
    let properties=&map.iter().find(|(k,_)|k.split('?').next().unwrap_or("").ends_with(&suffix))?.1["body"]["properties"];
    let product=&properties["product"];
    if !product.is_object(){return Some(vec![])}
    let slug=field(product,"slug");
    let title=clean(field(product,"title"));
    let title=if title.is_empty(){slug.replace('_'," ").replace('-'," ")}else{title};
    if title.is_empty(){return None}
    let end=field(properties,"endDate");
    if !end.is_empty() && end.get(..19).is_none_or(|date|date<=now){return Some(vec![])}
    let image=["coverHorizontal","image"].iter().map(|k|field(product,k)).find(|x|image_url(x).is_some()).unwrap_or("");
    Some(vec![Offer{id:format!("gog:{}",if slug.is_empty(){&title}else{slug}),title,platform:"GOG".into(),url:"https://www.gog.com/en/".into(),ends:end.into(),image:image.into(),..Default::default()}])
}
#[test]
fn steam_rejects_sales_and_requires_permanent_offer() {
    let row=|discount:&str,price:&str,app:&str|format!(r#"<a class="search_result_row" data-ds-appid="{app}"><span class="title">Game</span><div class="search_discount_block" data-discount="{discount}" data-price-final="{price}"><div class="discount_original_price">$10.00</div></div></a>"#);
    let html=format!("search_result_container {} {} {}",row("80","200","10"),row("100","0","11"),row("100","0","12,13"));
    let list=parse_steam(&html).unwrap();
    assert_eq!(list.len(),1);assert_eq!(list[0].id,"steam:11");
    assert!(!steam_permanent("Free weekend through Sunday"));
    assert!(steam_permanent("Free to keep"));
}
#[test]
fn gog_banner_only(){
    assert_eq!(parse_gog(r#"<script id="gogcom-store-state">{"https://www.gog.com/v1/pages/home":{"body":{"sections":[]}}}</script>"#,"2026-12-20T00:00:00").unwrap().len(),0);
}

#[test]
fn epic_publisher_and_featured_prices(){
    use serde_json::json;
    let wrap=|g: Value|json!({"data":{"Catalog":{"searchStore":{"elements":[g]}}}});
    let mut g=json!({"id":"test","title":"Game","offerType":"BASE_GAME","productSlug":"game","price":{"totalPrice":{"originalPrice":1000,"discountPrice":0},"lineOffers":[{"appliedRules":[{"endDate":"2026-12-25T16:00:00Z"}]}]}});
    let count=|x:Value|parse_epic(&wrap(x),"2026-12-20T16:00:00").unwrap().len();
    assert_eq!(count(g.clone()),1);
    g["price"]["totalPrice"]["discountPrice"]=json!(99);
    assert_eq!(count(g.clone()),0);
    g["price"]["totalPrice"]["discountPrice"]=json!(0);
    g["offerType"]=json!("DLC");
    let dlc=parse_epic(&wrap(g.clone()),"2026-12-20T16:00:00").unwrap();
    assert_eq!(dlc.len(),1);assert!(dlc[0].addon());
    g["price"]["totalPrice"]["discountPrice"]=json!(99);
    assert_eq!(count(g.clone()),0);
    g["price"]["totalPrice"]["discountPrice"]=json!(0);
    g["offerType"]=json!("BASE_GAME");
    g["price"]["totalPrice"]["originalPrice"]=json!(0);
    assert_eq!(count(g.clone()),0);
    g["promotions"]=json!({"promotionalOffers":[{"promotionalOffers":[{"startDate":"2026-12-20T15:00:00Z","endDate":"2026-12-21T16:00:00Z","discountSetting":{"discountPercentage":0}}]}]});
    assert_eq!(count(g),1);
}

pub fn cents(raw:&str)->Option<u64>{
 let val=raw.trim().strip_prefix('$')?.replace(',',"");
 let (whole,frac)=val.split_once('.').unwrap_or((&val,"00"));
 if frac.len()!=2 || !frac.bytes().all(|v|v.is_ascii_digit()){return None}
 let n=whole.parse::<u64>().ok()?.checked_mul(100)?.checked_add(frac.parse().ok()?)?;
 (n>0 && n<100000000).then_some(n)
}
pub fn dollars(n:u64)->String{format!("${}.{:02}",n/100,n%100)}
fn epic_value(p:&Value)->String{
 let raw=field(&p["fmtPrice"],"originalPrice");
 if let Some(n)=cents(raw){return dollars(n)}
 if !matches!(field(p,"currencyCode"),""|"USD"){return String::new()}
 p["originalPrice"].as_u64().filter(|v|*v>0).map(dollars).unwrap_or_default()
}
#[test]
fn usd_values(){
 assert_eq!(epic_value(&serde_json::json!({"originalPrice":3999})),"$39.99");
 assert_eq!(cents("$1,029.09"),Some(102909));assert_eq!(cents("Free"),None);
}


// Only the official freebie index. A product link and its matching freebie
// artwork are required, never arbitrary links from descriptions or adverts.
pub fn parse_indiegala(html:&str)->Option<Vec<Offer>>{
    if !html.contains("products-col-inner"){return None}
    let mut out=Vec::new();
    for block in html.split("products-col-inner").skip(1).take(250){
        let Some(link)=block.split("<a ").skip(1).filter_map(|s|s.split_once('>').map(|v|v.0))
            .find(|s|s.contains("fit-click")).and_then(|tag|attr(tag,"href")) else{continue};
        let Some(slug)=link.strip_prefix("https://freebies.indiegala.com/").or_else(||link.strip_prefix('/')) else{continue};
        let slug=slug.trim_end_matches('/');
        if slug.is_empty() || slug.len()>180 || !slug.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'-'||c==b'_'){continue}
        let Some(raw)=block.split('<').find_map(|node|{
            let (tag,value)=node.split_once('>')?;
            attr(tag,"class")?.split_ascii_whitespace().any(|token|token=="product-title").then_some(value.trim())
        }) else{continue};
        let title=clean(&entities(raw));
        let Some(img)=attr(block,"data-img-src").map(entities) else{continue};
        let Some((host,path))=image_url(&img) else{continue};
        if !(host=="www.indiegalacdn.com" || host=="indiegala.com" || host.ends_with(".indiegala.com")){continue}
        let Some(uuid)=path.split_once("imgs/devs/freebies/products/").and_then(|(_,v)|v.split('/').next()) else{continue};
        if title.is_empty() || uuid.len()!=36 || !uuid.bytes().all(|c|c.is_ascii_hexdigit()||c==b'-'){continue}
        let id=format!("indiegala:{slug}");
        if out.iter().any(|o:&Offer|o.id==id){continue}
        out.push(Offer{id,title,platform:"IndieGala".into(),url:format!("https://freebies.indiegala.com/{slug}"),image:img,..Default::default()});
    }
    (!out.is_empty()).then_some(out)
}
#[test]
fn indiegala_checks_freebie_hosts_and_slugs(){
    let card=r#"<div class="products-col-inner"><a class="fit-click" href="https://freebies.indiegala.com/title/"></a><div class="product-title">One &amp; Two</div><img data-img-src="https://cdn.indiegala.com/imgs/devs/freebies/products/01234567-1234-1234-1234-123456789abc/cover.jpg"></div>"#;
    let live_format=card.replace("cdn.indiegala.com","www.indiegalacdn.com")
        .replace("product-title","left product-title");
    assert_eq!(parse_indiegala(&live_format).unwrap()[0].title,"One & Two");
    let items=parse_indiegala(&card.repeat(2)).unwrap();
    assert_eq!(items.len(),1);
    assert_eq!(items[0].title,"One & Two");
    for bad in ["other.com","freebies.indiegala.com.bad.org"]{
        assert!(parse_indiegala(&card.replace("freebies.indiegala.com",bad)).is_none());
    }
    assert!(parse_indiegala(&card.replace("/title/","/store/sale/")).is_none());
}

#[test]
fn steam_filters_use_visible_traits(){
    let mut t=SteamTraits{rating:Some(79),..Default::default()};
    t.product(r#"<a class="app_tag"> Horror </a>AI Generated Content Disclosure"#);
    assert!(t.skip(false,false,80,""));
    assert!(t.skip(false,false,0,"horror, sports"));
    assert!(t.skip(true,false,0,""));
    assert!(!t.skip(false,true,75,"war"));
}

#[test]
fn amazon_cover_hosts_require_https_and_valid_domain_boundaries(){
    assert!(image_url("https://example.cloudfront.net/promo.jpg").is_some());
    assert!(image_url("https://images.example.cloudfront.net.bad.com/game").is_none());
    assert!(image_url("http://images.amazon.com/promo.jpg").is_none());
}
