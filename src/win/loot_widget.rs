use super::*;
use crate::loot::{self, Claim, Offer, Snapshot};
use serde_json::Value;
use std::{sync::mpsc::{self, Receiver, TryRecvError}, time::{SystemTime, UNIX_EPOCH}};

const POLL: u64 = 30 * 60 * 1000;
const RETRY: u64 = 5 * 60 * 1000;
const ROW: i32 = 96;
const TOP: i32 = HEADER + 116;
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
    if host=="store.epicgames.com"{games.retain(|o|v["data"]["Catalog"]["searchStore"]["elements"].as_array().unwrap().iter().any(|g| matches!(g["offerType"].as_str(),Some("BASE_GAME"|"BUNDLE")) && g["price"]["totalPrice"]["originalPrice"].as_u64().unwrap_or(0)>0 && g["id"].as_str().is_some_and(|id|o.id==format!("epic:{id}"))));}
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
    epic_source("store.epicgames.com","/graphql?query=query%20%7B%20Catalog%20%7B%20searchStore%28country%3A%22US%22%2ConSale%3Atrue%2CpriceRange%3A%22%5B0%2C%200%5D%22%2Ccount%3A40%2Cstart%3A0%2CsortBy%3A%22currentPrice%22%2CsortDir%3A%22ASC%22%29%7B%20elements%20%7B%20id%20title%20offerType%20productSlug%20countriesBlacklist%20categories%20%7B%20path%20%7D%20catalogNs%20%7B%20mappings%28pageType%3A%22productHome%22%29%7BpageSlug%7D%20%7D%20offerMappings%20%7BpageSlug%7D%20keyImages%20%7Btype%20url%7D%20price%28country%3A%22US%22%29%7BtotalPrice%7BoriginalPrice%20discountPrice%20fmtPrice%7BoriginalPrice%7D%7D%20lineOffers%7BappliedRules%7BendDate%7D%7D%7D%20promotions%7BpromotionalOffers%7BpromotionalOffers%7BstartDate%20endDate%20discountSetting%7BdiscountPercentage%7D%7D%7D%7D%20%7D%20%7D%20%7D%20%7D")
}
#[derive(Clone)]
struct Art { w:u32,h:u32,pixels:Vec<u8> }
fn get_art(url:&str,hero:bool)->Option<Art>{
    use sha2::{Digest,Sha256};
    let (host,path)=loot::image_url(url)?;
    let dir=directory().join("covers");
    fs::create_dir_all(&dir).ok()?;
    let name=format!("{:x}",Sha256::digest(url.as_bytes()));
    let file=dir.join(name);
    if !file.exists(){
        let data=net::get(host,&format!("/{path}"),3*1024*1024,false).ok()?;
        // Only recognizable raster formats. Never write or execute a download as a program.
        if !(data.starts_with(b"\x89PNG\r\n\x1a\n")||data.starts_with(&[0xff,0xd8,0xff])||
            (data.starts_with(b"RIFF")&&data.get(8..12)==Some(b"WEBP"))){return None}
        fs::write(&file,data).ok()?;
        // Bound the disk cache. Do not remove the file we are decoding.
        if let Ok(entries)=fs::read_dir(&dir){
            let mut files:Vec<_>=entries.flatten().filter(|e| e.file_type().is_ok_and(|t|t.is_file())).collect();
            files.sort_by_key(|e|e.metadata().and_then(|m|m.modified()).ok());
            let remove=files.len().saturating_sub(128);
            for entry in files.into_iter().filter(|e|e.path()!=file).take(remove){let _=fs::remove_file(entry.path());}
        }
    }
    unsafe { decode_art(&file,hero) }
}
unsafe fn decode_art(file:&std::path::Path,hero:bool)->Option<Art>{
    use windows::{core::PCWSTR,Win32::{Graphics::Imaging::*,System::Com as com,Foundation::GENERIC_READ}};
    com::CoInitializeEx(None,com::COINIT_MULTITHREADED).ok().ok()?;
    let result=(||{
        let factory:IWICImagingFactory=com::CoCreateInstance(&CLSID_WICImagingFactory,None,com::CLSCTX_INPROC_SERVER).ok()?;
        let path=wide(file.as_os_str());
        let decoder=factory.CreateDecoderFromFilename(PCWSTR(path.as_ptr()),None,GENERIC_READ,WICDecodeMetadataCacheOnLoad).ok()?;
        let frame=decoder.GetFrame(0).ok()?;
        let (mut w,mut h)=(0,0);
        frame.GetSize(&mut w,&mut h).ok()?;
        if w==0||h==0||w>4096||h>4096{return None}
        // Resize before copying; small cover cache stays lightweight.
        let limit=if hero {640.0} else {224.0};
        let scale=(limit/w as f64).min(limit*9.0/16.0/h as f64).min(1.0);
        let (w,h)=((w as f64*scale).max(1.0) as u32,(h as f64*scale).max(1.0) as u32);
        let scaler=factory.CreateBitmapScaler().ok()?;
        scaler.Initialize(&frame,w,h,WICBitmapInterpolationModeFant).ok()?;
        let converter=WICConvertBitmapSource(&GUID_WICPixelFormat32bppBGRA,&scaler).ok()?;
        let mut pixels=vec![0;(w*h*4) as usize];
        converter.CopyPixels(null(),w*4,&mut pixels).ok()?;
        Some(Art{w,h,pixels})
    })();
    com::CoUninitialize();
    result
}
unsafe fn draw_art(dc:HDC,art:&Art,x:i32,y:i32,w:i32,h:i32){
    let mut info:BITMAPINFO=zeroed();
    info.bmiHeader.biSize=size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth=art.w as i32;
    info.bmiHeader.biHeight=-(art.h as i32);
    info.bmiHeader.biPlanes=1;info.bmiHeader.biBitCount=32;info.bmiHeader.biCompression=BI_RGB;
    // Scale to fill, cropping only the outer edges of portrait artwork.
    let sw=(art.h as i32*w/h).min(art.w as i32).max(1);
    let sh=(art.w as i32*h/w).min(art.h as i32).max(1);
    StretchDIBits(dc,x,y,w,h,(art.w as i32-sw)/2,(art.h as i32-sh)/2,sw,sh,
        art.pixels.as_ptr().cast(),&info,DIB_RGB_COLORS,SRCCOPY);
}

const STORES:[&str;4]=["All stores","Epic","Steam","GOG"];
#[derive(Clone,Default,serde::Serialize,serde::Deserialize)]
struct Feed {checked:u64, games:Vec<Offer>}
fn feed_file(i:usize)->PathBuf{directory().join(format!("feed-{i}.json"))}
fn fetch_store(i:usize)->Option<Vec<Offer>>{
    match i{
        0=>fetch_epic(),
        3=>epic_search(),
        1=>{
            let mut result=Vec::new();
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
                    if category==21 {offer.title=format!("DLC · {}",offer.title);}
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
#[derive(Default)]
pub struct Loot{
    feeds:[Feed;4],
    loaded:bool,
    rx:Option<Receiver<(usize,Option<Vec<Offer>>)>>,
    remaining:usize,
    failures:[bool;4],
    art_rx:Option<Receiver<((String,bool),Option<Art>)>>,
    art:HashMap<(String,bool),Option<Art>>,
    view:Option<(usize,usize,usize,i32,i32)>,
    pub(super) blur_failed:bool,
    stamps:Option<[Option<SystemTime>;4]>,
    minute:u64,
    next:u64,
    next_history:u64,
    history:Vec<Claim>,
    prices:HashMap<String,String>,
    cleared:Vec<(String,String)>,
    failed:Vec<String>,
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
    pub fn refresh(&mut self){self.next=0;self.art.retain(|_,v|v.is_some());self.next_history=0;self.stamps=None;self.view=None;}
    pub fn tick(&mut self,p:&Panel)->bool{
        let now=unsafe{GetTickCount64()};
        let minute=unix_now()/60;
        let mut changed=self.minute!=minute;
        self.minute=minute;
        if changed && self.feeds[0].games.iter().any(|o|timestamp(if o.upcoming{&o.starts}else{&o.ends}).is_some_and(|t|t<=unix_now()&&t>self.feeds[0].checked)) && self.next>now+RETRY {self.next=0;}
        if !self.loaded{
            self.loaded=true;
            self.prices=fs::read(directory().join("values.json")).ok().and_then(|v|serde_json::from_slice(&v).ok()).unwrap_or_default();
            for i in 0..4 {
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
            // The claim helper renames completed receipts into history atomically.
            let dir=directory();
            let stamps=["history","browser.json","cleared.json","failed.json"]
                .map(|name|fs::metadata(dir.join(name)).and_then(|m|m.modified()).ok());
            if self.stamps!=Some(stamps){
                self.stamps=Some(stamps);
                self.cleared=cleared_entries();
                self.failed=fs::read(dir.join("failed.json")).ok().and_then(|v|serde_json::from_slice(&v).ok()).unwrap_or_default();
                self.history=read_history();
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
            self.rx=None;self.next=now+if self.failures.iter().any(|v|*v){RETRY}else{POLL};changed=true;
        }
        if self.rx.is_none()&&now>=self.next{
            let(tx,rx)=mpsc::channel();self.remaining=0;
            for i in 0..4{
                let tx=tx.clone();
                if std::thread::Builder::new().name(format!("rustyloot-store-{i}")).spawn(move||{let _=tx.send((i,fetch_store(i)));}).is_ok(){self.remaining+=1;}
                else{self.failures[i]=true;}
            }
            self.rx=Some(rx);self.next=now+POLL;changed=true;
        }
        if let Some(rx)=&self.art_rx{
            match rx.try_recv(){
                Ok((url,art))=>{self.art.insert(url,art);self.art_rx=None;changed=true;}
                Err(TryRecvError::Disconnected)=>{self.art_rx=None;changed=true;}
                _=>()
            }
        }
        let view=(self.tab,self.store,self.offset,p.w,p.h);
        if changed || self.view!=Some(view) {
            let list=self.list(p);
            self.offset=self.offset.min(list.len().saturating_sub(1));
            self.view=Some((self.tab,self.store,self.offset,p.w,p.h));
            let wanted=self.visible_art(p,&list);
            self.art.retain(|k,_|wanted.contains(k));
            if self.art_rx.is_none(){
                if let Some(key)=wanted.into_iter().find(|k|!self.art.contains_key(k)){
                    let(tx,rx)=mpsc::channel();
                    self.art.insert(key.clone(),None);
                    if std::thread::Builder::new().name("rustyloot-cover".into()).spawn(move||{
                        let art=get_art(&key.0,key.1);let _=tx.send((key,art));
                    }).is_ok(){self.art_rx=Some(rx);}
                }
            }
        }
        changed
    }
    fn visible_art(&self,p:&Panel,list:&[Offer])->Vec<(String,bool)>{
        // One full cover at most. Even a 4000 px tall panel uses small thumbnails for the rest.
        card_positions(self,p,p.h,list).into_iter().take(48).filter_map(|(i,_,hero)|{
            let url=&list[i].image;
            loot::image_url(url).map(|_|(url.clone(),hero))
        }).collect()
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
        let mut ids=HashMap::<&str,usize>::new();
        let mut titles=HashMap::<(&str,String),usize>::new();
        let mut dedup:Vec<Claim>=Vec::new();
        for c in out {
            let key=(c.offer.platform.as_str(),loot::title_key(&c.offer.title));
            if let Some(&i)=ids.get(c.offer.id.as_str()).or_else(||titles.get(&key)){
                if c.confirmed && !dedup[i].confirmed{dedup[i]=c.clone();}
            }else{
                ids.insert(&c.offer.id,dedup.len());
                titles.insert(key,dedup.len());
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
    fn offers(&self,upcoming:bool)->Vec<Offer>{
        let mut out:Vec<Offer>=Vec::new();
        for f in &self.feeds{
            // Never offer an indefinite Steam listing after its cache is stale.
            if f.checked==0||unix_now().saturating_sub(f.checked)>3600{continue}
            for o in &f.games{
                let active=timestamp(&o.starts).map_or(true,|t|t<=unix_now());
                if timestamp(&o.ends).is_some_and(|t|t<=unix_now()){continue}
                if o.upcoming && active {continue} // refresh before presenting as available
                if o.upcoming!=upcoming||(!upcoming&&!active){continue}
                if let Some(existing)=out.iter_mut().find(|v|loot::same(*v,o)){
                    if loot::cents(&existing.worth).is_none() && loot::cents(&o.worth).is_some(){existing.worth=o.worth.clone();}
                }else{out.push(o.clone());}
            }
        }
        out.sort_by_key(|o|(o.platform!="Epic",if upcoming{o.starts.clone()}else if o.ends.is_empty(){"9999".into()}else{o.ends.clone()},o.title.clone()));out
    }
    fn list(&self,p:&Panel)->Vec<Offer>{
        self.filtered(&self.history(p))
    }
    fn filtered(&self,history:&[Claim])->Vec<Offer>{
        let mut items=if self.tab==2{history.iter().map(|c|c.offer.clone()).collect::<Vec<_>>()}else{
            let mut list=self.offers(self.tab==1);
            if self.tab==0{list.retain(|o|!history.iter().any(|c|loot::same(o,&c.offer)));}
            list
        };
        if self.store!=0{items.retain(|o|o.platform==STORES[self.store]);}items
    }
    pub fn scroll(&mut self,p:&Panel,delta:i32){self.offset=(self.offset as i32-delta).clamp(0,self.list(p).len().saturating_sub(1) as i32) as usize;}
}
unsafe fn text_px(dc:HDC,s:&str,mut r:RECT,color:u32,size:i32,bold:bool,center:bool,strike:bool){
    let f=CreateFontW(-size,0,0,0,if bold{600}else{400},0,0,strike as u32,1,0,0,4,0,wide("Segoe UI").as_ptr());
    let old=SelectObject(dc,f);SetBkMode(dc,TRANSPARENT as i32);SetTextColor(dc,rgb(color));
    let v=wide(s);DrawTextW(dc,v.as_ptr(),v.len() as i32-1,&mut r,DT_SINGLELINE|DT_VCENTER|DT_END_ELLIPSIS|DT_NOPREFIX|if center{DT_CENTER}else{0});
    SelectObject(dc,old);DeleteObject(f);
}
fn store(o:&Offer)->&str{if o.platform=="Epic"{"Epic Games"}else{&o.platform}}
pub(super) fn preset(p:&Panel)->bool {
    p.extra.kind==loot::KIND && p.extra.loot_theme<2
}
pub(super) fn colors(theme:u8,fallback:bool)->style::Colors {
    let (bg,t)=if theme==1 {(0x101725,8)} else {(0x172e50,if fallback {35}else{53})};
    style::Colors{bg,bar:bg,head:t,body:t,fg:0xf7faff,accent:0xa3fbd1}
}
pub(super) fn custom_header(s:&State,b:i32)->bool{
    s.p.extra.kind==loot::KIND && s.p.tab_count()==1 && s.p.panel.side==0 &&
        !s.up_now && s.edit.is_null() && b>=HEADER+28
}

thread_local! {
    static GLYPHS:RefCell<HashMap<(&'static str,u32,i32),Vec<u32>>> = RefCell::new(HashMap::new());
}
fn glyph(key:&str,col:u32,size:i32)->Vec<u32>{
    let shape=match key{
        "gift"=>r#"<rect x="2" y="8" width="20" height="4" rx="1"/><path d="M3.5 12v8q0 2 2 2h13q2 0 2-2v-8M12 8v14M12 8C11 1 5 1 5 5Q5 8 12 8C13 1 19 1 19 5Q19 8 12 8Z"/>"#,
        "refresh"=>r#"<path d="M21 4v6h-6M3 20v-6h6M4 9a8.6 8.6 0 0 1 14-3l3 4M20 15a8.6 8.6 0 0 1-14 3l-3-4"/>"#,
        "gear"=>r#"<path d="M9 4l1-2h4l1 2 2 1 2.5-.3 2 3.6L20 10v4l1.5 1.7-2 3.6L17 19l-2 1-1 2h-4l-1-2-2-1-2.5.3-2-3.6L4 14v-4L2.5 8.3l2-3.6L7 5Z"/><circle cx="12" cy="12" r="3.3"/>"#,
        "check"=>r#"<path d="M4 12l5 5L20 5"/>"#,
        "checked"=>r#"<circle cx="12" cy="12" r="10"/><path d="M7 12l3 3 7-7"/>"#,
        "down"=>r#"<path d="M5 9l7 7 7-7"/>"#,
        "clock"=>r#"<circle cx="12" cy="12" r="10"/><path d="M12 6v6l4 2"/>"#,
        "Steam"=>r##"<circle fill="currentColor" stroke="none" cx="12" cy="12" r="11.5"/><g stroke="#182337" stroke-width="2.2"><path d="M1 13l7 3M9 14l5-6 3 3-6 6"/><circle cx="16" cy="8" r="3.6"/><circle cx="8" cy="16" r="2.4"/></g>"##,
        "Epic"=>r#"<path stroke="none" fill="currentColor" d="M3 1h18q2 0 2 2v16l-11 4-11-4V3q0-2 2-2Z"/>"#,
        "GOG"=>r#"<rect fill="currentColor" stroke="none" x="0" y="3" width="24" height="18" rx="3"/>"#,
        _=>return vec![]
    };
    let xml=format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" color="#{col:06x}" fill="none" stroke="#{col:06x}" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round">{shape}</svg>"##);
    crate::svg::render(xml.as_bytes(),size as u32).map(|v|v.0).unwrap_or_default()
}
fn ink(col:u32,a:u32)->u32 {
    let ch=|n:u32| ((((col>>n)&255)*a+127)/255)<<n;
    a<<24|ch(16)|ch(8)|ch(0)
}
// The same top-down DIB as the current GDI pass. Flush queued GDI work before
// touching its pixels. Bounds use the actual bitmap during resize/roll animations.
struct Canvas {bits:*mut u32,w:i32,h:i32}
impl Canvas {
    unsafe fn icon(&self,key:&'static str,x:i32,y:i32,n:i32,col:u32){
        GdiFlush();
        GLYPHS.with(|cache|{
            let mut map=cache.borrow_mut();
            if map.len()>=40{map.clear();}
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
    unsafe fn pane(&self,r:RECT,rad:i32,body:u32,line:u32){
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
unsafe fn artwork(dc:HDC,a:&Loot,o:&Offer,r:RECT,bg:u32,hero:bool){
    let saved=SaveDC(dc);
    let region=CreateRoundRectRgn(r.left,r.top,r.right+1,r.bottom+1,17,17);
    ExtSelectClipRgn(dc,region,RGN_AND);DeleteObject(region);
    if hero{IntersectClipRect(dc,r.left,r.top,r.right,r.bottom);let region=CreateRectRgn(r.left,r.top+10,r.right,r.bottom);ExtSelectClipRgn(dc,region,RGN_OR);DeleteObject(region);}
    if let Some(Some(art))=a.art.get(&(o.image.clone(),hero)){
        SetStretchBltMode(dc,HALFTONE as _);SetBrushOrgEx(dc,0,0,nil());
        draw_art(dc,art,r.left,r.top,r.right-r.left,r.bottom-r.top);
    }else{fill(dc,r,bg);text_px(dc,store(o),r,0xf7faff,14,true,true,false);}
    RestoreDC(dc,saved);
}
fn card_positions(a:&Loot,p:&Panel,b:i32,list:&[Offer])->Vec<(usize,RECT,bool)>{
    let w=p.w;let mut y=TOP;let mut out=Vec::new();let foot=if a.tab==0{FOOT}else{38};
    let available=b-TOP-foot;
    let row=if w<365{82}else{ROW};
    let info=if w<365{132}else{150};
    let image=((w-26)*9/20).clamp(98,240);
    let room=available-2*row-info-10;
    let hero_height=if list.len()>=3 && room>=98{image.min(room)}else{image}+info+10;
    let start=a.offset.min(list.len().saturating_sub(1));
    let featured=a.tab==0&&start==0&&available>=hero_height&&w>=310;
    for i in start..list.len(){
        let full=featured&&i==0;
        let height=if full{hero_height}else{row};
        if y+height>b-foot{break}
        out.push((i,rect(12,y,w-12,y+height-if full{10}else{0}),full));y+=height;
    }
    out
}
unsafe fn brand(dc:HDC,c:&Canvas,o:&Offer,x:i32,y:i32,right:i32,fg:u32){
    let name=match o.platform.as_str(){"Epic"=>"Epic","GOG"=>"GOG",_=>"Steam"};
    c.icon(name,x,y,21,0xf7faff);
    if name!="Steam" {
        let label=if name=="Epic"{"EPIC"}else{"GOG"};
        text_px(dc,label,rect(x,y,x+21,y+20),0x121d31,8,true,true,false);
    }
    text_px(dc,store(o),rect(x+25,y-1,right,y+22),fg,13,false,false,false);
}
unsafe fn price(dc:HDC,o:&Offer,x:i32,y:i32,right:i32,fg:u32,muted:u32,size:i32){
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
    let mint=0xa3fbd1;let accent=if dark{mint}else{0x07553d};
    let edge=ink(fg,86);let rule=ink(fg,59);
    let narrow=w<365;
    let history=a.history(p);
    let list=a.filtered(&history);
    let available=a.offers(false).iter().filter(|o|!history.iter().any(|c|loot::same(o,&c.offer))).count();
    let labels=[format!("Available  {available}"),"Upcoming".into(),"History".into()];
    let custom=custom_header(s,b);
    if custom{
        c.icon("gift",18,18,33,accent);
        text_px(dc,&p.title,rect(61,8,w-86,42),fg,23,true,false,false);
        text_px(dc,"Your free game collection",rect(61,38,w-12,60),muted,14,false,false,false);
    }else{
        text_px(dc,"Your free game collection",rect(15,HEADER,w-86,HEADER+28),muted,13,false,false,false);
    }
    let iy=if custom{19}else{HEADER+3};
    c.icon("refresh",w-78,iy,22,fg);c.icon("gear",w-39,iy,22,fg);
    let tabs=rect(14,74,w-14,111);
    c.pane(tabs,11,ink(if dark{0x061121}else{0xffffff},62),edge);
    let step=(w-28)/3;
    for(i,t)in labels.iter().enumerate(){
        let l=14+i as i32*step;
        let r=rect(l,74,if i==2{w-14}else{l+step},111);
        if i==a.tab{c.pane(r,11,ink(accent,56),ink(accent,100));}
        else if i>0 && i-1!=a.tab {c.pane(rect(l,83,l+1,102),0,0,rule);}
        text_px(dc,t,r,fg,if w<320{12}else if narrow{14}else{16},i==a.tab,true,false);
    }
    text_px(dc,STORES[a.store],rect(22,114,92,157),fg,15,false,false,false);
    c.icon("down",if a.store==0{91}else{69},128,16,fg);
    if a.tab==0{
        c.icon("check",w-127,127,17,fg);
        text_px(dc,"Free to keep",rect(w-105,114,w-12,157),fg,15,false,false,false);
    }else{
        text_px(dc,if a.tab==2{"Clear history"}else{"Upcoming"},rect(w-121,114,w-12,157),if a.tab==2 && dark{0xffbaba}else{fg},14,true,true,false);
    }
    let positions=card_positions(a,p,b,&list);
    if positions.is_empty(){
        let msg=if !list.is_empty(){"Resize to show games"}else if a.tab==2{"No claims recorded yet"}else if a.rx.is_some(){"Checking the stores…"}
            else if a.failures.iter().all(|x|*x){"Stores unavailable — use refresh"}
            else if a.tab==1{"No announced giveaways"}else{"No verified free games found"};
        let bottom=b-if a.tab==0{FOOT}else{38};
        if bottom>TOP+20{text_px(dc,msg,rect(12,TOP,w-12,(TOP+45).min(bottom)),fg,15,true,true,false);}
    }
    for(i,r,full)in positions{
        let o=&list[i];
        let retry=a.tab==0 && a.failed.contains(&o.id);
        let (button,label)=if full{
            let info=if narrow{132}else{150};
            let y=r.bottom-info;
            c.pane(r,11,ink(if dark{0x10162c}else{0xffffff},if p.extra.loot_theme==1{151}else{71}),rule);
            artwork(dc,a,o,rect(r.left+1,r.top+1,r.right-1,y),0x293654,true);
            let x=r.left+17;
            text_px(dc,&o.title,rect(x,y+1,r.right-10,y+38),fg,if narrow{24}else{27},true,false,false);
            brand(dc,&c,o,x,y+39,r.right-10,muted);
            let t=y+if narrow{63}else{68};
            let mid=w/2;
            c.icon("clock",x,t+3,17,fg);
            text_px(dc,&countdown(&o.ends,false),rect(x+23,t,mid-3,t+24),fg,if narrow{13}else{15},false,false,false);
            c.pane(rect(mid,t+3,mid+1,t+21),0,0,edge);
            price(dc,o,mid+if narrow{14}else{30},t,r.right-6,fg,muted,if narrow{14}else{16});
            (rect(r.left+12,r.bottom-if narrow{44}else{52},r.right-12,r.bottom-10),if retry{"Unverified · Retry claim"}else{"Claim game"})
        }else{
            let y=r.top;
            let height=r.bottom-r.top;
            c.pane(rect(r.left+2,y,r.right-2,y+1),0,0,rule);
            let iw=if w<310{55}else if narrow{(w-225).min(110)}else{(w-245).min(137)};
            artwork(dc,a,o,rect(16,y+10,16+iw,r.bottom-9),0x293654,false);
            let x=16+iw+if narrow{10}else{15};
            let bw=if a.tab==2{if narrow{68}else{88}}else if narrow{56}else{69};
            let right=r.right-bw-5;
            let by=y+(height-32)/2;
            text_px(dc,&o.title,rect(x,y+4,r.right,y+31),fg,if narrow{15}else{18},true,false,false);
            brand(dc,&c,o,x,y+if narrow{31}else{35},right,muted);
            let label=if a.tab==2{
                let claim=history.iter().find(|c|loot::same(&c.offer,o));
                let date=claim.and_then(|c|c.recorded_at.get(..10)).unwrap_or("");
                let value=loot::cents(&o.worth).map(loot::dollars).unwrap_or_else(||"Unpriced".into());
                text_px(dc,&format!("{date} · {value}"),rect(x,r.bottom-30,r.right,r.bottom-6),muted,13,false,false,false);
                if claim.is_some_and(|c|c.confirmed){"Claimed"}else{"Recorded"}
            }else if a.tab==1{
                c.icon("clock",x,r.bottom-26,15,fg);
                text_px(dc,&countdown(&o.starts,true),rect(x+19,r.bottom-31,r.right,r.bottom-6),muted,13,false,false,false);
                "Details"
            }else{
                price(dc,o,x,r.bottom-31,r.right,fg,muted,if narrow{13}else{15});
                if retry{"Retry"}else{"Claim"}
            };
            (rect(r.right-bw,by,r.right,by+32),label)
        };
        let primary=a.tab==0;
        c.pane(button,10,if primary{ink(mint,255)}else{ink(accent,31)},if primary{ink(0xd1ffea,240)}else{ink(accent,130)});
        text_px(dc,label,button,if primary{0x081b18}else{accent},if full{17}else if narrow{13}else{15},true,true,false);
    }
    if a.tab==0 && b>=TOP+FOOT{
        let r=rect(13,b-FOOT+4,w-13,b-42);
        let color=if list.is_empty(){muted}else{accent};
        c.pane(r,11,ink(color,if list.is_empty(){8}else{30}),ink(color,if list.is_empty(){60}else{242}));
        let n=if w<320{13}else if narrow{15}else{17};
        c.icon("gift",w/2-(n*6+20),r.top+11,23,fg);
        text_px(dc,"Claim all available games",rect(r.left+29,r.top,r.right,r.bottom),fg,n,true,true,false);
    }
    if b>TOP+34{
        let mut checked=false;
        let msg=if a.tab==2{
            let prices:Vec<_>=list.iter().filter_map(|o|loot::cents(&o.worth)).collect();
            let total=loot::dollars(prices.iter().sum());
            if prices.len()==list.len(){format!("{} claims · Value {total}",list.len())}else{format!("{} claims · {total} known · {} unpriced",list.len(),list.len()-prices.len())}
        }else if a.rx.is_some(){format!("Checking stores…  {}",a.remaining)}
            else if a.failures.iter().any(|x|*x){let names=(0..4).filter(|i|a.failures[*i]).map(|i|["Epic","Steam","GOG","Epic search"][i]).collect::<Vec<_>>().join(", ");format!("Unavailable: {names} · Refresh to retry")}
            else if let Some(t)=a.feeds.iter().map(|f|f.checked).filter(|t|*t>0).min(){
                checked=true;
                let m=unix_now().saturating_sub(t)/60;
                if m==0{"Checked just now".into()}else{format!("Checked {m} min ago")}
            }else{"Waiting for store checks".into()};
        if checked{c.icon("checked",w/2-74,b-29,17,fg);}
        text_px(dc,&msg,rect(if checked{34}else{12},b-39,w-12,b-3),muted,13,false,true,false);
    }
    if p.panel.side==0 && !s.up_now{c.pane(rect(0,0,w,b),p.radius,0,ink(fg,113));}
}

fn launch_claim(h:HWND,games:Vec<Offer>,login:Option<&str>){
    let Ok(exe)=std::env::current_exe()else{return};
    let Some(folder)=exe.parent()else{return};
    let helper=folder.join("RustyLoot").join("RustyLootClaim.exe");
    if !helper.is_file(){unsafe{alert(h,"The integrated claim window is missing. Install the full Testing update.")};return}
    let dir=directory().join("requests");
    if fs::create_dir_all(&dir).is_err(){unsafe{alert(h,"Could not create the RustyLoot request.")};return}
    let unique=format!("{}-{}-{}.json",std::process::id(),unix_now(),unsafe{GetTickCount64()});
    let file=dir.join(unique);
    let payload=serde_json::json!({"games":games,"login":login});
    if fs::write(&file,payload.to_string()).is_err(){unsafe{alert(h,"Could not save the RustyLoot request.")};return}
    if std::process::Command::new(helper).arg(&file).spawn().is_err(){let _=fs::remove_file(file);unsafe{alert(h,"Could not open the integrated claim window.")};}
}
unsafe fn settings(h:HWND){
    let mut menu=flyout::Menu::default();
    let mode=state(h,|s|s.p.extra.loot_theme);
    menu.add(106,"Clear Glass",mode==0);
    menu.add(107,"Midnight",mode==1);
    menu.add(108,"Match Fence",mode>=2);
    menu.divider();
    menu.add(101,"Sign in / manage Epic Games",false);
    menu.add(102,"Sign in / manage Steam",false);
    menu.add(103,"Sign in / manage GOG",false);
    menu.divider();menu.add(104,"Refresh giveaways",false);
    menu.add(105,"About claim history",false);
    match tools::popup(h,menu){
        choice @ 106..=108=>{
            // Older Testing builds forced a solid navy snapshot on every Loot fence.
            // On first Match, inherit only the background settings from a regular fence.
            let source=if choice==108 && state(h,|s|s.p.opt.snapshot.is_some_and(|c|
                c.bg==0x10141d && c.bar==0x10141d && c.accent==0x77e3ab && c.fg==0xf4f6fb)) {
                WINDOWS.with(|v|v.borrow().iter().find(|(_,s)|s.p.extra.kind==0 && !s.p.extra.chain).map(|(_,s)|s.p.clone()))
            }else{None};
            state(h,|s|{
                if let Some(src)=source{
                    s.p.theme=src.theme;
                    s.p.transparency=src.transparency;
                    s.p.body_transparency=src.body_transparency;
                    s.p.black_body=src.black_body;
                    s.p.extra.clear_body=src.extra.clear_body;
                    s.p.panel.glass=src.panel.glass;
                    s.p.panel.light=src.panel.light;
                    s.p.extra.acrylic=src.extra.acrylic;
                    s.p.opt.source=src.opt.source;
                    s.p.opt.snapshot=src.opt.snapshot;
                    s.p.opt.follow_alpha=src.opt.follow_alpha;
                }
                s.p.extra.loot_theme=(choice-106) as u8;
                s.widget.loot.blur_failed=false;
            });
            tools::effects(h);
            save();
        },
        101=>launch_claim(h,vec![],Some("Epic")),
        102=>launch_claim(h,vec![],Some("Steam")),
        103=>launch_claim(h,vec![],Some("GOG")),
        104=>state(h,|s|s.widget.loot.refresh()),
        105=>alert(h,"RustyLoot uses a separate Microsoft Edge WebView2 browser profile. Sign into each store there once. No browser extension or password storage by RustyFences.\n\nVerified claims require a storefront ownership signal. If a store requires manual checkout or login, finish in the claim window and record your claim; manually recorded claims are labelled Recorded."),
        _=>()
    }
}
pub unsafe fn click(h:HWND,x:i32,y:i32){
    enum Action{None,Settings,Filter,Clear(usize,Vec<Claim>),Games(Vec<Offer>),Details(String)}
    let action=state(h,|s|{
        let w=s.p.w;let b=s.roll.height;let a=&mut s.widget.loot;
        if y<HEADER+30{
            if x>=w-47{return Action::Settings}
            if x>=w-86{a.refresh();}
            return Action::None
        }
        if y<111{
            let step=((w-28)/3).max(1);a.tab=((x-14).max(0)/step).min(2) as usize;a.offset=0;a.store=0;return Action::None
        }
        if y<TOP {
            if x<w/2{return Action::Filter}
            if a.tab==2 && x>=w-121 {return Action::Clear(a.store,a.history(&s.p).into_iter().filter(|c|a.store==0||c.offer.platform==STORES[a.store]).collect())}
            return Action::None
        }
        let list=a.list(&s.p);
        if a.tab==0&&b>=TOP+FOOT&&y>=b-FOOT+4&&y<b-42&&x>=13&&x<w-13{
            if list.is_empty(){return Action::None}
            return Action::Games(list);
        }
        for(i,r,_)in card_positions(a,&s.p,b,&list){
            if y>=r.top&&y<r.bottom&&x>=r.left&&x<r.right{
                let offer=&list[i];
                if !loot::safe_url(&offer.url){return Action::None}
                return if a.tab==0{Action::Games(vec![offer.clone()])}else{Action::Details(offer.url.clone())}
            }
        }
        Action::None
    });
    match action{
        Action::None=>(),
        Action::Settings=>settings(h),
        Action::Clear(filter,entries)=>{
            if entries.is_empty(){return}
            let prompt=format!("Clear {} claim records for {}? Active offers will return to Available. Your store libraries are unchanged.",entries.len(),STORES[filter]);
            if MessageBoxW(h,wide(prompt).as_ptr(),wide("RustyLoot").as_ptr(),MB_YESNO|MB_DEFBUTTON2)!=IDYES{return}
            let mut old=cleared_entries();
            for c in entries{old.push((c.offer.id,c.recorded_at));}
            let tmp=directory().join("clear.tmp");
            let _=fs::create_dir_all(directory());
            if fs::write(&tmp,serde_json::to_vec(&old).unwrap()).and_then(|_|fs::rename(tmp,directory().join("cleared.json"))).is_err(){alert(h,"Could not clear history.");return}
            state(h,|s|{s.widget.loot.cleared=old;s.widget.loot.offset=0;});
        },
        Action::Filter=>{
            let selected=state(h,|s|s.widget.loot.store);
            let mut menu=flyout::Menu::default();
            for (i,name) in STORES.iter().enumerate(){menu.add(100+i as i32,*name,i==selected);}
            let choice=tools::popup(h,menu);
            if (100..104).contains(&choice){state(h,|s|{s.widget.loot.store=(choice-100)as usize;s.widget.loot.offset=0;});}
        },
        Action::Games(games)=>launch_claim(h,games,None),
        Action::Details(url)=>{let _=ShellExecuteW(h,wide("open").as_ptr(),wide(url).as_ptr(),null(),null(),SW_SHOWNORMAL);}
    }
    InvalidateRect(h,null(),0);
}

#[test]
#[ignore = "live storefront request; run explicitly, not in offline unit tests"]
fn live_store_sources(){
    for i in 0..4{
        let result=fetch_store(i);
        eprintln!("RustyLoot {}: {}",["Epic","Steam","GOG","Epic search"][i],match result{Some(g)=>format!("{} qualifying offers: {:?}",g.len(),g.iter().map(|o|(&o.title,&o.worth)).collect::<Vec<_>>()),None=>"feed unavailable".into()});
    }
}

#[test]
fn duplicate_and_filtered_history(){
    let mut a=Loot::default();let p=Panel::default();
    let game=Offer{id:"epic:a".into(),title:"A".into(),platform:"Epic".into(),..Default::default()};
    let mut priced=game.clone();priced.worth=loot::dollars(1999);
    a.feeds[0]=Feed{checked:unix_now(),games:vec![game.clone()]};
    a.feeds[3]=Feed{checked:unix_now(),games:vec![priced.clone()]};
    assert_eq!(a.offers(false),vec![priced.clone()]);
    a.history.push(Claim{offer:game,recorded_at:"2026-12-20".into(),confirmed:true});
    assert!(a.list(&p).is_empty());
    a.tab=2;a.store=2;assert!(a.list(&p).is_empty());
    a.store=1;assert_eq!(a.list(&p),vec![priced]);
    a.cleared.push(("epic:a".into(),"2026-12-20".into()));
    assert!(a.list(&p).is_empty());a.tab=0;assert_eq!(a.list(&p).len(),1);
}


#[test]
fn backgrounds_keep_layout_and_only_request_visible_covers(){
    let mut p=Panel::default();
    p.extra.kind=loot::KIND;p.w=410;p.h=802;
    let mut a=Loot::default();
    let list:Vec<_>=(0..100).map(|i|Offer{
        image:format!("https://cdn.steamstatic.com/{i}.jpg"),..Default::default()
    }).collect();
    let initial=a.visible_art(&p,&list);
    assert_eq!(initial.len(),3);
    assert!(initial[0].1 && !initial[1].1 && !initial[2].1);
    for theme in 0..3{
        p.extra.loot_theme=theme;
        assert_eq!(preset(&p),theme!=2);
        assert_eq!(a.visible_art(&p,&list),initial);
        let json=serde_json::to_vec(&p).unwrap();
        assert_eq!(serde_json::from_slice::<Panel>(&json).unwrap().extra.loot_theme,theme);
    }
    assert!(colors(0,false).body>colors(1,false).body);
    a.offset=4;
    assert!(a.visible_art(&p,&list).iter().all(|k|!k.1 && !initial.contains(k)));
    a.offset=0;
    for (w,b) in [(335,657),(255,400),(410,802),(420,4000)]{
        p.w=w;p.h=b;
        let rows=card_positions(&a,&p,b,&list);
        if w==335{assert_eq!(rows.len(),3);}
        assert!(rows.iter().all(|(_,r,_)|r.top>=TOP && r.bottom<=b-FOOT));
        assert!(rows.windows(2).all(|pair|pair[0].1.bottom<=pair[1].1.top));
        assert_eq!(rows.len(),a.visible_art(&p,&list).len());
    }
}
#[test]
fn loot_icons_have_visible_pixels(){
    for key in ["gift","refresh","gear","clock","check","checked","down","Steam","Epic","GOG"] {
        assert!(glyph(key,0xffffff,22).iter().any(|px|*px!=0),"{key}");
    }
}
