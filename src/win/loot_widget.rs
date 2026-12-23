use super::*;
use crate::loot::{self, Claim, Offer, Snapshot};
use serde_json::Value;
use std::{sync::mpsc::{self, Receiver, TryRecvError}, time::{SystemTime, UNIX_EPOCH}};

#[path="loot_art.rs"]
mod art_sources;
use art_sources::*;
#[path="loot_controls.rs"]
pub(super) mod controls;
use controls::{session,dashboard};
#[path="loot_filter.rs"]
pub(super) mod store_filter;

const POLL: u64 = 30 * 60 * 1000;
const RETRY: u64 = 5 * 60 * 1000;
const ROW: i32 = 96;
const TAB_TOP:i32=58;
const TAB_END:i32=TAB_TOP+51;
const FILTER_TOP:i32=TAB_END+6;
const FILTER_END:i32=FILTER_TOP+49;
const TOP:i32=FILTER_END+8;
const TAB_ICONS:[&str;5]=["games","calendar","key","puzzle","attention"];
const FOOT: i32 = 92;
fn directory() -> PathBuf { config().with_file_name("RustyLoot") }
fn utc_now() -> String {
    unsafe {
        let mut t: SYSTEMTIME = zeroed();
        windows_sys::Win32::System::SystemInformation::GetSystemTime(&mut t);
        format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",t.wYear,t.wMonth,t.wDay,t.wHour,t.wMinute,t.wSecond)
    }
}
fn unix_now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d|d.as_secs()) }
// Parse UTC date prefixes (the storefront ISO strings are UTC). Reject malformed dates.
fn timestamp(s:&str)->Option<u64>{
    let num=|a,b|s.get(a..b)?.parse::<u64>().ok();
    let y=num(0,4)?; let m=num(5,7)?; let d=num(8,10)?;
    let h=num(11,13)?; let n=num(14,16)?; let sec=num(17,19)?;
    if y<1970||y>2100||!(1..=12).contains(&m)||d==0||d>31||h>23||n>59||sec>59{return None}
    let leap=|x:u64|x%4==0&&(x%100!=0||x%400==0);
    let month=[31,if leap(y){29}else{28},31,30,31,30,31,31,30,31,30,31];
    if d>month[(m-1) as usize]{return None}
    let days=(1970..y).map(|v|if leap(v){366}else{365}).sum::<u64>()+
        month[..(m-1) as usize].iter().sum::<u64>()+d-1;
    Some(days*86400+h*3600+n*60+sec)
}
fn countdown(date:&str,upcoming:bool)->String{
    let Some(t)=timestamp(date) else{return if upcoming{"Coming soon"}else{"End not listed"}.into()};
    let left=t.saturating_sub(unix_now());
    let value=if left>=86400{format!("{}d {}h",left/86400,(left%86400)/3600)}else if left>=3600{format!("{}h {}m",left/3600,(left%3600)/60)}else{format!("{}m",left/60)};
    format!("{} {}",if upcoming{"Starts in"}else{"Ends in"},value)
}
fn epic_source(host:&str,path:&str)->Option<Vec<Offer>>{
    let data=net::get(host,path,8*1024*1024,true).ok()?;
    let v:Value=serde_json::from_slice(&data).ok()?;
    let mut games=loot::parse_epic(&v,&utc_now())?;
    if host=="store.epicgames.com"{games.retain(|o|v["data"]["Catalog"]["searchStore"]["elements"].as_array().unwrap().iter().any(|g| matches!(g["offerType"].as_str(),Some("BASE_GAME"|"BUNDLE"|"DLC"|"ADD_ON"|"ADDON")) && g["price"]["totalPrice"]["originalPrice"].as_u64().unwrap_or(0)>0 && g["id"].as_str().is_some_and(|id|o.id==format!("epic:{id}"))));}
    #[cfg(test)]
    eprintln!("Epic source {}: {:?}",host,games.iter().map(|o|(&o.title,o.upcoming)).collect::<Vec<_>>());
    Some(games)
}
fn fetch_epic()->Option<Vec<Offer>>{
    let host="store-site-backend-static-ipv4.ak.epicgames.com";
    let mut games=epic_source(host,"/freeGamesPromotions?locale=en-US&country=US&allowCountries=US");
    if !games.as_ref().is_some_and(|g|g.iter().any(|o|!o.upcoming)){
        if let Some(extra)=epic_source(host,"/freeGamesPromotions?locale=en-US"){
            games=Some(loot::merge(&extra,games.as_deref().unwrap_or_default()));
        }
    }
    games
}
fn epic_search()->Option<Vec<Offer>>{
    epic_source("store.epicgames.com","/graphql?query=query%20%7B%20Catalog%20%7B%20searchStore%28country%3A%22US%22%2ConSale%3Atrue%2CpriceRange%3A%22%5B0%2C%200%5D%22%2Ccount%3A40%2Cstart%3A0%2CsortBy%3A%22currentPrice%22%2CsortDir%3A%22ASC%22%29%7B%20elements%20%7B%20id%20title%20description%20offerType%20productSlug%20countriesBlacklist%20categories%20%7B%20path%20%7D%20catalogNs%20%7B%20mappings%28pageType%3A%22productHome%22%29%7BpageSlug%7D%20%7D%20offerMappings%20%7BpageSlug%7D%20keyImages%20%7Btype%20url%7D%20price%28country%3A%22US%22%29%7BtotalPrice%7BoriginalPrice%20discountPrice%20fmtPrice%7BoriginalPrice%7D%7D%20lineOffers%7BappliedRules%7BendDate%7D%7D%7D%20promotions%7BpromotionalOffers%7BpromotionalOffers%7BstartDate%20endDate%20discountSetting%7BdiscountPercentage%7D%7D%7D%7D%20%7D%20%7D%20%7D%20%7D")
}
#[derive(Clone)]
struct Art { w:u32,h:u32,source:(i32,i32),file:PathBuf,pixels:Vec<u8> }
// Amazon's size suffix is part of the filename. Keep the supplied version
// as a fallback and never edit signed URLs or unrelated CDN paths.
fn original_cover(url:&str)->Option<String>{
    let (host,path)=loot::image_url(url)?;
    if !(host.ends_with(".media-amazon.com") || host.ends_with(".ssl-images-amazon.com"))
        || !path.starts_with("images/") || path.contains('?'){return None}
    let (base,rest)=url.rsplit_once("._")?;
    let (ops,ext)=rest.split_once("_.")?;
    if !matches!(ext,"jpg"|"jpeg"|"png"|"webp") || ops.is_empty() ||
        !ops.bytes().all(|c|c.is_ascii_alphanumeric() || b"_,.-".contains(&c)){return None}
    Some(format!("{base}.{ext}"))
}
fn load_cover(url:&str)->Result<Art,&'static str>{
    use sha2::{Digest,Sha256};
    loot::image_url(url).ok_or("Missing or untrusted image URL")?;
    let dir=directory().join("covers");
    fs::create_dir_all(&dir).map_err(|_|"Cache unavailable")?;
    let name=format!("{:x}",Sha256::digest(url.as_bytes()));
    let file=dir.join(name);
    if file.exists(){
        if let Some(art)=unsafe{decode_art(&file,384.)}{return Ok(art)}
        // A corrupt or incomplete cached file should not poison future syncs.
        let _=fs::remove_file(&file);
    }
    {
        let mut location=url.to_string();
        let mut hops=0;
        let data=loop{
            let (host,path)=loot::image_url(&location).ok_or("Unsupported redirect")?;
            match net::get_with(host,&format!("/{path}"),3*1024*1024,false,"Accept: image/jpeg, image/png, image/webp\r\n"){
                Ok(bytes)=>break bytes,
                Err(net::Failure::Moved(next)) if hops<2=>{
                    location=if next.starts_with('/') && !next.starts_with("//"){format!("https://{host}{next}")}else{next};
                    hops+=1;
                },
                Err(net::Failure::Missing)=>return Err("Image not found"),
                Err(net::Failure::Denied)=>return Err("Access denied"),
                Err(net::Failure::TooLarge)=>return Err("Exceeds 3 MB"),
                Err(net::Failure::Moved(_))=>return Err("Redirect limit"),
                _=>return Err("Network or HTTP error")
            }
        };
        // Only recognizable raster formats. Never write or execute a download as a program.
        if !(data.starts_with(b"\x89PNG\r\n\x1a\n")||data.starts_with(&[0xff,0xd8,0xff])||
            (data.starts_with(b"RIFF")&&data.get(8..12)==Some(b"WEBP"))){return Err("Unsupported image format")}
        fs::write(&file,data).map_err(|_|"Could not cache image")?;
        // Bound the disk cache. Do not remove the file we are decoding.
        if let Ok(entries)=fs::read_dir(&dir){
            let mut files:Vec<_>=entries.flatten().filter(|e| e.file_type().is_ok_and(|t|t.is_file())).collect();
            files.sort_by_key(|e|e.metadata().and_then(|m|m.modified()).ok());
            let remove=files.len().saturating_sub(128);
            for entry in files.into_iter().filter(|e|e.path()!=file).take(remove){let _=fs::remove_file(entry.path());}
        }
    }
    let art=unsafe { decode_art(&file,384.) };
    if art.is_none(){let _=fs::remove_file(&file);}
    art.ok_or("Image decoding or dimensions failed")
}
unsafe fn decode_art(file:&std::path::Path,limit:f64)->Option<Art>{
    use windows::{core::PCWSTR,Win32::{Graphics::Imaging::*,System::Com as com,Foundation::GENERIC_READ}};
    com::CoInitializeEx(None,com::COINIT_MULTITHREADED).ok().ok()?;
    let result=(||{
        let factory:IWICImagingFactory=com::CoCreateInstance(&CLSID_WICImagingFactory,None,com::CLSCTX_INPROC_SERVER).ok()?;
        let path=wide(file.as_os_str());
        let decoder=factory.CreateDecoderFromFilename(PCWSTR(path.as_ptr()),None,GENERIC_READ,WICDecodeMetadataCacheOnLoad).ok()?;
        let frame=decoder.GetFrame(0).ok()?;
        let (mut w,mut h)=(0,0);
        frame.GetSize(&mut w,&mut h).ok()?;
        if w<64||h<32||w>4096||h>4096{return None}
        // Resize before copying; small cover cache stays lightweight.
        let source=(w as i32,h as i32);
        let scale=(limit/w as f64).min(limit*9.0/16.0/h as f64).min(1.0);
        let (w,h)=((w as f64*scale).round().max(1.0) as u32,(h as f64*scale).round().max(1.0) as u32);
        let scaler=factory.CreateBitmapScaler().ok()?;
        scaler.Initialize(&frame,w,h,WICBitmapInterpolationModeFant).ok()?;
        let converter=WICConvertBitmapSource(&GUID_WICPixelFormat32bppBGRA,&scaler).ok()?;
        let mut pixels=vec![0;(w*h*4) as usize];
        converter.CopyPixels(null(),w*4,&mut pixels).ok()?;
        Some(Art{w,h,source,file:file.to_owned(),pixels})
    })();
    com::CoUninitialize();
    result
}
fn fit_art(sw:i32,sh:i32,w:i32,h:i32)->(i32,i32,i32,i32){
    // Cover the entire clipped destination with one proportional scale.
    let scale=(w as f64/sw as f64).max(h as f64/sh as f64);
    let dw=((sw as f64*scale).round() as i32).max(1);
    let dh=((sh as f64*scale).round() as i32).max(1);
    ((w-dw)/2,(h-dh)/2,dw,dh)
}
unsafe fn draw_art(dc:HDC,art:&Art,x:i32,y:i32,w:i32,h:i32){
    let mut info:BITMAPINFO=zeroed();
    info.bmiHeader.biSize=size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth=art.w as i32;
    info.bmiHeader.biHeight=-(art.h as i32);
    info.bmiHeader.biPlanes=1;info.bmiHeader.biBitCount=32;info.bmiHeader.biCompression=BI_RGB;
    let (sw,sh)=(art.w as i32,art.h as i32);
    let (dx,dy,dw,dh)=fit_art(art.source.0,art.source.1,w,h);
    StretchDIBits(dc,x+dx,y+dy,dw,dh,0,0,sw,sh,
        art.pixels.as_ptr().cast(),&info,DIB_RGB_COLORS,SRCCOPY);
}

const PRIME:&str="Prime Gaming";
const DESTINATIONS:[&str;5]=["Amazon Games","Epic","GOG","Microsoft","Legacy Games"];
const STORES:[&str;6]=["All stores","Epic","Steam","GOG","IndieGala",PRIME];
use crate::loot::prime_destination as destination;

// Repair older prime.json snapshots on read, before filtering or scheduling.
fn reconcile_prime(games:Vec<Offer>)->Vec<Offer>{
    let mut out:Vec<Offer>=Vec::new();
    let mut covers=HashMap::new();
    for mut g in games{
        let title=loot::prime_title(&g.title);
        if loot::image_url(&g.image).is_none(){
            g.image=g.image_fallback.take().filter(|s|loot::image_url(s).is_some()).unwrap_or_default();
        }
        if !title.is_empty() && !g.image.is_empty(){covers.entry(title).or_insert_with(||g.image.clone());}
        if let Some(old)=out.iter_mut().find(|o|loot::same(o,&g)){
            if old.image.is_empty(){old.image=g.image;}
            else if !g.image.is_empty() && old.image!=g.image && old.image_fallback.as_deref().unwrap_or("").is_empty(){
                old.image_fallback=Some(g.image);
            }
            if old.ends.is_empty(){old.ends=g.ends;}
            old.review|=g.review;
        }else{out.push(g);}
    }
    for g in &mut out{
        if g.image.is_empty(){
            if let Some(url)=covers.get(&loot::prime_title(&g.title)){g.image=url.clone();}
        }
    }
    out
}
const SOURCES:[&str;5]=["Epic","Steam","GOG","Epic","IndieGala"];
fn enabled(p:&Panel,store:&str)->bool{if store==PRIME{return p.extra.loot_prime} !p.extra.loot_disabled.iter().any(|x|x==store)}
fn interval(p:&Panel)->u64{
    [1,2,12,24,48,48].get(p.extra.loot_interval as usize).copied().unwrap_or(1)*POLL
}
#[derive(Clone,Default,serde::Serialize,serde::Deserialize)]
struct Feed {checked:u64, games:Vec<Offer>}
fn next_check(p:&Panel)->u64{
    if p.extra.loot_interval!=5{return interval(p)}
    let mut local:SYSTEMTIME=unsafe{zeroed()};
    unsafe{windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut local);}
    let seconds=local.wHour as u64*3600+local.wMinute as u64*60+local.wSecond as u64;
    let target=p.extra.loot_daily_minute.min(1439)as u64*60;
    let delta=(target+86400-seconds)%86400;
    (if delta==0{86400}else{delta})*1000
}
fn feed_file(i:usize)->PathBuf{directory().join(format!("feed-{i}.json"))}
fn fetch_store(i:usize)->Option<Vec<Offer>>{
    match i{
        0=>fetch_epic(),
        3=>epic_search(),
        4=>{
            let data=net::get("freebies.indiegala.com","/",5*1024*1024,true).ok()?;
            loot::parse_indiegala(&String::from_utf8_lossy(&data))
        },
        1=>{
            let mut result:Vec<Offer>=Vec::new();
            let mut ok=false;
            for category in [998,21] {
                let query=format!("/search/?sort_by=Price_ASC&maxprice=free&category1={category}&specials=1&ndl=1&cc=us&l=english");
                let Ok(data)=net::get("store.steampowered.com",&query,4*1024*1024,true) else{continue};
                let Some(list)=loot::parse_steam(&String::from_utf8_lossy(&data))else{continue};
                ok=true;
                #[cfg(test)] eprintln!("Steam category {category}: {} candidates",list.len());
                for mut offer in list.into_iter().take(40){
                    let Some(path)=offer.url.strip_prefix("https://store.steampowered.com")else{continue};
                    let Ok(raw)=net::get("store.steampowered.com",&format!("{path}?cc=us&l=english"),4*1024*1024,true)else{continue};
                    let html=String::from_utf8_lossy(&raw);
                    if !loot::steam_permanent(&html){continue}
                    if let Some(t)=offer.steam.as_mut(){t.product(&html);}
                    offer.dlc=category==21 || html.contains("game_area_dlc_bubble") || html.contains("This content requires the base game");
                    if let Some((_,part))=html.split_once("game_description_snippet") {
                        offer.description=part.split_once('>').and_then(|(_,s)|s.split('<').next()).unwrap_or("").trim().chars().take(230).collect();
                    }
                    if let Some(old)=result.iter_mut().find(|o:&&mut Offer|o.id==offer.id){old.dlc|=offer.dlc;continue;}
                    if !result.iter().any(|o:&Offer|o.id==offer.id){result.push(offer)}
                }
            }
            if !ok{return None}
            Some(result)
        },
        2=>{
            let data=net::get("www.gog.com","/en/",12*1024*1024,true).ok()?;
            let mut games=loot::parse_gog(&String::from_utf8_lossy(&data),&utc_now())?;
            for game in &mut games {
                let slug=game.id.trim_start_matches("gog:");
                if slug.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'_'||c==b'-'){
                    if let Ok(raw)=net::get("catalog.gog.com",&format!("/v1/catalog?countryCode=US&currencyCode=USD&locale=en-US&query={}",slug.replace('_',"%20")),3*1024*1024,true){
                        if let Ok(v)=serde_json::from_slice::<Value>(&raw){
                            if let Some(product)=v["products"].as_array().and_then(|items|items.iter().find(|x|x["slug"]==slug)){
                                game.dlc=matches!(product["productType"].as_str(),Some("dlc"|"DLC"|"addon"));
                                if let Some(n)=product["price"]["base"].as_str().and_then(loot::cents){game.worth=loot::dollars(n);}
                            }
                        }
                    }
                }
            }
            Some(games)
        },
        _=>None
    }
}
// Keep small grid copies and only two featured-size images. Keep the last closed
// fence warm on the UI thread, without keeping its workers or state alive.
const WARM:usize=18;
const MAX_COVERS:usize=24; // 24 x 384 x 216 plus two 1024 x 576 covers, under 13 MiB
type CoverList=std::collections::VecDeque<(String,Art)>;
thread_local! {
    static CLOSED_COVERS:std::cell::RefCell<CoverList> = std::cell::RefCell::new(CoverList::new());
}
#[derive(Default)]
struct Covers{
    ready:CoverList,
    large:CoverList,
    focus:Vec<String>,
    enlarging:Option<Receiver<(String,Option<Art>)>>,
    skipped:Vec<String>,
    failed:Vec<String>,
    rx:Option<Receiver<(String,Option<Art>,String)>>,
    errors:HashMap<String,String>,
    retry:HashMap<String,(u8,u64)>,
    grid:bool,
    pending:bool,
}
impl Drop for Covers{
    fn drop(&mut self){
        if !self.ready.is_empty(){
            let _=CLOSED_COVERS.try_with(|cache|cache.replace(std::mem::take(&mut self.ready)));
        }
    }
}
impl Covers{
    fn find(&self,url:&str)->Option<&Art>{
        self.ready.iter().find(|(key,_)|key==url).map(|(_,a)|a)
    }
    fn featured_art(&self,url:&str)->Option<&Art>{
        self.large.iter().find(|(key,_)|key==url).map(|(_,a)|a)
    }
    fn poll_large(&mut self)->bool{
        let mut changed=false;
        if let Some(rx)=&self.enlarging{
            match rx.try_recv(){
                Err(TryRecvError::Empty)=>return false,
                Ok((url,Some(art))) if self.focus.contains(&url)=>{
                    self.large.push_front((url,art));
                    self.large.truncate(2);
                    changed=true;
                }
                _=>()
            }
            self.enlarging=None;
        }
        for url in &self.focus{
            if self.skipped.contains(url) || self.featured_art(url).is_some(){continue}
            let Some(art)=self.find(url) else{continue};
            if art.source.0<=art.w as i32 && art.source.1<=art.h as i32{continue}
            let path=art.file.clone();
            let key=url.clone();
            self.skipped.push(key.clone());
            let (tx,rx)=mpsc::channel();
            if std::thread::Builder::new().name("rustyloot-feature".into()).spawn(move||{
                let art=unsafe{decode_art(&path,1024.)};
                let _=tx.send((key,art));
            }).is_ok(){self.enlarging=Some(rx);}
            break
        }
        changed
    }
    fn poll(&mut self)->bool{
        let mut changed=false;
        if let Some(rx)=&self.rx{
            loop{
                match rx.try_recv(){
                    Ok((url,Some(art),note))=>{
                        self.retry.remove(&url);
                        self.errors.insert(url.clone(),note);
                        self.ready.push_front((url,art));
                        self.ready.truncate(MAX_COVERS);
                        changed=true;
                    }
                    Ok((url,None,note))=>{
                        self.errors.insert(url.clone(),note);
                        let retry=self.retry.entry(url.clone()).or_default();
                        retry.0=retry.0.saturating_add(1);
                        retry.1=unix_now()+match retry.0{1=>20,2=>90,3=>600,_=>3600};
                        self.failed.push(url);changed=true;
                    },
                    Err(TryRecvError::Empty)=>break,
                    Err(TryRecvError::Disconnected)=>{self.rx=None;break}
                }
            }
        }
        self.poll_large() || changed
    }
    fn request(&mut self,mut urls:Vec<String>,list:&[Offer],focus:Vec<String>){
        let grid=self.grid;
        if grid{
            for key in &focus{
                if let Some(o)=list.iter().find(|o|cover_key(o)==*key){urls.push(logo_key(o));}
            }
        }
        // A very tall window plus logos must not continuously evict its
        // own visible entries and start another download batch.
        urls.truncate(MAX_COVERS);
        self.focus=focus;
        self.large.retain(|(k,_)|self.focus.contains(k));
        self.skipped.retain(|k|self.focus.contains(k));
        if self.ready.is_empty(){self.ready=CLOSED_COVERS.with(|cache|cache.take());}
        // Keep recently displayed cards ahead of speculative reads.
        for url in urls.iter().rev(){
            if let Some(i)=self.ready.iter().position(|(key,_)|key==url){
                let item=self.ready.remove(i).unwrap();
                self.ready.push_front(item);
            }
        }
        self.pending=true;
        if self.rx.is_some(){return}
        self.pending=false;
        self.failed.retain(|url|self.retry.get(url).is_some_and(|(_,when)|*when>unix_now()));
        if self.errors.len()>600{self.errors.retain(|k,_|urls.contains(k));self.retry.retain(|k,_|urls.contains(k));}
        let mut jobs:Vec<_>=urls.into_iter().filter(|url|self.find(url).is_none() && !self.failed.contains(url)).filter_map(|url|{
            let logo=url.starts_with("logo:");
            let offer=list.iter().find(|o|if logo{logo_key(o)==url}else{cover_key(o)==url})?.clone();
            Some((url,offer,logo))
        }).collect();
        if jobs.is_empty(){return}
        // Drain a short batch continuously, independent of the UI timer.
        let count=jobs.len().min(3);
        jobs.reverse();
        let work=std::sync::Arc::new(std::sync::Mutex::new(jobs));
        // Keep the three workers running ahead, but bound queued decoded
        // buffers while a modal dialog or a busy UI delays polling.
        let (tx,rx)=mpsc::sync_channel(9);
        for _ in 0..count{
            let tx=tx.clone();let work=work.clone();
            let _=std::thread::Builder::new().name("rustyloot-cover".into()).spawn(move||loop{
                let Some((url,offer,logo))=work.lock().unwrap().pop() else{break};
                let (art,note)=fetch_art(&offer,logo,grid);
                if tx.send((url,art,note)).is_err(){break}
            });
        }
        self.rx=Some(rx);
    }
}
#[derive(Default)]
pub struct Loot{
    feeds:[Feed;5],
    prime:Feed,
    prime_status:String,
    prime_stamp:Option<SystemTime>,
    sync_started:Option<u64>,
    pending_schedule:bool,
    schedule_by:u64,
    last_sync:u64,
    loaded:bool,
    rx:Option<Receiver<(usize,Option<Vec<Offer>>)>>,
    remaining:usize,
    failures:[bool;5],
    art:Covers,
    view:Option<(usize,usize,usize,i32,i32)>,
    stamps:Option<[Option<SystemTime>;9]>,
    pending_keys:Option<Vec<Value>>,
    signed_out:Vec<String>,
    slider:bool,
    picker:store_filter::Picker,
    hover_at:Option<(i32,i32)>,
    preview:bool,
    minute:u64,
    next:u64,
    next_history:u64,
    history:Vec<Claim>,
    prices:HashMap<String,String>,
    cleared:Vec<(String,String)>,
    failed:Vec<String>,
    turn:usize,
    last_turn:u64,
    slide:Option<(u64,usize,i32)>,
    offset:usize,
    tab:usize,
    store:usize,
}
fn cleared_entries()->Vec<(String,String)>{
    fs::read(directory().join("cleared.json")).ok().and_then(|v|serde_json::from_slice(&v).ok()).unwrap_or_default()
}
fn read_history()->Vec<Claim>{
    let mut history=Vec::new();
    if let Ok(files)=fs::read_dir(directory().join("history")){
        for entry in files.flatten().take(2000){
            let path=entry.path();
            if path.extension().and_then(|s|s.to_str())!=Some("json"){continue}
            if let Ok(bytes)=fs::read(path){
                if bytes.len()>32768{continue}
                if let Ok(x)=serde_json::from_slice::<Claim>(&bytes){history.push(x)}
            }
        }
    }
    if let Ok(data)=fs::read(directory().join("browser.json")){
        if data.len()<2*1024*1024 {
            if let Ok(s)=serde_json::from_slice::<Snapshot>(&data){
                history.extend(s.claims.into_iter().filter(|c|c.confirmed));
            }
        }
    }
    let mut s=Snapshot{claims:history,..Default::default()};s.validate();
    s.claims.sort_by(|a,b|b.recorded_at.cmp(&a.recorded_at));s.claims
}
impl Loot {
    // An inactive stacked page keeps its thumbnails, but does not need full-size
    // frames or a queue of freshly decoded images until it becomes visible again.
    pub(super) fn pause(&mut self){
        self.art.large.clear();
        self.art.skipped.clear();
        self.art.enlarging=None;
        self.art.rx=None;
        self.art.pending=false;
        self.slide=None;
        self.view=None;
    }
    pub(super) fn restore_view(v:&features::View)->Self{
        let mut a=Self::default();
        if v.tab<TAB_ICONS.len() && v.store<STORES.len(){
            a.tab=v.tab;
            a.store=v.store;
            a.offset=v.offset.min(1_000_000);
            a.turn=v.turn.min(u32::MAX as usize);
        }
        a
    }
    pub(super) fn capture_view(&self,v:&mut features::View){
        v.tab=self.tab;
        v.store=self.store;
        v.offset=self.offset;
        v.turn=self.turn;
    }
    pub(super) fn compact_title(&self,p:&Panel)->String{
        let h=self.history(p);
        let games=self.offers(p,false);
        let active:Vec<_>=games.iter().filter(|o|store_filter::included(p,&o.platform) && !o.addon() && !h.iter().any(|c|loot::same(o,&c.offer))).collect();
        let soon=active.iter().filter(|o|timestamp(&o.ends).is_some_and(|t|t<=unix_now()+86400)).count();
        if soon>0{format!("{}  ·  {} free  ·  {} ending",p.title,active.len(),soon)}
        else{format!("{}  ·  {} free",p.title,active.len())}
    }
    pub fn refresh(&mut self){self.next=0;self.art.failed.clear();self.next_history=0;self.stamps=None;self.view=None;}
    pub fn tick(&mut self,p:&Panel)->bool{
        let now=unsafe{GetTickCount64()};
        let minute=unix_now()/60;
        let mut changed=self.minute!=minute;
        self.minute=minute;
        if changed && enabled(p,"Epic") && self.feeds[0].games.iter().any(|o|timestamp(if o.upcoming{&o.starts}else{&o.ends}).is_some_and(|t|t<=unix_now()&&t>self.feeds[0].checked)) && self.next>now+RETRY {self.next=0;}
        if !self.loaded{
            self.loaded=true;
            self.prices=fs::read(directory().join("values.json")).ok().and_then(|v|serde_json::from_slice(&v).ok()).unwrap_or_default();
            for i in 0..SOURCES.len() {
                if let Ok(data)=fs::read(feed_file(i)){
                    if data.len()<2*1024*1024{
                        if let Ok(mut feed)=serde_json::from_slice::<Feed>(&data){
                            let mut s=Snapshot{games:feed.games,..Default::default()};s.validate();feed.games=s.games;self.feeds[i]=feed;
                        }
                    }
                }
            }
            changed=true
        }
        if now>=self.next_history{
            self.next_history=now+3000;
            let path=directory().join("prime.json");
            let stamp=fs::metadata(&path).and_then(|m|m.modified()).ok();
            if p.extra.loot_prime && stamp!=self.prime_stamp{
                if let Some(raw)=fs::read(&path).ok().filter(|bytes|bytes.len()<2*1024*1024){
                    if let Ok(mut feed)=serde_json::from_slice::<Feed>(&raw){
                        let mut snapshot=Snapshot{games:feed.games,..Default::default()};
                        snapshot.validate();
                        feed.games=reconcile_prime(snapshot.games.into_iter().filter(|g|g.platform==PRIME && g.membership &&
                            !g.owned && g.url.starts_with("https://luna.amazon.com/claims/")).collect());
                        self.prime_status=serde_json::from_slice::<Value>(&raw).ok().and_then(|v|v["status"].as_str().map(str::to_owned)).unwrap_or_default();
                        self.art.failed.clear();self.prime=feed;
                        self.prime_stamp=stamp;self.sync_started=None;
                        changed=true;
                    }
                }
            }
            // The claim helper renames completed receipts into history atomically.
            let dir=directory();
            let stamps=["history","browser.json","cleared.json","failed.json","pending-index.json","session-Epic.json","session-Steam.json","session-GOG.json","session-IndieGala.json"]
                .map(|name|fs::metadata(dir.join(name)).and_then(|m|m.modified()).ok());
            if self.stamps!=Some(stamps){
                self.stamps=Some(stamps);
                self.cleared=cleared_entries();
                self.failed=fs::read(dir.join("failed.json")).ok().and_then(|v|serde_json::from_slice(&v).ok()).unwrap_or_default();
                self.history=read_history();
                self.pending_keys=fs::read(dir.join("pending-index.json")).ok().and_then(|v|serde_json::from_slice(&v).ok());
                self.signed_out=STORES[1..5].iter().filter(|name|session(name)["state"]=="Sign in").map(|n|n.to_string()).collect();
                changed=true;
            }
        }
        if let Some(rx)=&self.rx{
            loop{
                match rx.try_recv(){
                    Ok((i,Some(games)))=>{
                        let mut s=Snapshot{games,..Default::default()};s.validate();
                        for o in &s.games{
                            if !o.upcoming && loot::cents(&o.worth).is_some(){self.prices.entry(o.id.clone()).or_insert_with(||o.worth.clone());}
                        }
                        self.feeds[i]=Feed{checked:unix_now(),games:s.games};
                        self.failures[i]=false;
                        if fs::create_dir_all(directory()).is_ok(){
                            if let Ok(data)=serde_json::to_vec(&self.prices){let _=fs::write(directory().join("values.json"),data);}
                            if let Ok(data)=serde_json::to_vec(&self.feeds[i]){let _=fs::write(feed_file(i),data);}
                        }
                        self.remaining=self.remaining.saturating_sub(1);changed=true;
                    },
                    Ok((i,None))=>{self.failures[i]=true;self.remaining=self.remaining.saturating_sub(1);changed=true;}
                    Err(TryRecvError::Empty)=>break,
                    Err(TryRecvError::Disconnected)=>{self.remaining=0;break}
                }
            }
        }
        if self.rx.is_some()&&self.remaining==0{
            self.rx=None;
            self.pending_schedule=true;
            self.schedule_by=now+40000;
            if self.next!=0{self.next=now+if self.failures.iter().any(|v|*v){RETRY.min(next_check(p))}else{next_check(p)};}
            changed=true;
        }
        if self.rx.is_none()&&now>=self.next{
            if p.extra.loot_prime && (self.next==0 || now>=self.last_sync+interval(p).saturating_sub(5000) || (p.extra.loot_interval==5 && next_check(p)>86340000)) {
                self.last_sync=now;self.prime_status.clear();self.sync_started=Some(now);
                start_helper(serde_json::json!({"login":"Prime Gaming","quiet":true,"sync":true,"games":[]}));
            }
            let(tx,rx)=mpsc::channel();self.remaining=0;
            for i in 0..SOURCES.len(){
                if !enabled(p,SOURCES[i]){self.failures[i]=false;continue}
                let tx=tx.clone();
                if std::thread::Builder::new().name(format!("rustyloot-store-{i}")).spawn(move||{let _=tx.send((i,fetch_store(i)));}).is_ok(){self.remaining+=1;}
                else{self.failures[i]=true;}
            }
            self.rx=Some(rx);self.next=now+interval(p);changed=true;
        }
        if self.sync_started.is_some_and(|t|now.saturating_sub(t)>40000){
            self.prime_status="timeout".into();self.sync_started=None;changed=true;
        }
        if self.pending_schedule && self.rx.is_none() && (!p.extra.loot_prime ||
            self.prime.checked>=unix_now().saturating_sub(now.saturating_sub(self.last_sync)/1000+1) || now>=self.schedule_by){
            self.pending_schedule=false;
            self.schedule(p);
        }
        self.art.grid=p.extra.loot_grid_art;
        if self.art.failed.iter().any(|k|self.art.retry.get(k).is_some_and(|(_,t)|*t<=unix_now())){changed=true;}
        let painted=self.art.poll();
        let view=(self.tab,self.store,self.offset,p.w,p.h);
        if changed || self.view!=Some(view) || (self.art.pending && self.art.rx.is_none()){
            let list=self.list(p);
            // A cold start can paint the empty cache before the first feed arrives.
            if self.rx.is_none() && self.sync_started.is_none() {
                self.offset=self.offset.min(self.max_offset(p,list.len()));
            }
            self.view=Some((self.tab,self.store,self.offset,p.w,p.h));
            let wanted=self.cover_plan(p,&list);
            let focus=self.visible_art(p,&list).into_iter().filter_map(|(url,hero)|hero.then_some(url)).collect();
            self.art.request(wanted,&list,focus);
            changed=true;
        }
        changed|=painted;
        changed
    }
    fn prime_ok(&self)->bool{matches!(self.prime_status.as_str(),"ok"|"cards")}
    fn prime_message(&self)->String{
        match self.prime_status.as_str(){
            ""=>"Checking Prime Gaming…".into(),
            "signed-out"=>"Prime · Sign in from settings".into(),
            "no-prime"=>"Prime membership required".into(),
            "timeout"=>"Prime timed out · Sync now".into(),
            "page"=>"Luna page incomplete · Sync now".into(),
            "network"=>"Luna connection failed · Sync now".into(),
            "eligibility"=>"Luna eligibility unavailable · Sync now".into(),
            "links"=>"Luna links unavailable · Sync now".into(),
            "ok"|"cards"=>"No matching Prime offers".into(),
            reason=>format!("Prime · {} · Sync now in settings",reason)
        }
    }
    fn schedule(&self,p:&Panel){
        let auto=p.extra.loot_automatic && !p.extra.loot_list_only;
        if !auto && !p.extra.loot_notify{return}
        let history=self.history(p);
        let mut candidates=self.offers(p,false);
        // Only act on newly fetched offers. The helper deduplicates attempts across fences.
        candidates.retain(|o|{
            let fresh=if o.platform==PRIME{self.prime_ok() && unix_now().saturating_sub(self.prime.checked)<120}
                else{self.feeds.iter().any(|f|unix_now().saturating_sub(f.checked)<120 && f.games.iter().any(|g|g.id==o.id))};
            fresh && !o.addon() && !history.iter().any(|c|loot::same(&c.offer,o)) && !self.failed.contains(&o.id)
        });
        if let Some(seen)=fs::read(directory().join("automation.json")).ok()
            .and_then(|v|serde_json::from_slice::<std::collections::HashSet<String>>(&v).ok()){
            candidates.retain(|g|{
                let key=format!("{}|{}",g.id,g.ends);
                (auto && !g.review && !seen.contains(&format!("try:{key}"))) ||
                    (p.extra.loot_notify && !seen.contains(&format!("notice:{key}")))
            });
        }
        if !p.extra.loot_notify{candidates.retain(|g|!g.review);}
        if !candidates.is_empty(){
            start_helper(serde_json::json!({"games":candidates,"quiet":true,"automatic":auto,
                "notify":p.extra.loot_notify,"redeem":p.extra.loot_redeem}));
        }
    }
    fn visible_art(&self,p:&Panel,list:&[Offer])->Vec<(String,bool)>{
        let cells=card_positions(self,p,p.h,list);
        let mut wanted:Vec<_>=cells.iter().filter_map(|&(i,_,hero)|{
            Some((cover_key(&list[i]),hero))
        }).collect();
        if cells.first().is_some_and(|x|x.2) && list.len()>1{
            wanted.push((cover_key(&list[featured(list,self.turn+1)]),true));
        }
        wanted
    }
    fn cover_plan(&self,p:&Panel,list:&[Offer])->Vec<String>{
        let mut urls=Vec::new();
        for (url,_) in self.visible_art(p,list){
            if !urls.contains(&url){urls.push(url);}
        }
        if urls.is_empty() && card_positions(self,p,p.h,list).is_empty(){return urls}
        let start=self.offset.saturating_mul(if self.gallery(){columns(p)}else{1}).min(list.len());
        let limit=if self.gallery(){WARM}else{(urls.len()+4).min(WARM)};
        for o in list[start..].iter().chain(list[..start].iter().rev()){
            if urls.len()>=limit{break}
            let key=cover_key(o);if !urls.contains(&key){urls.push(key);}
        }
        urls.truncate(MAX_COVERS);
        urls
    }
    fn history(&self,p:&Panel)->Vec<Claim>{
        let mut out:Vec<_>=self.history.iter().chain(&p.extra.loot_claims).collect();
        let mut cleared=HashMap::<&str,&str>::new();
        for (id,at) in &self.cleared {
            let entry=cleared.entry(id.as_str()).or_insert(at.as_str());
            if at.as_str()>*entry{*entry=at.as_str();}
        }
        out.retain(|c|!cleared.get(c.offer.id.as_str()).is_some_and(|at|c.recorded_at.as_str()<=*at));
        out.sort_by(|a,b|b.recorded_at.cmp(&a.recorded_at));
        let mut keys=HashMap::<_,usize>::new();
        let mut dedup:Vec<Claim>=Vec::new();
        for c in out {
            let o=&c.offer;
            let title=loot::prime_title(&o.title);
            let product=if o.platform=="Steam" || (o.platform==PRIME && destination(o)==PRIME) || title.is_empty(){o.id.clone()}else{title};
            let key=(&o.platform,destination(o),o.addon(),product);
            if let Some(&i)=keys.get(&key){
                let prior:&Claim=&dedup[i];
                if c.confirmed && !prior.confirmed{dedup[i]=c.clone();}
            }else{
                keys.insert(key,dedup.len());
                dedup.push(c.clone());
            }
        }
        for c in &mut dedup{
            if loot::cents(&c.offer.worth).is_none(){
                if let Some(price)=self.prices.get(&c.offer.id){c.offer.worth=price.clone();continue;}
                if let Some(o)=self.feeds.iter().flat_map(|f|&f.games).find(|o|loot::same(o,&c.offer)&&loot::cents(&o.worth).is_some()){c.offer.worth=o.worth.clone();}
            }
        }
        dedup
    }
    fn offers(&self,p:&Panel,upcoming:bool)->Vec<Offer>{
        let mut out:Vec<Offer>=Vec::new();
        for (i,f) in self.feeds.iter().enumerate(){
            if !enabled(p,SOURCES[i]){continue}
            // Never offer an indefinite Steam listing after its cache is stale.
            if f.checked==0||unix_now().saturating_sub(f.checked)>(interval(p)/1000+1800){continue}
            for o in &f.games{
                if !enabled(p,&o.platform) || (p.extra.loot_skip_dlc && o.platform=="Steam" && o.addon()){continue}
                if o.steam.as_ref().is_some_and(|t|t.skip(p.extra.loot_skip_ai,p.extra.loot_skip_mature,p.extra.loot_minimum,&p.extra.loot_tags)){continue}
                let active=timestamp(&o.starts).map_or(true,|t|t<=unix_now());
                if timestamp(&o.ends).is_some_and(|t|t<=unix_now()){continue}
                if o.upcoming && active {continue} // refresh before presenting as available
                if o.upcoming!=upcoming||(!upcoming&&!active){continue}
                if let Some(existing)=out.iter_mut().find(|v|loot::same(*v,o)){
                    existing.dlc|=o.dlc;
                    if existing.image.is_empty(){existing.image=o.image.clone();}
                    else if existing.image!=o.image && !o.image.is_empty(){existing.image_fallback=Some(o.image.clone());}
                    if existing.description.is_empty(){existing.description=o.description.clone();}
                    if loot::cents(&existing.worth).is_none() && loot::cents(&o.worth).is_some(){existing.worth=o.worth.clone();}
                }else{out.push(o.clone());}
            }
        }
        if !upcoming && p.extra.loot_prime && unix_now().saturating_sub(self.prime.checked)<interval(p)/1000+1800{
            for o in &self.prime.games{
                if !p.extra.loot_prime_skip.iter().any(|s|s==destination(o)) &&
                    !timestamp(&o.ends).is_some_and(|t|t<=unix_now()) {out.push(o.clone());}
            }
        }
        out.sort_by_key(|o|(o.platform!="Epic",if upcoming{o.starts.clone()}else if o.ends.is_empty(){"9999".into()}else{o.ends.clone()},o.title.clone()));out
    }
    // Only metadata crosses the helper boundary. Legacy vaults have no offer IDs.
    fn saved_key(&self,c:&Claim)->bool{
        self.pending_keys.as_ref().map_or(c.code_saved,|v|v.iter().any(|k|{
            if k["store"]!=redemption(&c.offer){return false}
            match k["offerId"].as_str().filter(|id|!id.is_empty()){
                Some(id)=>id==c.offer.id,
                None=>c.code_saved && k["title"]==c.offer.title
            }
        }))
    }
    fn pending_key(&self,c:&Claim)->bool{
        c.code_saved && !c.confirmed && self.saved_key(c)
    }
    fn gallery(&self)->bool{matches!(self.tab,0|3)}
    fn list(&self,p:&Panel)->Vec<Offer>{
        self.filtered(p,&self.history(p))
    }
    fn filtered(&self,p:&Panel,history:&[Claim])->Vec<Offer>{
        let mut items=if self.tab==2{history.iter().filter(|c|self.saved_key(c)).map(|c|c.offer.clone()).collect::<Vec<_>>()}else{
            let mut list=self.offers(p,self.tab==1);
            if self.tab!=1{
                list.retain(|o|!history.iter().any(|c|loot::same(o,&c.offer)) && match self.tab{
                    3=>o.addon(),
                    4=>o.review || self.failed.contains(&o.id) || self.signed_out.contains(&o.platform),
                    _=>!o.addon()
                });
                if self.tab==4{
                    list.extend(history.iter().filter(|c|self.pending_key(c)).map(|c|c.offer.clone()));
                }
            }
            list
        };
        if self.store==0{
            items.retain(|o|store_filter::included(p,&o.platform));
        }else{
            let selected=STORES[self.store];
            items.retain(|o|o.platform==selected || redemption(o)==selected);
        }items
    }
    pub fn scroll(&mut self,p:&Panel,delta:i32){if self.picker.open{return}self.offset=(self.offset as i32-delta).clamp(0,self.max_offset(p,self.list(p).len()) as i32) as usize;}
}
pub(super) unsafe fn text_px(dc:HDC,s:&str,mut r:RECT,color:u32,size:i32,bold:bool,center:bool,strike:bool){
    let f=CreateFontW(-size,0,0,0,if bold{600}else{400},0,0,strike as u32,1,0,0,4,0,wide("Segoe UI").as_ptr());
    let old=SelectObject(dc,f);SetBkMode(dc,TRANSPARENT as i32);SetTextColor(dc,rgb(color));
    let v=wide(s);DrawTextW(dc,v.as_ptr(),v.len() as i32-1,&mut r,DT_SINGLELINE|DT_VCENTER|DT_END_ELLIPSIS|DT_NOPREFIX|if center{DT_CENTER}else{0});
    SelectObject(dc,old);DeleteObject(f);
}
fn redemption(o:&Offer)->&str{
    if o.platform==PRIME{destination(o)}else{&o.platform}
}
fn store_icon(name:&str)->&'static str{
    match name{
        "All stores"=>"all","Steam"=>"Steam","GOG"=>"GOG","Epic"=>"Epic",
        "IndieGala"=>"IndieGala",PRIME=>"Prime","Microsoft"=>"Microsoft",
        "Legacy Games"=>"Legacy","Amazon Games"=>"Amazon",_=>"gift"
    }
}
fn store(o:&Offer)->&str{if o.platform=="Epic"{"Epic Games"}else{&o.platform}}
// Early builds overwrote the user's background with a fixed navy snapshot.
// Only migrate that exact old default. Preserve dimensions, position and controls.
pub(super) fn inherit_legacy(panels:&mut [Panel]){
    let mut source=Panel::default();
    if let Some(p)=panels.iter().find(|p|p.extra.kind==0 && !p.extra.chain){
        source.copy_style(p);
        source.panel.light=p.panel.light;
    }
    fn visit(p:&mut Panel,source:&Panel){
        if p.extra.kind==loot::KIND && p.opt.source==0 && p.transparency==0 &&
            p.body_transparency==Some(0) && !p.opt.follow_alpha && !p.panel.glass &&
            p.opt.snapshot.is_some_and(|c|c.bg==0x10141d && c.bar==0x10141d &&
                c.accent==0x77e3ab && c.fg==0xf4f6fb && c.head==0 && c.body==0){
            p.theme=source.theme;
            p.transparency=source.transparency;
            p.body_transparency=source.body_transparency;
            p.black_body=source.black_body;
            p.extra.clear_body=source.extra.clear_body;
            p.extra.acrylic=source.extra.acrylic;
            p.panel.glass=source.panel.glass;
            p.panel.light=source.panel.light;
            p.opt.source=source.opt.source;
            p.opt.snapshot=source.opt.snapshot;
            p.opt.follow_alpha=source.opt.follow_alpha;
        }
        for tab in &mut p.panel.pages{visit(tab,source);}
    }
    for p in panels{visit(p,&source);}
}
pub(super) fn custom_header(s:&State,b:i32)->bool{
    s.p.extra.kind==loot::KIND && s.p.tab_count()==1 && s.p.panel.side==0 &&
        !s.up_now && s.edit.is_null() && b>=HEADER+28
}

thread_local! {
    static GLYPHS:RefCell<HashMap<(&'static str,u32,i32),Vec<u32>>> = RefCell::new(HashMap::new());
}
const STEAM_MARK:&str=r##"<g fill="currentColor" stroke="none"><path d="M11.979 0C5.678 0 .511 4.86.022 11.037l6.432 2.658c.545-.371 1.203-.59 1.912-.59.063 0 .125.004.188.006l2.861-4.142V8.91c0-2.495 2.028-4.524 4.524-4.524 2.494 0 4.524 2.031 4.524 4.527s-2.03 4.525-4.524 4.525h-.105l-4.076 2.911c0 .052.004.105.004.159 0 1.875-1.515 3.396-3.39 3.396-1.635 0-3.016-1.173-3.331-2.727L.436 15.27C1.862 20.307 6.486 24 11.979 24c6.627 0 11.999-5.373 11.999-12S18.605 0 11.979 0zM7.54 18.21l-1.473-.61c.262.543.714.999 1.314 1.25 1.297.539 2.793-.076 3.332-1.375.263-.63.264-1.319.005-1.949s-.75-1.121-1.377-1.383c-.624-.26-1.29-.249-1.878-.03l1.523.63c.956.4 1.409 1.5 1.009 2.455-.397.957-1.497 1.41-2.454 1.012H7.54zm11.415-9.303c0-1.662-1.353-3.015-3.015-3.015-1.665 0-3.015 1.353-3.015 3.015 0 1.665 1.35 3.015 3.015 3.015 1.663 0 3.015-1.35 3.015-3.015zm-5.273-.005c0-1.252 1.013-2.266 2.265-2.266 1.249 0 2.266 1.014 2.266 2.266 0 1.251-1.017 2.265-2.266 2.265-1.253 0-2.265-1.014-2.265-2.265z"/></g>"##;
fn glyph(key:&str,col:u32,size:i32)->Vec<u32>{
    let col=super::brands::color(key,col);
    if let Some(pixels)=super::brands::render(key,col,size){return pixels}
    let shape=match key{
        "fence"=>r##"<path d="M2 10h20M2 17h20M4 21V5l1-2 1 2v16M11 21V5l1-2 1 2v16M18 21V5l1-2 1 2v16"/>"##,
        "gate"=>r##"<path d="M2 21V4M22 21V4M2 9q10-10 20 0v10H2zM12 4v15M3 10l9 8 9-8"/>"##,
        "monitor"=>r##"<rect x="2" y="3" width="20" height="14" rx="2"/><path d="M12 17v4M7 21h10"/>"##,
        "chain"=>r##"<path d="M10 13a5 5 0 0 0 7.5.4l3-3a5 5 0 0 0-7-7l-2 2M14 11a5 5 0 0 0-7.5-.4l-3 3a5 5 0 0 0 7 7l2-2"/>"##,
        "flask"=>r##"<path d="M8 3h8M10 3v7L4 19q-1 2 2 2h12q3 0 2-2l-6-9V3M8 14h8"/>"##,
        "eye"=>r##"<path d="M1.7 12Q5.8 4.7 12 4.7T22.3 12Q18.2 19.3 12 19.3T1.7 12Z" stroke-width="2.3"/><circle cx="12" cy="12" r="3.2" fill="currentColor" stroke="none"/>"##,
        "eye-off"=>r##"<path d="M3 3l18 18M9 5q8-2 13 7l-3 4M6 7q-3 2-4 5 5 9 14 7M9 10a3 3 0 0 0 5 5" stroke-width="2.2"/>"##,
        "gear"=>r##"<path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915" />
  <circle cx="12" cy="12" r="3" />"##,
        "gift"=>r##"<path d="M12 7v14" />
  <path d="M20 11v8a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-8" />
  <path d="M7.5 7a1 1 0 0 1 0-5A4.8 8 0 0 1 12 7a4.8 8 0 0 1 4.5-5 1 1 0 0 1 0 5" />
  <rect x="3" y="7" width="18" height="4" rx="1" />"##,
        "clock"=>r##"<circle cx="12" cy="12" r="10" />
  <path d="M12 6v6l4 2" />"##,
        "check"=>r##"<path d="M20 6 9 17l-5-5" />"##,
        "checked"=>r##"<circle cx="12" cy="12" r="10" />
  <path d="m16 9-5.5 5.5L8 12" />"##,
        "left"=>r##"<path d="M15 5l-7 7 7 7"/>"##,
        "right"=>r##"<path d="M9 5l7 7-7 7"/>"##,
        "down"=>r##"<path d="m6 9 6 6 6-6" />"##,
        "refresh"=>r##"<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8" />
  <path d="M21 3v5h-5" />
  <path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16" />
  <path d="M8 16H3v5" />"##,
        "Prime"=>r##"<path fill="currentColor" stroke="none" d="M3 13L1 3l6 4 5-6 5 6 6-4-2 10Z"/><path stroke-width="2.3" d="M2 17q10 7 19 0m-5-1 6-1-1 6"/>"##,
        "all"=>r##"<rect x="3" y="3" width="7" height="7" rx="1.2"/><rect x="14" y="3" width="7" height="7" rx="1.2"/><rect x="3" y="14" width="7" height="7" rx="1.2"/><rect x="14" y="14" width="7" height="7" rx="1.2"/>"##,
        "calendar"=>r##"<rect x="3" y="5" width="18" height="16" rx="3"/><path d="M7 3v4m10-4v4M3 10h18"/>"##,
        "key"=>r##"<path d="M10 11a6 6 0 1 1 4 4l-2 2h-2v2H8v2H3v-4Z"/><circle cx="16.5" cy="7.5" r=".9"/>"##,
        "attention"=>r##"<circle cx="12" cy="12" r="9.5"/><path d="M12 6.5v7M12 17v.2"/>"##,
        "puzzle"=>r##"<path d="M3 6h5a3 3 0 1 1 6 0h4v4a3 3 0 1 1 0 6v5h-5a3 3 0 1 0-6 0H3v-5a3 3 0 1 0 0-6Z"/>"##,
        "IndieGala"=>r##"<path stroke-width="3.4" d="M7 5 3 19M21 6q-7-4-11 4t7 8l3-7h-5"/>"##,
        "Microsoft"=>r##"<g stroke="none"><path fill="#f25022" d="M1 1h10.5v10.5H1z"/><path fill="#7fba00" d="M12.5 1H23v10.5H12.5z"/><path fill="currentColor" d="M1 12.5h10.5V23H1z"/><path fill="#ffb900" d="M12.5 12.5H23V23H12.5z"/></g>"##,
        "Amazon"=>r##"<circle cx="12" cy="12" r="12" fill="#152743" stroke="none"/><path stroke="white" stroke-width="2.4" d="M8 6c1-5 9-5 9 0v8m0-6c-11-1-10 10-3 6l3-3"/><path stroke-width="2" d="M4 16q8 7 16 0m-3 0 4-1-1 4"/>"##,
        "Legacy"=>r##"<path fill="currentColor" stroke="none" d="M12 1 2 6v12l10 5 10-5V6z"/><path stroke="#26144d" stroke-width="3" d="M9 7v10h6"/>"##,
        "games"=>r##"<line x1="6" x2="10" y1="11" y2="11" />
  <line x1="8" x2="8" y1="9" y2="13" />
  <line x1="15" x2="15.01" y1="12" y2="12" />
  <line x1="18" x2="18.01" y1="10" y2="10" />
  <path d="M17.32 5H6.68a4 4 0 0 0-3.978 3.59l-.017.152C2.604 9.416 2 14.456 2 16a3 3 0 0 0 3 3c1 0 1.5-.5 2-1l1.414-1.414A2 2 0 0 1 9.828 16h4.344a2 2 0 0 1 1.414.586L17 18c.5.5 1 1 2 1a3 3 0 0 0 3-3c0-1.545-.604-6.584-.685-7.258q-.01-.075-.017-.151A4 4 0 0 0 17.32 5" />"##,
        "Steam"|"steam-menu"=>STEAM_MARK,
        "Epic"=>r##"<rect x="3" y="2" width="18" height="17.5" rx="2" fill="#101b35" stroke="none"/><g fill="currentColor" stroke="none"><path d="M3.537 0C2.165 0 1.66.506 1.66 1.879V18.44a4.262 4.262 0 00.02.433c.031.3.037.59.316.92.027.033.311.245.311.245.153.075.258.13.43.2l8.335 3.491c.433.199.614.276.928.27h.002c.314.006.495-.071.928-.27l8.335-3.492c.172-.07.277-.124.43-.2 0 0 .284-.211.311-.243.28-.33.285-.621.316-.92a4.261 4.261 0 00.02-.434V1.879c0-1.373-.506-1.88-1.878-1.88zm13.366 3.11h.68c1.138 0 1.688.553 1.688 1.696v1.88h-1.374v-1.8c0-.369-.17-.54-.523-.54h-.235c-.367 0-.537.17-.537.539v5.81c0 .369.17.54.537.54h.262c.353 0 .523-.171.523-.54V8.619h1.373v2.143c0 1.144-.562 1.71-1.7 1.71h-.694c-1.138 0-1.7-.566-1.7-1.71V4.82c0-1.144.562-1.709 1.7-1.709zm-12.186.08h3.114v1.274H6.117v2.603h1.648v1.275H6.117v2.774h1.74v1.275h-3.14zm3.816 0h2.198c1.138 0 1.7.564 1.7 1.708v2.445c0 1.144-.562 1.71-1.7 1.71h-.799v3.338h-1.4zm4.53 0h1.4v9.201h-1.4zm-3.13 1.235v3.392h.575c.354 0 .523-.171.523-.54V4.965c0-.368-.17-.54-.523-.54zm-3.74 10.147a1.708 1.708 0 01.591.108 1.745 1.745 0 01.49.299l-.452.546a1.247 1.247 0 00-.308-.195.91.91 0 00-.363-.068.658.658 0 00-.28.06.703.703 0 00-.224.163.783.783 0 00-.151.243.799.799 0 00-.056.299v.008a.852.852 0 00.056.31.7.7 0 00.157.245.736.736 0 00.238.16.774.774 0 00.303.058.79.79 0 00.445-.116v-.339h-.548v-.565H7.37v1.255a2.019 2.019 0 01-.524.307 1.789 1.789 0 01-.683.123 1.642 1.642 0 01-.602-.107 1.46 1.46 0 01-.478-.3 1.371 1.371 0 01-.318-.455 1.438 1.438 0 01-.115-.58v-.008a1.426 1.426 0 01.113-.57 1.449 1.449 0 01.312-.46 1.418 1.418 0 01.474-.309 1.58 1.58 0 01.598-.111 1.708 1.708 0 01.045 0zm11.963.008a2.006 2.006 0 01.612.094 1.61 1.61 0 01.507.277l-.386.546a1.562 1.562 0 00-.39-.205 1.178 1.178 0 00-.388-.07.347.347 0 00-.208.052.154.154 0 00-.07.127v.008a.158.158 0 00.022.084.198.198 0 00.076.066.831.831 0 00.147.06c.062.02.14.04.236.061a3.389 3.389 0 01.43.122 1.292 1.292 0 01.328.17.678.678 0 01.207.24.739.739 0 01.071.337v.008a.865.865 0 01-.081.382.82.82 0 01-.229.285 1.032 1.032 0 01-.353.18 1.606 1.606 0 01-.46.061 2.16 2.16 0 01-.71-.116 1.718 1.718 0 01-.593-.346l.43-.514c.277.223.578.335.9.335a.457.457 0 00.236-.05.157.157 0 00.082-.142v-.008a.15.15 0 00-.02-.077.204.204 0 00-.073-.066.753.753 0 00-.143-.062 2.45 2.45 0 00-.233-.062 5.036 5.036 0 01-.413-.113 1.26 1.26 0 01-.331-.16.72.72 0 01-.222-.243.73.73 0 01-.082-.36v-.008a.863.863 0 01.074-.359.794.794 0 01.214-.283 1.007 1.007 0 01.34-.185 1.423 1.423 0 01.448-.066 2.006 2.006 0 01.025 0zm-9.358.025h.742l1.183 2.81h-.825l-.203-.499H8.623l-.198.498h-.81zm2.197.02h.814l.663 1.08.663-1.08h.814v2.79h-.766v-1.602l-.711 1.091h-.016l-.707-1.083v1.593h-.754zm3.469 0h2.235v.658h-1.473v.422h1.334v.61h-1.334v.442h1.493v.658h-2.255zm-5.3.897l-.315.793h.624zm-1.145 5.19h8.014l-4.09 1.348z"/></g>"##,
        "GOG"=>r##"<rect width="24" height="24" rx="3" fill="currentColor" stroke="none"/><g fill="white" stroke="none"><path d="M7.15 15.24H4.36a.4.4 0 0 0-.4.4v2c0 .21.18.4.4.4h2.8v1.32h-3.5c-.56 0-1.02-.46-1.02-1.03v-3.39c0-.56.46-1.02 1.03-1.02h3.48v1.32zM8.16 11.54c0 .58-.47 1.05-1.05 1.05H2.63v-1.35h3.78a.4.4 0 0 0 .4-.4V6.39a.4.4 0 0 0-.4-.4H4.39a.4.4 0 0 0-.41.4v2.02c0 .23.18.4.4.4H6v1.35H3.68c-.58 0-1.05-.46-1.05-1.04V5.68c0-.57.47-1.04 1.05-1.04H7.1c.58 0 1.05.47 1.05 1.04v5.86zM21.36 19.36h-1.32v-4.12h-.93a.4.4 0 0 0-.4.4v3.72h-1.33v-4.12h-.93a.4.4 0 0 0-.4.4v3.72h-1.33v-4.42c0-.56.46-1.02 1.03-1.02h5.61v5.44zM21.37 11.54c0 .58-.47 1.05-1.05 1.05h-4.48v-1.35h3.78a.4.4 0 0 0 .4-.4V6.39a.4.4 0 0 0-.4-.4h-2.03a.4.4 0 0 0-.4.4v2.02c0 .23.18.4.4.4h1.62v1.35H16.9c-.58 0-1.05-.46-1.05-1.04V5.68c0-.57.47-1.04 1.05-1.04h3.43c.58 0 1.05.47 1.05 1.04v5.86zM13.72 4.64h-3.44c-.58 0-1.04.47-1.04 1.04v3.44c0 .58.46 1.04 1.04 1.04h3.44c.57 0 1.04-.46 1.04-1.04V5.68c0-.57-.47-1.04-1.04-1.04m-.3 1.75v2.02a.4.4 0 0 1-.4.4h-2.03a.4.4 0 0 1-.4-.4V6.4c0-.22.17-.4.4-.4H13c.23 0 .4.18.4.4zM12.63 13.92H9.24c-.57 0-1.03.46-1.03 1.02v3.39c0 .57.46 1.03 1.03 1.03h3.39c.57 0 1.03-.46 1.03-1.03v-3.39c0-.56-.46-1.02-1.03-1.02m-.3 1.72v2a.4.4 0 0 1-.4.4v-.01H9.94a.4.4 0 0 1-.4-.4v-1.99c0-.22.18-.4.4-.4h2c.22 0 .4.18.4.4zM23.49 1.1a1.74 1.74 0 0 0-1.24-.52H1.75A1.74 1.74 0 0 0 0 2.33v19.34a1.74 1.74 0 0 0 1.75 1.75h20.5A1.74 1.74 0 0 0 24 21.67V2.33c0-.48-.2-.92-.51-1.24m0 20.58a1.23 1.23 0 0 1-1.24 1.24H1.75A1.23 1.23 0 0 1 .5 21.67V2.33a1.23 1.23 0 0 1 1.24-1.24h20.5a1.24 1.24 0 0 1 1.24 1.24v19.34z"/></g>"##,
        _=>return vec![]
    };
    let backing=if key=="Steam" {
        r##"<circle cx="12" cy="12" r="11.8" stroke="none" fill="white"/>"##
    } else {""};
    let xml=format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" color="#{col:06x}" fill="none" stroke="#{col:06x}" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round">{backing}{shape}</svg>"##);
    crate::svg::render(xml.as_bytes(),size as u32).map(|v|v.0).unwrap_or_default()
}
pub(super) fn ink(col:u32,a:u32)->u32 {
    let ch=|n:u32| ((((col>>n)&255)*a+127)/255)<<n;
    a<<24|ch(16)|ch(8)|ch(0)
}
// The same top-down DIB as the current GDI pass. Flush queued GDI work before
// touching its pixels. Bounds use the actual bitmap during resize/roll animations.
pub(super) struct Canvas {pub(super) bits:*mut u32,pub(super) w:i32,pub(super) h:i32}
impl Canvas {
    pub(super) unsafe fn icon(&self,key:&'static str,x:i32,y:i32,n:i32,col:u32){
        GdiFlush();
        GLYPHS.with(|cache|{
            let mut map=cache.borrow_mut();
            let col=super::brands::color(key,col);
            if map.len()>=96 && !map.contains_key(&(key,col,n)){map.clear();}
            let data=map.entry((key,col,n)).or_insert_with(||glyph(key,col,n));
            for (i,&src) in data.iter().enumerate(){
                let (u,v)=(x+i as i32%n,y+i as i32/n);
                if src!=0 && (0..self.w).contains(&u) && (0..self.h).contains(&v) {
                    let dst=self.bits.add((v*self.w+u) as usize);
                    *dst=raster::composite(src,*dst);
                }
            }
        });
    }
    // 1px antialiased keys and tinted glass, keeping the desktop alpha intact.
    pub(super) unsafe fn pane(&self,r:RECT,rad:i32,body:u32,line:u32){
        GdiFlush();
        let radius=rad.min((r.right-r.left)/2).min((r.bottom-r.top)/2).max(0);
        for y in r.top.max(0)..r.bottom.min(self.h){
            let dy=(y-r.top).min(r.bottom-y-1);
            for x in r.left.max(0)..r.right.min(self.w){
                let dx=(x-r.left).min(r.right-x-1);
                let src=if dx<radius && dy<radius{
                    let u=(radius-dx) as f32-0.5;
                    let v=(radius-dy) as f32-0.5;
                    let d=radius as f32+0.5-(u*u+v*v).sqrt();
                    if d<=0.0{continue}
                    let outer=d.min(1.0);
                    let inner=(d-1.0).clamp(0.0,1.0);
                    let channel=|n:u32| (((((line>>n)&255) as f32*(outer-inner)+((body>>n)&255) as f32*inner)+0.5) as u32)<<n;
                    channel(24)|channel(16)|channel(8)|channel(0)
                }else if dx==0 || dy==0 {line} else {body};
                if src!=0{
                    let dst=self.bits.add((y*self.w+x) as usize);
                    *dst=raster::composite(src,*dst);
                }
            }
        }
    }
}
unsafe fn artwork(dc:HDC,a:&Loot,o:&Offer,r:RECT,bg:u32,full:bool){
    let saved=SaveDC(dc);
    let region=CreateRoundRectRgn(r.left,r.top,r.right+1,r.bottom+1,17,17);
    ExtSelectClipRgn(dc,region,RGN_AND);DeleteObject(region);
    let key=cover_key(o);
    let large=if full{a.art.featured_art(&key)}else{None};
    if let Some(art)=large.or_else(||a.art.find(&key)){
        SetStretchBltMode(dc,HALFTONE as _);SetBrushOrgEx(dc,0,0,nil());
        draw_art(dc,art,r.left,r.top,r.right-r.left,r.bottom-r.top);
    }else{
        let base=match o.platform.as_str(){"Steam"=>0x154f79,"GOG"=>0x60328a,PRIME=>0x2358a6,"IndieGala"=>0x922e41,"Epic"=>0x384359,_=>bg};
        fill(dc,r,base);
        let mid=(r.top+r.bottom)/2;
        let y=if r.bottom-r.top>90{r.top+5}else{mid-13};
        text_px(dc,store(o),rect(r.left,y,r.right,y+26),0xe2efff,13,true,true,false);
    }
    RestoreDC(dc,saved);
}
// A small, high-contrast redemption badge stays legible over light and dark covers.
fn badge_rect(r:RECT)->RECT{
    let n=if r.right-r.left<85{14}else{20};
    rect(r.right-5-n,r.bottom-5-n,r.right-5,r.bottom-5)
}
unsafe fn cover_badge(c:&Canvas,o:&Offer,r:RECT){
    let b=badge_rect(r);
    let n=b.right-b.left;
    let key=store_icon(redemption(o));
    let radius=if key=="Steam"{n/2}else{4};
    c.pane(rect(b.left-1,b.top-1,b.right+1,b.bottom+1),radius+1,ink(0x080c14,210),ink(0x080c14,150));
    c.pane(b,radius,ink(0x0a101b,248),ink(0xffffff,90));
    c.icon(key,b.left+1,b.top+1,n-2,0xffffff);
}
const STRIP:[&str;5]=["Epic","Steam","GOG",PRIME,"IndieGala"];
const GRID_TOP:i32=TOP;
const FILTERS:[usize;6]=[0,1,2,3,5,4];
fn tab_rect(w:i32,i:usize)->RECT{
    let edge=|j:usize|9+(w-18)*j as i32/5;
    rect(edge(i),TAB_TOP,edge(i+1),TAB_END)
}
fn tab_at(w:i32,x:i32,y:i32)->Option<usize>{
    (0..5).find(|&i|hit(tab_rect(w,i),x,y))
}
fn filter_rect(w:i32,i:usize)->RECT{
    let edge=|j:usize|9+(w-18)*j as i32/6;
    rect(edge(i),FILTER_TOP,edge(i+1),FILTER_END)
}
fn hit(r:RECT,x:i32,y:i32)->bool{x>=r.left && x<r.right && y>=r.top && y<r.bottom}
fn filter_at(w:i32,x:i32,y:i32)->Option<usize>{
    FILTERS.iter().enumerate().find_map(|(i,&id)|hit(filter_rect(w,i),x,y).then_some(id))
}
fn gallery_button(r:RECT,full:bool)->RECT{
    let w=r.right-r.left;
    if full{
        let bw=if w<325{68}else{110};
        rect(r.right-bw-13,r.bottom-56,r.right-13,r.bottom-23)
    }else{
        rect(r.left+9,r.bottom-31,r.left+9+if w<170{55}else{66},r.bottom-7)
    }
}
fn arrows(r:RECT)->[RECT;2]{
    let y=r.top+(r.bottom-r.top)/2;
    [r.left+6,r.right-34].map(|x|rect(x,y-17,x+28,y+17))
}
const SLIDE_MS:u64=265;
const SLIDE_TIMER:usize=73;
fn slots(list:&[Offer])->Vec<Vec<usize>>{
    let mut groups:Vec<Vec<usize>>=vec![vec![];STRIP.len()];
    for(i,o)in list.iter().enumerate(){
        let n=STRIP.iter().position(|v|*v==o.platform).unwrap_or(0);
        groups[n].push(i);
    }
    groups.retain(|v|!v.is_empty());
    groups
}
// One turn per store. Each circuit advances that store's own selection.
fn featured(list:&[Offer],turn:usize)->usize{
    let groups=slots(list);
    if groups.is_empty(){return 0}
    let group=&groups[turn%groups.len()];
    group[(turn/groups.len())%group.len()]
}
fn columns(p:&Panel)->usize{
    let target=p.extra.loot_card_width;
    if target==0{return 2}
    ((p.w-16)/(i32::from(target.clamp(112,360))+10)).clamp(1,6) as usize
}
fn grid(p:&Panel,b:i32)->(i32,i32,usize){
    let w=p.w;
    let space=b-GRID_TOP-FOOT;
    let hero=if space>=266{((w-26)*9/16+16).min(space-120).clamp(142,330)}else{0};
    let free=space-hero-if hero>0{10}else{0};
    let ideal=if p.extra.loot_card_width==0{(w/3).clamp(120,208)}else{(i32::from(p.extra.loot_card_width)*2/3).clamp(92,225)};
    let rows=if free<90{0}else if free<210{1}else{((free+10)/(ideal+10)).max(if p.extra.loot_card_width==0{2}else{1})};
    let height=if rows==0{0}else{((free+10)/rows-10).min(225)};
    (hero,height,rows as usize)
}
impl Loot {
    fn max_offset(&self,p:&Panel,len:usize)->usize{
        if !self.gallery(){return len.saturating_sub(1)}
        let (hero,_,rows)=grid(p,p.h);
        if len<=2 || (hero>0 && len<=rows*columns(p)+1) {return 0}
        len.div_ceil(columns(p)).saturating_sub(rows)
    }
    fn reset_grid(&mut self){
        self.turn=0;self.offset=0;self.view=None;self.last_turn=0;self.slide=None;
    }
    fn move_to(&mut self,list:&[Offer],turn:usize,dir:i32,now:u64)->bool{
        if list.len()<2{return false}
        let old=featured(list,self.turn);
        self.turn=turn;self.last_turn=now;self.view=None;
        if old==featured(list,turn){return false}
        self.slide=Some((now,old,dir));true
    }
    fn rotate(&mut self,p:&Panel,paused:bool,now:u64)->bool{
        if paused || !self.gallery() || self.last_turn==0 || grid(p,p.h).0==0{self.last_turn=now;return false}
        if now.saturating_sub(self.last_turn)<8000{return false}
        self.last_turn=now;
        let list=self.list(p);
        self.move_to(&list,self.turn+1,-1,now)
    }
    fn shift(&mut self,list:&[Offer],dir:i32)->bool{
        let groups=slots(list);
        if groups.is_empty(){return false}
        let turn=if dir>0{self.turn+1}else if self.turn>0{self.turn-1}
            else{groups.len()*groups.last().unwrap().len()-1};
        self.move_to(list,turn,dir,unsafe{GetTickCount64()})
    }
}
pub(super) unsafe fn carousel(h:HWND,inside:bool){
    let now=GetTickCount64();
    let started=state(h,|s|s.p.extra.kind==loot::KIND &&
        s.widget.loot.rotate(&s.p,inside||s.busy||s.roll.height!=s.p.h||IsWindowVisible(h)==0,now));
    if started{SetTimer(h,SLIDE_TIMER,32,None);InvalidateRect(h,null(),0);}
}
pub(super) unsafe fn animation(h:HWND){
    let done=state(h,|s|{
        let a=&mut s.widget.loot;
        if a.slide.is_some_and(|(t,_,_)|GetTickCount64().saturating_sub(t)<SLIDE_MS){return false}
        a.slide=None;true
    });
    if done{KillTimer(h,SLIDE_TIMER);}
    InvalidateRect(h,null(),0);
}
fn card_positions(a:&Loot,p:&Panel,b:i32,list:&[Offer])->Vec<(usize,RECT,bool)>{
    let w=p.w;let mut out=Vec::new();
    if list.is_empty(){return out}
    if !a.gallery(){
        let row=if w<365{82}else{ROW};
        let mut y=if a.tab==2{TOP+27}else if a.tab==4{TOP+34}else{TOP};
        for i in a.offset.min(a.max_offset(p,list.len()))..list.len(){
            if y+row>b-(if a.tab==2{0}else{38}){break}
            out.push((i,rect(12,y,w-12,y+row),false));y+=row;
        }
        return out
    }
    let (height,cell,rows)=grid(p,b);
    let mut top=GRID_TOP;
    if height>0{
        let i=featured(list,a.turn);
        out.push((i,rect(13,top,w-13,top+height),true));
        if list.len()==1{return out}
        top+=height+10;
    }
    let offset=a.offset.min(a.max_offset(p,list.len()));
    // Two results should always be reachable together, even with a large card
    // preference and only one row. Keep the original width if both fit vertically.
    let cols=if height==0 && rows==1 && list.len()==2 {2} else {columns(p)};
    // If the full selection fits, spend every slot on a distinct offer.
    // In scrolling galleries keep the grid stationary as the carousel rotates.
    let omit=out.first().filter(|_|list.len()<=rows*cols+1).map(|v|v.0);
    for (n,i) in (0..list.len()).filter(|i|Some(*i)!=omit).skip(offset*cols).take(rows*cols).enumerate(){
        let y=top+(n/cols) as i32*(cell+10);
        let edge=|k:usize|13+(w-16)*k as i32/cols as i32;
        let (x,right)=(edge(n%cols),edge(n%cols+1)-10);
        out.push((i,rect(x,y,right,y+cell),false));
    }
    out
}
unsafe fn store_bar(c:&Canvas,dc:HDC,a:&Loot,p:&Panel,fg:u32,accent:u32){
    let w=c.w;
    c.pane(rect(9,FILTER_TOP,w-9,FILTER_END),9,ink(fg,14),ink(fg,42));
    for (i,&id) in FILTERS.iter().enumerate(){
        let r=filter_rect(w,i);
        let selected=a.store==id;
        if i>0{c.pane(rect(r.left,r.top+7,r.left+1,r.bottom-7),0,0,ink(fg,50));}
        let label=match id{0=>store_filter::label(p),5=>"Prime",4 if w<438=>"Indie",_=>STORES[id]};
        let color=if selected{accent}else{fg};
        c.icon(store_icon(STORES[id]),(r.left+r.right)/2-10,r.top+4,20,color);
        text_px(dc,label,rect(r.left,r.top+23,r.right,r.bottom-4),color,if id==0 && w<285{9}else if w<305{10}else if w<390{11}else{13},selected,true,false);
        if selected{fill(dc,rect(r.left+7,r.bottom-3,r.right-7,r.bottom),accent);}
    }
}
impl Canvas{
    unsafe fn shade(&self,r:RECT,start:i32){
        GdiFlush();
        for y in start.max(r.top).max(0)..r.bottom.min(self.h){
            let t=((y-start)*255/(r.bottom-start).max(1)).clamp(0,255) as u32;
            let src=ink(0x090e16,(t*2).min(242));
            let gap=match r.bottom-y{1=>6,2=>4,3=>3,4..=5=>2,6..=7=>1,_=>0};
            for x in (r.left+gap).max(0)..(r.right-gap).min(self.w){
                let dst=self.bits.add((y*self.w+x) as usize);
                *dst=raster::composite(src,*dst);
            }
        }
    }
}
unsafe fn gallery_card(dc:HDC,c:&Canvas,a:&Loot,p:&Panel,list:&[Offer],i:usize,r:RECT,full:bool){
    let o=&list[i];let w=r.right-r.left;let h=r.bottom-r.top;
    let mint=0xa3fbd1;let white=0xf9fbff;let muted=0xdfe7ee;
    let small=w<170;let retry=a.failed.contains(&o.id);
    let action=if p.extra.loot_list_only{"Open"}else if o.review{"Review"}else if retry{"Retry"}else if full && w>=325{"Claim game"}else{"Claim"};
    let reserve=if full{38}else if h<120{19}else{26};
    let art=r;
    c.pane(r,11,ink(0x101620,254),ink(white,58));
    let saved=SaveDC(dc);
    let clip=CreateRoundRectRgn(r.left+1,r.top+1,r.right,r.bottom,20,20);
    ExtSelectClipRgn(dc,clip,RGN_AND);DeleteObject(clip);
    let mut x=0;
    if let Some((start,old,dir))=a.slide.filter(|_|full){
        let t=(GetTickCount64().saturating_sub(start) as f32/SLIDE_MS as f32).min(1.);
        x=((1.-t).powi(3)*w as f32)as i32*dir;
        if x!=0 && old<list.len(){
            let shift=x-dir*w;
            artwork(dc,a,&list[old],rect(art.left+shift,art.top,art.right+shift,art.bottom),0x202d40,true);
        }
    }
    artwork(dc,a,o,rect(art.left+x,art.top,art.right+x,art.bottom),0x202d40,full);
    RestoreDC(dc,saved);
    c.shade(r,art.bottom-reserve-if full{66}else{39});
    if full{
        // Fit the badge below the action button without covering it.
        cover_badge(c,o,rect(r.right-64,r.top,r.right-4,r.bottom));
        let left=r.left+14;
        let btn=gallery_button(r,true);
        if let Some(logo)=a.art.find(&logo_key(o)).filter(|_|p.extra.loot_grid_art && h>=164 && a.slide.is_none()){
            draw_logo(c,logo,rect(left,r.bottom-119,r.right-43,r.bottom-57));
        }else{
            text_px(dc,&o.title,rect(left,r.bottom-81,r.right-12,r.bottom-55),white,if w<350{19}else{22},true,false,false);
        }
        let label=if o.membership && destination(o)==PRIME{"Prime Gaming".to_string()}else if o.membership{format!("{} · Prime",destination(o))}else{store(o).into()};
        let key=store_icon(redemption(o));
        c.icon(key,left,r.bottom-53,17,white);
        text_px(dc,&label,rect(left+22,r.bottom-56,btn.left-4,r.bottom-33),muted,13,false,false,false);
        if !o.ends.is_empty(){
            c.icon("clock",left,r.bottom-31,14,muted);
            text_px(dc,&countdown(&o.ends,false),rect(left+19,r.bottom-35,btn.left-4,r.bottom-14),muted,12,false,false,false);
        }
        if !o.membership && (w>378 || o.ends.is_empty()){
            let start=if o.ends.is_empty(){left}else{left+134};
            price(dc,o,start,r.bottom-37,btn.left-3,white,muted,12);
        }
        c.pane(btn,9,ink(mint,255),ink(0xd6ffef,255));
        text_px(dc,action,btn,0x081c17,14,true,true,false);
        if list.len()>1{
            for (button,key) in arrows(r).into_iter().zip(["left","right"]){
                c.pane(button,9,ink(0x08121e,147),ink(white,58));
                c.icon(key,button.left+3,button.top+6,22,white);
            }
            let count=slots(list).len();
            let count=if count==1{list.len().min(7)}else{count};
            for j in 0..count{
                let cx=(r.right+r.left)/2+(j as i32*2-count as i32+1)*7;
                let selected=j==a.turn%count;
                let half=if selected{6}else{3};let color=if selected{ink(mint,255)}else{ink(white,118)};
                c.pane(rect(cx-half,r.bottom-12,cx+half,r.bottom-6),3,color,color);
            }
        }
    }else{
        let left=r.left+9;let bottom=r.bottom;
        let btn=gallery_button(r,false);
        text_px(dc,&o.title,rect(left,bottom-56,r.right-5,bottom-31),white,if small{13}else{16},true,false,false);
        c.pane(btn,7,ink(0x0e221d,160),ink(mint,235));
        text_px(dc,action,btn,mint,12,true,true,false);
        cover_badge(c,o,r);
        if w>=175{
            let detail=if o.membership{"PRIME"}else{"FREE"};
            if w>=211 && !o.membership{price(dc,o,btn.right+7,bottom-32,r.right-29,white,muted,11);}
            else{text_px(dc,detail,rect(btn.right+4,bottom-31,r.right-28,bottom-7),muted,11,true,true,false);}
        }
    }
}
unsafe fn brand(dc:HDC,c:&Canvas,o:&Offer,x:i32,y:i32,right:i32,fg:u32){
    let name=store_icon(redemption(o));
    c.icon(name,x,y+1,18,fg);
    text_px(dc,redemption(o),rect(x+23,y-1,right,y+22),fg,13,false,false,false);
}
unsafe fn price(dc:HDC,o:&Offer,x:i32,y:i32,right:i32,fg:u32,muted:u32,size:i32){
    if o.membership{text_px(dc,"PRIME",rect(x,y,right,y+24),fg,size,true,false,false);return}
    let mut at=x;
    if let Some(n)=loot::cents(&o.worth){
        let price=loot::dollars(n);
        let width=(price.len() as i32*size*54/100+6).min(right-x-size*3-6);
        if width>30{
            text_px(dc,&price,rect(x,y,x+width,y+24),muted,size,false,false,true);
            at+=width+6;
        }
    }
    text_px(dc,"FREE",rect(at,y,right,y+24),fg,size+1,true,false,false);
}
pub unsafe fn draw(dc:HDC,s:&State,w:i32,b:i32,fg:u32,bits:*mut u32){
    let p=&s.p;let a=&s.widget.loot;
    let c=Canvas{bits,w,h:b};
    let dark=fg>=0x808080;
    let muted=if dark{0xd9e2ef}else{0x253653};
    let accent=if dark{0xa3fbd1}else{0x07553d};
    let edge=ink(fg,86);let rule=ink(fg,59);
    let narrow=w<365;
    let history=a.history(p);
    let list=a.filtered(p,&history);
    let labels=if w>=435{["Games","Upcoming","Claimed Keys","DLC","Attention"]}
        else if w>=355{["Games","Upcoming","Keys","DLC","Attention"]}
        else{["Games","Soon","Keys","DLC","Review"]};
    let custom=custom_header(s,b);
    if custom{
        c.icon("gift",12,7,26,accent);
        text_px(dc,&p.title,rect(46,2,w-82,35),fg,if w<365{17}else{21},true,false,false);
    }
    controls::toolbar(dc,&c,p,a,custom,accent,muted);
    let (iy,n)=if custom{(8,21)}else{(HEADER-1,15)};
    c.icon("refresh",w-74,iy,n,fg);c.icon("gear",w-34,iy,n,fg);
    let tabs=rect(9,TAB_TOP,w-9,TAB_END);
    c.pane(tabs,11,ink(fg,12),edge);
    for(i,t)in labels.iter().enumerate(){
        let r=tab_rect(w,i);
        let color=if i==a.tab{accent}else{fg};
        if i==a.tab{c.pane(r,11,ink(accent,50),ink(accent,130));}
        else if i>0 && i-1!=a.tab {c.pane(rect(r.left,r.top+9,r.left+1,r.bottom-9),0,0,rule);}
        c.icon(TAB_ICONS[i],(r.left+r.right)/2-10,r.top+5,20,color);
        text_px(dc,t,rect(r.left,r.top+25,r.right,r.bottom-2),color,if w<325{10}else if w<480{12}else{14},i==a.tab,true,false);
    }
    store_bar(&c,dc,a,p,fg,accent);
    if a.tab==2{
        text_px(dc,"Claimed keys",rect(11,TOP,w-112,TOP+27),fg,16,true,false,false);
        text_px(dc,"Overview  ›",rect(w-88,TOP,w-7,TOP+27),accent,14,true,true,false);
    }
    if a.tab==4{
        text_px(dc,"Accounts",rect(12,TOP,w/2,TOP+32),accent,14,true,true,false);
        text_px(dc,"Manual codes",rect(w/2,TOP,w-12,TOP+32),accent,14,true,true,false);
    }
    let positions=card_positions(a,p,b,&list);
    if positions.is_empty(){
        let msg=if !list.is_empty(){"Resize to show games"}else if a.store==0 && store_filter::label(p)=="Filtered"{"No matches · Hover Filtered to edit"}else if a.tab==2{"No saved game keys in this view"}else if a.rx.is_some(){"Checking the stores…"}
            else if a.store==5 && !p.extra.loot_prime{"Enable Prime Gaming in settings"}else if p.extra.loot_prime && a.store==5 && a.gallery(){"No Prime offers to show"}else if !p.extra.loot_prime && SOURCES.iter().all(|name|!enabled(p,name)){"Enable a store in settings"}else if !p.extra.loot_prime && SOURCES.iter().enumerate().all(|(i,name)|!enabled(p,name)||a.failures[i]){"Stores unavailable — use refresh"}
            else if a.tab==4{"Nothing needs review"}else if a.tab==3{"No free DLC found"}else if a.tab==1{"No announced giveaways"}else{"No verified free games found"};
        let bottom=b-if a.gallery(){FOOT}else{38};
        let start=if a.tab==2{TOP+27}else if a.tab==4{TOP+34}else{TOP};
        if bottom>start+20{text_px(dc,msg,rect(12,start,w-12,(start+45).min(bottom)),fg,15,true,true,false);}
    }
    for(i,r,full)in positions{
        let o=&list[i];
        if a.gallery(){gallery_card(dc,&c,a,p,&list,i,r,full);continue}
        let (button,label)={
            let y=r.top;
            let height=r.bottom-r.top;
            if a.tab!=2 || i!=a.offset{c.pane(rect(r.left,y,r.right,y+1),0,0,rule);}
            let iw=if w<310{55}else if narrow{(w-225).min(110)}else{(w-245).min(139)};
            let cover=rect(11,y+9,11+iw,r.bottom-9);
            artwork(dc,a,o,cover,0x293654,false);
            cover_badge(&c,o,cover);
            let x=cover.right+if narrow{9}else{11};
            let bw=if a.tab==2{if narrow{69}else{80}}else if narrow{56}else{69};
            let right=r.right-bw-5;
            let by=y+(height-32)/2;
            let ty=if a.tab==2 && !narrow{10}else{4};
            text_px(dc,&o.title,rect(x,y+ty,r.right,y+ty+24),fg,if narrow{14}else{16},true,false,false);
            brand(dc,&c,o,x,y+if narrow{31}else{35},right,muted);
            let label=if a.tab==2{
                let claim=history.iter().find(|c|loot::same(&c.offer,o));
                let date=claim.and_then(|c|c.recorded_at.get(..10)).unwrap_or("");
                let state=loot::cents(&o.worth).map(loot::dollars).unwrap_or_else(||"Unpriced".into());
                text_px(dc,&format!("{date} · {state}"),rect(x,r.bottom-30,r.right,r.bottom-6),muted,13,false,false,false);
                "View key"
            }else{
                if a.tab==4{
                    let key=history.iter().any(|c|a.pending_key(c) && loot::same(o,&c.offer));
                    let retry=a.failed.contains(&o.id);
                    let text=if key{"Key awaiting redemption"}else if o.review{"Check eligibility or link account"}else if retry{"Claim not confirmed"}else{"Sign in to continue"};
                    text_px(dc,text,rect(x,r.bottom-30,r.right,r.bottom-6),muted,12,false,false,false);
                    if key{"Codes"}else if retry{"Retry"}else{"Review"}
                }else{
                c.icon("clock",x,r.bottom-26,15,fg);
                text_px(dc,&countdown(&o.starts,true),rect(x+19,r.bottom-31,r.right,r.bottom-6),muted,13,false,false,false);
                "Details"}
            };
            (rect(r.right-bw,by,r.right,by+32),label)
        };
        if a.tab==2{
            let b=rect(button.left,button.top+2,button.right,button.bottom-2);
            c.pane(b,7,ink(accent,22),ink(accent,175));
            c.icon("key",b.left+5,b.top+7,14,accent);
            text_px(dc,label,rect(b.left+18,b.top,b.right-3,b.bottom),accent,if narrow{11}else{13},true,true,false);
        }else{c.pane(button,10,ink(accent,31),ink(accent,130));text_px(dc,label,button,accent,if narrow{13}else{15},true,true,false);}
    }
    if a.gallery() && b>=TOP+FOOT{
        let r=rect(13,b-FOOT+4,w-13,b-42);
        let color=if !p.extra.loot_list_only && list.iter().all(|o|o.review){muted}else{accent};
        c.pane(r,11,ink(color,if list.is_empty(){8}else{30}),ink(color,if list.is_empty(){60}else{242}));
        let n=if w<320{13}else if narrow{15}else{17};
        c.icon("gift",w/2-(n*6+20),r.top+11,23,fg);
        text_px(dc,if p.extra.loot_list_only{"Refresh available games"}else if a.tab==3{"Claim all available DLC"}else{"Claim all available games"},rect(r.left+29,r.top,r.right,r.bottom),fg,n,true,true,false);
    }
    if b>TOP+34 && a.tab!=2{
        let mut checked=false;
        let msg=if a.rx.is_some(){format!("Checking stores…  {}",a.remaining)}
            else if a.failures.iter().any(|x|*x){let names=(0..SOURCES.len()).filter(|i|a.failures[*i] && enabled(p,SOURCES[*i])).map(|i|["Epic","Steam","GOG","Epic search","IndieGala"][i]).collect::<Vec<_>>().join(", ");format!("Unavailable: {names} · Refresh to retry")}
            else if p.extra.loot_prime && !a.prime_ok(){a.prime_message()}
            else if p.extra.loot_prime && a.store==5 && a.prime_status=="cards"{"Synced from Luna page".into()}
            else if SOURCES.iter().all(|name|!enabled(p,name)){if p.extra.loot_prime{"Checked Prime Gaming".into()}else{"Store checks paused".into()}}
            else if let Some(t)=a.feeds.iter().enumerate().filter(|(i,_)|enabled(p,SOURCES[*i])).map(|(_,f)|f.checked).filter(|t|*t>0).min(){
                checked=true;
                let m=unix_now().saturating_sub(t)/60;
                if m==0{"Checked just now".into()}else{format!("Checked {m} min ago")}
            }else{"Waiting for store checks".into()};
        let msg=if checked && a.gallery() && !list.is_empty(){
            checked=false;
            let via=list.iter().filter(|o|o.platform==PRIME && a.store!=0 && a.store!=5).count();
            let extra=if via>0{format!(" · {via} via Prime")}else{String::new()};
            let more=if a.max_offset(p,list.len())>0{" · Scroll for more"}else{""};
            format!("{} {}{}{}",list.len(),if list.len()==1{"offer"}else{"offers"},extra,more)
        }else{msg};
        if checked{c.icon("checked",w/2-74,b-29,17,fg);}
        text_px(dc,&msg,rect(if checked{34}else{12},b-39,w-12,b-3),muted,13,false,true,false);
    }
    if a.picker.open{store_filter::draw(dc,&c,p,a);}else{controls::preview(dc,&c,a,p,&list);}
}

fn start_helper(payload:Value)->bool {
    let Ok(exe)=std::env::current_exe()else{return false};
    let Some(folder)=exe.parent()else{return false};
    let helper=folder.join("RustyLoot").join("RustyLootClaim.exe");
    if !helper.is_file(){return false}
    let dir=directory().join("requests");
    if fs::create_dir_all(&dir).is_err(){return false}
    static SERIAL:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
    let file=dir.join(format!("{}-{}-{}.json",std::process::id(),unsafe{GetTickCount64()},SERIAL.fetch_add(1,std::sync::atomic::Ordering::Relaxed)));
    if fs::write(&file,payload.to_string()).is_err(){return false}
    if std::process::Command::new(helper).arg(&file).spawn().is_err(){let _=fs::remove_file(file);return false}
    true
}
fn launch_claim(h:HWND,games:Vec<Offer>,login:Option<&str>){
    let redeem=state(h,|s|s.p.extra.loot_redeem);
    if !start_helper(serde_json::json!({"games":games,"login":login,"redeem":redeem})){
        unsafe{alert(h,"Could not start the RustyLoot helper. Check the full Testing installation.")}
    }
}
unsafe fn automation(h:HWND){
    let mut menu=flyout::Menu::default();
    state(h,|s|{
        let e=&s.p.extra;
        menu.add(301,"Auto-claim new games",e.loot_automatic && !e.loot_list_only);
        menu.add(302,"Notify about new games",e.loot_notify);
        menu.add(303,"Redeem Prime codes",e.loot_redeem);
        menu.divider();
        menu.add(304,"Include Prime Gaming",e.loot_prime);
        for(i,name)in DESTINATIONS.iter().enumerate(){
            menu.add(310+i as i32,format!("Prime · {name}"),!e.loot_prime_skip.iter().any(|v|v==name));
        }
    });
    let choice=tools::popup(h,menu);
    if choice==301 && state(h,|s|!s.p.extra.loot_automatic || s.p.extra.loot_list_only) &&
        !tools::confirm(h,"Turn off list-only mode and try free permanent claims in your signed-in accounts on every check, including currently available games? Login, payment, consent and verification steps stay manual."){return}
    if choice==303 && state(h,|s|!s.p.extra.loot_redeem) &&
        !tools::confirm(h,"Try to redeem newly collected Prime keys on the matching signed-in store account? Confirm your account choices first. Unverified keys stay in Manual codes."){return}
    state(h,|s|{
        let e=&mut s.p.extra;
        match choice{
            301=>{e.loot_automatic=!e.loot_automatic || e.loot_list_only;e.loot_list_only=false;}
            302=>e.loot_notify=!e.loot_notify,
            303=>e.loot_redeem=!e.loot_redeem,
            304=>e.loot_prime=!e.loot_prime,
            310..=314=>{
                let name=DESTINATIONS[(choice-310)as usize];
                if e.loot_prime_skip.iter().any(|v|v==name){e.loot_prime_skip.retain(|v|v!=name);}
                else{e.loot_prime_skip.push(name.into());}
            },
            _=>return
        }
        s.widget.loot.reset_grid();
        s.widget.loot.refresh();
    });
    save();
}
unsafe fn skip_menu(h:HWND){
    let mut menu=flyout::Menu::default();
    let tags=state(h,|s|{
        let e=&s.p.extra;
        menu.add(401,"Skip Steam DLC",e.loot_skip_dlc);
        menu.add(402,"Skip disclosed AI content",e.loot_skip_ai);
        menu.add(403,"Skip mature content",e.loot_skip_mature);
        menu.add(404,"Excluded tags…",!e.loot_tags.is_empty());
        menu.divider();
        for n in [0,60,70,80,90]{
            menu.add(500+n,if n==0{"Any rating".into()}else{format!("At least {n}% positive")},e.loot_minimum==n as u8);
        }
        e.loot_tags.clone()
    });
    let pick=tools::popup(h,menu);
    let input=if pick==404{tools::input(h,"Steam tags separated by commas",&tags,&[])}else{None};
    state(h,|s|{
        let e=&mut s.p.extra;
        match pick{
            401=>e.loot_skip_dlc=!e.loot_skip_dlc,
            402=>e.loot_skip_ai=!e.loot_skip_ai,
            403=>e.loot_skip_mature=!e.loot_skip_mature,
            404=>if let Some(tags)=input{e.loot_tags=tags;},
            500..=590=>e.loot_minimum=(pick-500)as u8,
            _=>return
        }
        s.widget.loot.reset_grid();
        s.widget.loot.refresh();
    });
    save();
}
unsafe fn settings(h:HWND){
    let mut menu=flyout::Menu::default();
    let only=state(h,|s|s.p.extra.loot_list_only);
    menu.add(114,"Savings and claims…",false);
    menu.add(115,"Account status…",false);
    menu.add(116,"SteamGridDB covers and logos",state(h,|s|s.p.extra.loot_grid_art));
    menu.add(117,"Reset card size",false);
    menu.divider();
    menu.add(113,"Automation and Prime…",false);
    menu.add(106,"List only, don’t claim",only);
    menu.add(107,"Stores to check…",false);
    menu.add(108,"Check frequency…",false);
    menu.add(109,"Skip Steam games…",false);
    menu.divider();
    menu.add(110,"Manual codes…",false);
    menu.add(111,"Sign in / sync Prime Gaming…",false);
    menu.divider();
    menu.add(112,"Sign in / manage IndieGala",false);
    menu.add(101,"Sign in / manage Epic Games",false);
    menu.add(102,"Sign in / manage Steam",false);
    menu.add(103,"Sign in / manage GOG",false);
    menu.divider();menu.add(104,"Refresh giveaways",false);
    menu.add(118,"Full claim history…",false);
    menu.add(105,"About claim history",false);
    match tools::popup(h,menu){
        109=>skip_menu(h),
        118=>controls::open_overview(h,"History",None),
        114=>dashboard(h,false),
        115=>dashboard(h,true),
        116=>{
            if !state(h,|s|s.p.extra.loot_grid_art){
                if grid_key().is_none(){alert(h,"Save a SteamGridDB API key in the RustyFences icon picker first.");return}
                if !tools::confirm(h,"Look up missing or small covers and featured logos using your saved SteamGridDB key? This sends game names or Steam app IDs to SteamGridDB."){return}
            }
            state(h,|s|{
                s.p.extra.loot_grid_art=!s.p.extra.loot_grid_art;
                let a=&mut s.widget.loot;a.art=Covers::default();
                CLOSED_COVERS.with(|cache|cache.borrow_mut().clear());a.view=None;
            });save();
        }
        117=>{state(h,|s|{s.p.extra.loot_card_width=0;s.widget.loot.reset_grid();});save();}

        choice @ 106..=108=>{
            let mut sub=flyout::Menu::default();
            if choice==107{
                state(h,|s|for (i,name) in STORES.iter().enumerate().skip(1){
                    sub.add(200+i as i32,*name,enabled(&s.p,name));
                });
            }else if choice==108{
                let (current,d)=state(h,|s|(s.p.extra.loot_interval,s.p.extra.loot_daily_minute));
                for (i,label) in ["Every 30 minutes","Hourly","Every 6 hours","Every 12 hours","Every 24 hours"].iter().enumerate(){
                    sub.add(220+i as i32,*label,current==i as u8);
                }
                sub.add(225,format!("Daily at {:02}:{:02}…",d/60,d%60),current==5);
            }
            let pick=if choice==107 || choice==108 { tools::popup(h,sub) }else{choice};
            let daily=if pick==225{
                let d=state(h,|s|s.p.extra.loot_daily_minute);
                let Some(input)=tools::input(h,"Daily check · local time (HH:MM)",&format!("{:02}:{:02}",d/60,d%60),&[])else{return};
                let parsed=input.trim().split_once(':').and_then(|(h,m)|Some((h.parse::<u16>().ok()?,m.parse::<u16>().ok()?)));
                match parsed{Some((hh,mm)) if hh<24 && mm<60=>Some(hh*60+mm),_=>{alert(h,"Use a 24-hour time such as 18:00.");return}}
            }else{None};
            state(h,|s|{
                let e=&mut s.p.extra;
                match pick {
                    106=>{e.loot_list_only=!only;if !only{e.loot_automatic=false;}},
                    205=>e.loot_prime=!e.loot_prime,
                    225=>if let Some(minute)=daily{e.loot_daily_minute=minute;e.loot_interval=5;}else{return},
                    201..=204=>{
                        let name=STORES[(pick-200)as usize];
                        if e.loot_disabled.iter().any(|v|v==name){e.loot_disabled.retain(|v|v!=name);}
                        else{e.loot_disabled.push(name.into());}
                        s.widget.loot.store=0;
                    },
                    220..=224=>e.loot_interval=(pick-220)as u8,
                    _=>return
                }
                s.widget.loot.reset_grid();
                s.widget.loot.view=None;
                if pick>=200{s.widget.loot.refresh();}
            });
            save();
        },
        110=>launch_claim(h,vec![],Some("Codes")),
        113=>automation(h),
        111=>{
            state(h,|s|{s.p.extra.loot_prime=true;s.widget.loot.next_history=0;});
            save();launch_claim(h,vec![],Some(PRIME));
        },
        112=>launch_claim(h,vec![],Some("IndieGala")),
        101=>launch_claim(h,vec![],Some("Epic")),
        102=>launch_claim(h,vec![],Some("Steam")),
        103=>launch_claim(h,vec![],Some("GOG")),
        104=>state(h,|s|s.widget.loot.refresh()),
        105=>alert(h,"RustyLoot uses a separate Microsoft Edge WebView2 browser profile. Sign into each store there once. No browser extension or password storage by RustyFences.\n\nVerified claims require a storefront ownership signal. If a store requires manual checkout or login, finish in the claim window and record your claim; manually recorded claims are labelled Recorded."),
        _=>()
    }
}
pub unsafe fn click(h:HWND,x:i32,y:i32){
    if controls::begin(h,x,y){return}
    let before=state(h,|s|s.widget.view(s.scroll));
    enum Action{None,Settings,Summary,Accounts,Codes,Key(Option<Offer>),Games(Vec<Offer>),Details(String)}
    let action=state(h,|s|{
        let w=s.p.w;let b=s.roll.height;
        let custom=custom_header(s,b);
        if y>=(if custom{34}else{HEADER}) && y<TAB_TOP && (custom || x<w-86){return Action::Summary}
        let a=&mut s.widget.loot;
        if y<TAB_TOP{
            if x>=w-47{return Action::Settings}
            if x>=w-86{a.refresh();}
            return Action::None
        }
        if let Some(tab)=tab_at(w,x,y){
            if a.tab!=tab{a.tab=tab;a.reset_grid();a.store=0;}
            return Action::None
        }
        if y<TOP {
            if let Some(id)=filter_at(w,x,y){
                if id!=a.store{a.store=id;a.reset_grid();}
            }
            return Action::None
        }
        if a.tab==4 && y<TOP+32{return if x<w/2{Action::Accounts}else{Action::Codes}}
        if a.tab==2 && hit(rect(w-88,TOP,w-7,TOP+27),x,y){return Action::Key(None)}
        let list=a.list(&s.p);
        if a.gallery()&&b>=TOP+FOOT&&y>=b-FOOT+4&&y<b-42&&x>=13&&x<w-13{
            if s.p.extra.loot_list_only{a.refresh();return Action::None}
            let games:Vec<_>=list.into_iter().filter(Offer::collectable).collect();
            return if games.is_empty(){Action::None}else{Action::Games(games)};
        }
        for(i,r,full)in card_positions(a,&s.p,b,&list){
            if y>=r.top&&y<r.bottom&&x>=r.left&&x<r.right{
                if full && list.len()>1{
                    if let Some(index)=arrows(r).iter().position(|&button|hit(button,x,y)){
                        if a.shift(&list,if index==0{-1}else{1}){SetTimer(h,SLIDE_TIMER,32,None);}
                        return Action::None
                    }
                    if a.slide.is_some(){return Action::None}
                }
                if a.gallery() && !hit(gallery_button(r,full),x,y){return Action::None}
                let offer=&list[i];
                if a.tab==2 || (a.tab==4 && a.history(&s.p).iter().any(|c|a.pending_key(c) && loot::same(&c.offer,offer))){
                    return Action::Key(Some(offer.clone()))
                }
                if !loot::safe_url(&offer.url){return Action::None}
                if a.tab==4{
                    if !hit(rect(r.right-if w<365{56}else{69},r.top+(r.bottom-r.top-32)/2,r.right,r.top+(r.bottom-r.top-32)/2+32),x,y){return Action::None}
                }
                return if (a.gallery() || a.tab==4) && !s.p.extra.loot_list_only{Action::Games(vec![offer.clone()])}else{Action::Details(offer.url.clone())}
            }
        }
        Action::None
    });
    if state(h,|s|s.widget.view(s.scroll)!=before){persist(&[],false);}
    match action{
        Action::None=>(),
        Action::Summary=>dashboard(h,false),
        Action::Accounts=>dashboard(h,true),
        Action::Codes=>launch_claim(h,vec![],Some("Codes")),
        Action::Settings=>settings(h),
        Action::Key(offer)=>controls::open_overview(h,"Keys",offer.as_ref()),
        Action::Games(games)=>launch_claim(h,games,None),
        Action::Details(url)=>{let _=ShellExecuteW(h,wide("open").as_ptr(),wide(url).as_ptr(),null(),null(),SW_SHOWNORMAL);}
    }
    InvalidateRect(h,null(),0);
}

#[test]
#[ignore = "live storefront request; run explicitly, not in offline unit tests"]
fn live_store_sources(){
    for i in 0..SOURCES.len(){
        let result=fetch_store(i);
        eprintln!("RustyLoot {}: {}",["Epic","Steam","GOG","Epic search","IndieGala"][i],match result{Some(g)=>format!("{} qualifying offers: {:?}",g.len(),g.iter().map(|o|(&o.title,&o.worth)).collect::<Vec<_>>()),None=>"feed unavailable".into()});
    }
}

#[test]
fn duplicate_and_filtered_history(){
    let mut a=Loot::default();let p=Panel::default();
    let game=Offer{id:"epic:a".into(),title:"A".into(),platform:"Epic".into(),..Default::default()};
    let mut priced=game.clone();priced.worth=loot::dollars(1999);
    a.feeds[0]=Feed{checked:unix_now(),games:vec![game.clone()]};
    a.feeds[3]=Feed{checked:unix_now(),games:vec![priced.clone()]};
    assert_eq!(a.offers(&p,false),vec![priced.clone()]);
    a.history.push(Claim{offer:game,recorded_at:"2026-12-20".into(),confirmed:true,code_saved:false,already_owned:false});
    assert!(a.list(&p).is_empty());
    a.tab=2;a.store=2;assert!(a.list(&p).is_empty());
    a.store=1;assert!(a.list(&p).is_empty());assert_eq!(a.history(&p)[0].offer,priced);
    a.cleared.push(("epic:a".into(),"2026-12-20".into()));
    assert!(a.list(&p).is_empty());a.tab=0;assert_eq!(a.list(&p).len(),1);
}


#[test]
fn fence_themes_keep_layout_and_prioritize_visible_covers(){
    let mut p=Panel::default();
    p.extra.kind=loot::KIND;p.w=410;p.h=802;
    let mut a=Loot::default();
    let list:Vec<_>=(0..100).map(|i|Offer{
        image:format!("https://cdn.steamstatic.com/{i}.jpg"),..Default::default()
    }).collect();
    let warm=a.cover_plan(&p,&list);
    assert_eq!(warm.len(),WARM);
    let small=a.cover_plan(&p,&list[..17]);
    assert_eq!(small.len(),17);
    a.offset=4;
    assert!(a.cover_plan(&p,&list[..17]).iter().all(|u|small.contains(u)));
    a.offset=0;
    let initial=a.visible_art(&p,&list);
    assert_eq!(initial.len(),6);
    assert!(initial[0].1 && !initial[1].1 && !initial[2].1);
    for theme in 0..3{
        p.theme=theme;
        assert_eq!(a.visible_art(&p,&list),initial);
    }
    a.offset=4;
    assert!(a.visible_art(&p,&list).iter().all(|k|k.1 || !initial.contains(k)));
    a.offset=0;
    for (w,b) in [(335,657),(255,400),(410,802),(420,4000)]{
        p.w=w;p.h=b;
        let rows=card_positions(&a,&p,b,&list);
        if w==335{assert_eq!(rows.len(),3);}
        assert!(rows.iter().all(|(_,r,_)|r.top>=TOP && r.bottom<=b-FOOT));
        assert!(rows.windows(2).all(|pair|pair[0].1.bottom<=pair[1].1.top || pair[0].1.right<=pair[1].1.left));
        assert_eq!(rows.len()+usize::from(rows.first().is_some_and(|x|x.2)),a.visible_art(&p,&list).len());
    }
}
#[test]
fn loot_icons_have_visible_pixels(){
    for key in ["gift","refresh","gear","clock","check","checked","down","Steam","Epic","GOG","IndieGala"] {
        assert!(glyph(key,0xffffff,22).iter().any(|px|*px!=0),"{key}");
    }
}

#[test]
fn store_settings_and_legacy_style(){
    let mut p=Panel::default();
    p.extra.kind=loot::KIND;
    p.opt.snapshot=Some(style::Colors{bg:0x10141d,bar:0x10141d,fg:0xf4f6fb,accent:0x77e3ab,..Default::default()});
    p.transparency=0;p.body_transparency=Some(0);p.opt.follow_alpha=false;p.opt.source=0;p.panel.glass=false;
    let mut normal=Panel::default();
    normal.transparency=44;normal.theme=3;
    let mut panels=[normal,p];
    inherit_legacy(&mut panels);
    let p=&mut panels[1];
    assert_eq!(p.transparency,44);assert_eq!(p.theme,3);
    let mut a=Loot::default();
    a.feeds[1]=Feed{checked:unix_now(),games:vec![Offer{id:"steam:1".into(),title:"DLC · One".into(),platform:"Steam".into(),..Default::default()}]};
    assert!(a.list(p).is_empty());a.tab=3;assert_eq!(a.list(p).len(),1);
    p.extra.loot_skip_dlc=true;assert!(a.list(p).is_empty());
    p.extra.loot_skip_dlc=false;p.extra.loot_disabled.push("Steam".into());assert!(a.list(p).is_empty());
    p.extra.loot_interval=4;assert_eq!(interval(p),86400000);
}

#[test]
fn prime_cache_merges_aliases_before_display_and_claims(){
    let direct=Offer{id:"prime:catalog".into(),title:"Sample Game".into(),platform:PRIME.into(),
        url:"https://luna.amazon.com/claims/home".into(),membership:true,..Default::default()};
    let page=Offer{id:"prime:page".into(),title:"Sample  Game™".into(),
        url:"https://luna.amazon.com/claims/sample-aga/dp/ID".into(),
        image:"https://assets.twitchcdn.net/example.jpg".into(),..direct.clone()};
    let partner=Offer{id:"prime:partner".into(),url:"https://luna.amazon.com/claims/sample-epic/dp/OTHER".into(),..direct.clone()};
    assert!(loot::same(&direct,&page));
    assert!(!loot::same(&direct,&partner));
    for pair in [vec![direct.clone(),page.clone()],vec![page.clone(),direct.clone()]]{
        let games=reconcile_prime(pair);
        assert_eq!(games.len(),1);
        assert_eq!(games[0].image,page.image);
    }
    let games=reconcile_prime(vec![direct,page.clone(),partner]);
    assert_eq!(games.len(),2);
    assert_eq!(games[1].image,page.image);
}
#[test]
fn original_amazon_cover_keeps_signed_urls_intact(){
    let url="https://m.media-amazon.com/images/I/abc._SX256_.jpg";
    assert_eq!(original_cover(url).as_deref(),Some("https://m.media-amazon.com/images/I/abc.jpg"));
    assert_eq!(original_cover(&format!("{url}?signature=123")),None);
    assert_eq!(original_cover("https://cdn.steamstatic.com/images/foo._SX256_.jpg"),None);
}
#[test]
fn covers_survive_scroll_and_reopen(){
    let mut c=Covers::default();
    let (tx,rx)=mpsc::channel();
    c.rx=Some(rx);
    for i in 0..30{
        assert!(tx.send((i.to_string(),Some(Art{w:1,h:1,source:(1,1),file:PathBuf::new(),pixels:vec![0;4]}),String::new())).is_ok());
    }
    drop(tx);
    assert!(c.poll());
    assert_eq!(c.ready.len(),MAX_COVERS);
    c.request(vec!["12".into()],&[],vec![]);
    c.request(vec!["28".into()],&[],vec![]);
    assert!(c.rx.is_none() && c.find("12").is_some());
    drop(c);
    let mut reopened=Covers::default();
    reopened.request(vec!["12".into()],&[],vec![]);
    assert!(reopened.rx.is_none() && reopened.find("12").is_some());
}
#[test]
fn centered_covers_and_prime_filters(){
    assert_eq!(fit_art(256,144,576,330),(-5,0,587,330));
    assert_eq!(fit_art(640,360,500,224),(0,-28,500,281));
    assert_eq!(fit_art(640,320,100,80),(-30,0,160,80));
    assert_eq!(fit_art(180,90,500,224),(0,-13,500,250));
    assert_eq!(fit_art(600,900,500,225),(0,-262,500,750));
    let mut p=Panel::default();let mut a=Loot::default();
    a.prime=Feed{checked:unix_now(),games:vec![Offer{membership:true,platform:PRIME.into(),
        url:"https://luna.amazon.com/claims/test-gog/dp/123".into(),..Default::default()}]};
    assert!(a.list(&p).is_empty());
    p.extra.loot_prime=true;a.store=5;assert_eq!(a.list(&p).len(),1);
    p.extra.loot_prime_skip.push("GOG".into());assert!(a.list(&p).is_empty());
}

#[test]
fn store_buttons_share_draw_and_click_bounds(){
    for w in [255,335,410,606]{
        for (i,id) in FILTERS.into_iter().enumerate(){
            let r=filter_rect(w,i);
            assert_eq!(filter_at(w,r.left,r.top),Some(id));
            assert_eq!(filter_at(w,r.right-1,r.bottom-1),Some(id));
        }
        assert_eq!(filter_at(w,22,FILTER_END),None);
        assert_eq!(filter_at(w,22,FILTER_TOP-1),None);
    }
}
#[test]
fn store_rotation_is_balanced_and_grid_stays_fixed(){
    let mut p=Panel::default();p.w=606;p.h=947;
    let mut a=Loot::default();
    let items:Vec<_>=["Epic","Epic","Steam","GOG",PRIME,"IndieGala","IndieGala","IndieGala","IndieGala"]
        .iter().map(|name|Offer{platform:name.to_string(),..Default::default()}).collect();
    assert_eq!((0..10).map(|i|featured(&items,i)).collect::<Vec<_>>(),vec![0,2,3,4,5,1,2,3,4,6]);
    for turn in 0..10{
        a.turn=turn;
        let mut visited=std::collections::HashSet::new();
        for row in 0..=a.max_offset(&p,items.len()){
            a.offset=row;
            let cells=card_positions(&a,&p,p.h,&items);
            assert!(cells[0].2 && cells.len()>=3);
            assert_eq!(cells[1].1.top,cells[2].1.top);
            for (n,(i,_,_)) in cells.iter().skip(1).enumerate(){
                assert_eq!(*i,row*2+n);visited.insert(*i);
            }
        }
        assert_eq!(visited.len(),items.len());
    }
    a.last_turn=100;
    assert!(!a.rotate(&p,true,8200));assert_eq!(a.last_turn,8200);
}

#[test]
fn dlc_and_review_are_independent_of_claim_all(){
    let mut a=Loot::default();
    let mut p=Panel::default();
    let make=|id:&str,dlc:bool,review:bool|Offer{id:id.into(),platform:"Steam".into(),title:"Same".into(),dlc,review,..Default::default()};
    a.feeds[1]=Feed{checked:unix_now(),games:vec![make("steam:1",false,false),make("steam:2",true,false),make("steam:3",false,true)]};
    assert_eq!(a.list(&p).into_iter().filter(Offer::collectable).count(),1);
    a.tab=3;assert_eq!(a.list(&p)[0].id,"steam:2");
    a.tab=4;assert_eq!(a.list(&p)[0].id,"steam:3");
    a.failed.push("steam:1".into());assert_eq!(a.list(&p).len(),2);
    a.tab=3;p.w=660;p.h=840;
    for size in [112,154,244,360]{
        p.extra.loot_card_width=size;
        let offers=vec![Offer::default();60];let mut seen=std::collections::HashSet::new();
        for step in 0..=a.max_offset(&p,offers.len()){
            a.offset=step;
            for(i,r,hero)in card_positions(&a,&p,p.h,&offers){
                assert!(r.left>=13 && r.right<=p.w-13 && r.bottom<=p.h-FOOT);
                if !hero{seen.insert(i);}
            }
        }
        assert_eq!(seen.len(),offers.len());
    }
}

#[test]
fn claimed_keys_keep_only_matching_receipts_and_preserve_store_art(){
    let p=Panel::default();
    let mut a=Loot::default();
    let receipt=|id:&str,slug:&str|Claim{
        offer:Offer{id:id.into(),title:"WarBreeds".into(),platform:PRIME.into(),membership:true,
            url:format!("https://luna.amazon.com/claims/{slug}/dp/TEST"),
            image:"https://cdn.steamstatic.com/game.jpg".into(),..Default::default()},
        code_saved:true,..Default::default()
    };
    let gog=receipt("prime:g","warbreeds-gog");
    let mut epic=receipt("prime:e","warbreeds-epic");
    epic.code_saved=false;epic.already_owned=true;
    a.history=vec![epic.clone(),gog.clone()];
    a.tab=2;
    assert_eq!(a.list(&p),vec![gog.offer.clone()]);
    a.pending_keys=Some(vec![serde_json::json!({"store":"GOG","title":"WarBreeds"})]);
    for filter in [0,3,5]{a.store=filter;assert_eq!(a.list(&p),vec![gog.offer.clone()]);}
    a.store=1;assert!(a.list(&p).is_empty());
    a.store=0;
    a.pending_keys=Some(vec![serde_json::json!({"store":"GOG","title":"WarBreeds","offerId":"prime:other"})]);
    assert!(a.list(&p).is_empty());
    a.pending_keys=Some(vec![serde_json::json!({"store":"GOG","title":"WarBreeds","offerId":"prime:g","redeemed":true})]);
    a.history[1].confirmed=true;
    a.history[1].code_saved=false;
    assert_eq!(a.list(&p),vec![gog.offer.clone()]);
    a.tab=4;assert!(a.list(&p).is_empty());
    a.pending_keys=Some(vec![]);a.tab=2;
    assert!(a.list(&p).is_empty());assert_eq!(a.history(&p).len(),2);
}

#[test]
fn redemption_icons_are_distinct_and_badges_stay_inside_artwork(){
    let mut images=Vec::new();
    for (slug,expected) in [("game-epic","Epic"),("game-gog","GOG"),("game-microsoft","Microsoft"),
        ("game-legacy","Legacy"),("game-aga","Amazon"),("game-other","Prime")]{
        let o=Offer{platform:PRIME.into(),membership:true,url:format!("https://luna.amazon.com/claims/{slug}/dp/1"),..Default::default()};
        assert_eq!(store_icon(redemption(&o)),expected);
        let mut pixels=vec![0u32;139*78];
        let c=Canvas{w:139,h:78,bits:pixels.as_mut_ptr()};
        unsafe{cover_badge(&c,&o,rect(0,0,139,78));}
        assert!(pixels.iter().enumerate().filter(|(_,v)|**v!=0).all(|(i,_)|{
            (113..135).contains(&(i%139)) && (52..74).contains(&(i/139))
        }));
        assert!(pixels.iter().any(|v|*v!=0));
        assert!(!images.contains(&pixels));images.push(pixels);
    }
    for name in ["Epic","GOG","Steam","IndieGala"]{
        let o=Offer{platform:name.into(),..Default::default()};
        assert_eq!(store_icon(redemption(&o)),name);
    }
}

#[test]
fn tabs_and_store_icons_render_at_widget_sizes(){
    let mut shapes=Vec::new();
    for key in TAB_ICONS.into_iter().chain(FILTERS.into_iter().map(|i|store_icon(STORES[i]))){
        let img=glyph(key,0xffffff,20);
        assert_eq!(img.len(),400,"{key}");
        assert!(img.iter().any(|v|*v!=0),"{key}");
        assert!(!shapes.contains(&img),"{key}");
        shapes.push(img);
    }
    for w in [255,335,410,469,606]{
        for i in 0..5{
            let r=tab_rect(w,i);
            assert_eq!(tab_at(w,r.left,r.top),Some(i));
            assert_eq!(tab_at(w,r.right-1,r.bottom-1),Some(i));
            assert_eq!(tab_at(w,r.left,FILTER_TOP),None);
        }
    }
}

#[test]
fn epic_tab_matches_direct_and_partner_badges_after_claim(){
    let mut a=Loot::default();
    let mut p=Panel::default();
    p.extra.loot_prime=true;
    let direct=Offer{platform:"Epic".into(),title:"Direct".into(),id:"epic:1".into(),..Default::default()};
    let partner=Offer{platform:PRIME.into(),membership:true,title:"Partner".into(),id:"prime:e".into(),
        url:"https://luna.amazon.com/claims/partner-epic-games/dp/1".into(),..Default::default()};
    let other=Offer{url:"https://luna.amazon.com/claims/other-gog/dp/2".into(),id:"prime:g".into(),..partner.clone()};
    for i in [0,3]{a.feeds[i]=Feed{checked:unix_now(),games:vec![direct.clone()]};}
    a.prime=Feed{checked:unix_now(),games:vec![partner.clone(),other]};
    for count in [2,1]{
        a.store=0;
        let badged=a.list(&p).into_iter().filter(|o|redemption(o)=="Epic").collect::<Vec<_>>();
        a.store=1;
        assert_eq!(badged.len(),count);
        assert_eq!(a.list(&p),badged);
        if count==2{a.history.push(Claim{offer:direct.clone(),confirmed:true,..Default::default()});}
    }
    assert_eq!(a.list(&p),vec![partner]);
    p.extra.loot_prime_skip.push("Epic".into());
    assert!(a.list(&p).is_empty());
}
#[test]
fn brand_colors_survive_theme_selection_and_small_badges(){
    let launchers=super::desktop::games::APPS.iter().map(|a|super::brands::key(a.0));
    let stores=["Steam","Epic","GOG",PRIME,"IndieGala","Microsoft","Legacy Games","Amazon Games"];
    for key in launchers.chain(stores.into_iter().map(store_icon)) {
        for size in [12,14,18,20] {
            let dark=glyph(key,0xffffff,size);
            assert_eq!(dark,glyph(key,0x17181b,size),"{key} on light background");
            assert_eq!(dark,glyph(key,0xa3fbd1,size),"{key} on selected tab");
            let mut colored=0;
            for px in dark {
                let (a,r,g,b)=(px>>24,(px>>16)&255,(px>>8)&255,px&255);
                let brightest=r.max(g).max(b);
                assert!(brightest<=a,"{key} alpha");
                if a>=80 && brightest-r.min(g).min(b)>20 {colored+=1;}
            }
            assert!(colored>=3,"{key} at {size}px");
        }
    }
    for key in ["all","gear","games","gift","steam-menu","eye","eye-off"] {
        assert_ne!(glyph(key,0xffffff,20),glyph(key,0x17181b,20),"{key}");
    }
}
#[test]
fn every_builtin_launcher_draws_a_distinct_tab_and_badge(){
    for size in [14,20,22] {
        let mut seen=std::collections::HashSet::new();
        for &(name,_,_) in super::desktop::games::APPS {
            let key=super::brands::key(name);
            assert_ne!(key,"games","{name}");
            let image=glyph(key,0xffffff,size);
            assert_eq!(image.len(),(size*size) as usize,"{name}");
            assert!(image.iter().any(|px|px>>24>64),"{name}");
            assert!(seen.insert(image),"repeated icon for {name}");
        }
    }
}
#[test]
fn epic_shows_both_active_games_before_claiming_either(){
    let mut a=Loot::default();
    let mut p=Panel::default();
    let game=|name:&str| Offer{platform:"Epic".into(),id:format!("epic:{name}"),title:name.into(),..Default::default()};
    let first=game("Alpha");
    let second=game("Bravo");
    let steam=Offer{platform:"Steam".into(),id:"steam:1".into(),..first.clone()};
    a.feeds[0]=Feed{checked:unix_now(),games:vec![first.clone()]};
    a.feeds[1]=Feed{checked:unix_now(),games:vec![steam.clone()]};
    a.feeds[3]=Feed{checked:unix_now(),games:vec![first.clone(),second.clone()]};
    assert_eq!(a.list(&p),vec![first.clone(),second.clone(),steam]);
    a.store=1;
    let list=a.list(&p);
    assert_eq!(list,vec![first.clone(),second.clone()]);
    a.offset=7;
    for w in [255,320,472]{
        p.w=w;
        for h in [354,400,520,545,802]{
            p.h=h;
            for size in [0,112,290,360] {
                p.extra.loot_card_width=size;
                let cells=card_positions(&a,&p,h,&list);
                assert_eq!(cells.len(),2,"{w} x {h} / {size}");
                assert_ne!(cells[0].0,cells[1].0);
                for (i,r,full) in cells.iter().copied(){
                    let btn=gallery_button(r,full);
                    assert!(btn.left>=r.left && btn.right<=r.right && btn.top>=r.top && btn.bottom<=h-FOOT);
                    let x=(btn.left+btn.right)/2;
                    let y=(btn.top+btn.bottom)/2;
                    assert_eq!(cells.iter().filter(|c|hit(c.1,x,y)).map(|c|c.0).collect::<Vec<_>>(),vec![i]);
                }
                assert_eq!(a.max_offset(&p,2),0);
            }
        }
    }
    a.history.push(Claim{offer:first,confirmed:true,..Default::default()});
    assert_eq!(a.list(&p),vec![second]);
}
#[test]
fn two_offers_have_two_distinct_click_targets_on_a_narrow_fence(){
    let mut p=Panel::default();p.w=320;p.h=545;p.extra.loot_card_width=290;
    let mut a=Loot::default();
    for turn in 0..2{
        a.turn=turn;
        let cells=card_positions(&a,&p,p.h,&[Offer::default(),Offer::default()]);
        assert_eq!(cells.len(),2);
        assert_ne!(cells[0].0,cells[1].0);
        assert_eq!(a.max_offset(&p,2),0);
    }
}
#[test]
fn inactive_gallery_releases_large_art_but_keeps_warm_thumbnails(){
    let mut a=Loot::default();
    let art=||Art{w:1,h:1,source:(1,1),file:PathBuf::new(),pixels:vec![0;4]};
    a.art.ready.push_back(("cover".into(),art()));
    a.art.large.push_back(("cover".into(),art()));
    a.art.skipped.push("cover".into());
    a.pause();
    assert!(a.art.large.is_empty() && a.art.skipped.is_empty());
    assert!(a.art.find("cover").is_some());
}
