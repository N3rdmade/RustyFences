use super::*;
use crate::loot::{self, Claim, Offer, Snapshot};
use serde_json::Value;
use std::{sync::mpsc::{self, Receiver, TryRecvError}, time::{SystemTime, UNIX_EPOCH}};

const POLL: u64 = 30 * 60 * 1000;
const RETRY: u64 = 5 * 60 * 1000;
const ROW: i32 = 101;
const TOP: i32 = HEADER + 90;
const FOOT: i32 = 76;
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
fn get_art(url:&str)->Option<Art>{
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
    unsafe { decode_art(&file) }
}
unsafe fn decode_art(file:&std::path::Path)->Option<Art>{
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
        let scale=(640.0/w as f64).min(360.0/h as f64).min(1.0);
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

const STORES:[&str;5]=["All stores","Epic","Steam","GOG","GOG · Free catalog"];
#[derive(Clone,Default,serde::Serialize,serde::Deserialize)]
struct Feed {checked:u64, games:Vec<Offer>}
fn feed_file(i:usize)->PathBuf{directory().join(format!("feed-{i}.json"))}
fn fetch_store(i:usize)->Option<Vec<Offer>>{
    match i{
        0=>fetch_epic(),
        3=>epic_search(),
        4=>{
            let mut all=Vec::new();
            for page in 1..=8{
                let path=format!("/v1/catalog?countryCode=US&currencyCode=USD&locale=en-US&price=between:0,0&productType=in:game&limit=48&page={page}");
                let raw=net::get("catalog.gog.com",&path,6*1024*1024,true).ok()?;
                let v:Value=serde_json::from_slice(&raw).ok()?;
                #[cfg(test)] if page==1 {let first=&v["products"][0];eprintln!("GOG metadata {:?} {:?} {:?}",first["price"],first["productType"],v["pages"]);}
                let games=loot::gog_catalog(&v)?;
                all=loot::merge(&all,&games);
                if page>=v["pages"].as_u64().unwrap_or(1){break}
            }
            Some(all)
        },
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
    feeds:[Feed;5],
    loaded:bool,
    rx:Option<Receiver<(usize,Option<Vec<Offer>>)>>,
    remaining:usize,
    failures:[bool;5],
    art_rx:Option<Receiver<(String,Option<Art>)>>,
    art:HashMap<String,Option<Art>>,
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
    pub fn refresh(&mut self){self.next=0;self.art.retain(|_,v|v.is_some());self.next_history=0;}
    pub fn tick(&mut self)->bool{
        let now=unsafe{GetTickCount64()};
        let mut changed=false;
        if self.feeds[0].games.iter().any(|o|timestamp(if o.upcoming{&o.starts}else{&o.ends}).is_some_and(|t|t<=unix_now()&&t>self.feeds[0].checked)) && self.next>now+RETRY {self.next=0;}
        if !self.loaded{
            self.loaded=true;
            self.prices=fs::read(directory().join("values.json")).ok().and_then(|v|serde_json::from_slice(&v).ok()).unwrap_or_default();
            for i in 0..5 {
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
            let cleared=cleared_entries();
            if self.cleared!=cleared{self.cleared=cleared;changed=true;}
            let failed:Vec<String>=fs::read(directory().join("failed.json")).ok().and_then(|v|serde_json::from_slice(&v).ok()).unwrap_or_default();
            if self.failed!=failed{self.failed=failed;changed=true;}
            let history=read_history();
            if history!=self.history{self.history=history;changed=true;}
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
            for i in 0..5{
                let tx=tx.clone();
                if std::thread::Builder::new().name(format!("rustyloot-store-{i}")).spawn(move||{let _=tx.send((i,fetch_store(i)));}).is_ok(){self.remaining+=1;}
                else{self.failures[i]=true;}
            }
            self.rx=Some(rx);self.next=now+POLL;changed=true;
        }
        if let Some(rx)=&self.art_rx{
            match rx.try_recv(){
                Ok((url,art))=>{self.art.insert(url,art);self.art_rx=None;changed=true;}
                Err(TryRecvError::Disconnected)=>{self.art_rx=None;}
                _=>()
            }
        }
        if self.art_rx.is_none(){
            let images=self.feeds[..4].iter().flat_map(|f|f.games.iter()).chain(self.history.iter().take(30).map(|c|&c.offer)).chain(self.feeds[4].games.iter().skip(self.offset).take(if self.store==4{8}else{0}));
            if let Some(o)=images.filter(|o|loot::image_url(&o.image).is_some()).find(|o|!self.art.contains_key(&o.image)){
                let url=o.image.clone();let(tx,rx)=mpsc::channel();
                if self.art.len()>90{return changed;}
                self.art.insert(url.clone(),None);
                if std::thread::Builder::new().name("rustyloot-cover".into()).spawn(move||{let art=get_art(&url);let _=tx.send((url,art));}).is_ok(){self.art_rx=Some(rx);}
            }
        }
        changed
    }
    fn history(&self,p:&Panel)->Vec<Claim>{
        let mut out=self.history.clone();
        for c in &p.extra.loot_claims{if !out.iter().any(|v|loot::same(&v.offer,&c.offer)){out.push(c.clone());}}
        out.retain(|c|!self.cleared.iter().any(|(id,t)|id==&c.offer.id && &c.recorded_at<=t));
        for c in &mut out{
            if loot::cents(&c.offer.worth).is_none(){
                if let Some(price)=self.prices.get(&c.offer.id){c.offer.worth=price.clone();continue;}
                if let Some(o)=self.feeds.iter().flat_map(|f|&f.games).find(|o|loot::same(o,&c.offer)&&loot::cents(&o.worth).is_some()){c.offer.worth=o.worth.clone();}
            }
        }
        out.sort_by(|a,b|b.recorded_at.cmp(&a.recorded_at));
        let mut dedup:Vec<Claim>=Vec::new();
        for c in out {if let Some(existing)=dedup.iter_mut().find(|v|loot::same(&v.offer,&c.offer)){
            if c.confirmed&&!existing.confirmed{*existing=c;}
        }else{dedup.push(c)}}
        dedup
    }
    fn offers(&self,upcoming:bool)->Vec<Offer>{
        let mut out:Vec<Offer>=Vec::new();
        for (idx,f) in self.feeds.iter().enumerate(){
            // Never offer an indefinite Steam listing after its cache is stale.
            if f.checked==0||unix_now().saturating_sub(f.checked)>3600{continue}
            for o in &f.games{
                if idx==4 && self.store!=4 && loot::cents(&o.worth).is_none(){continue}
                if self.store==4 && idx!=4{continue}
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
        let history=self.history(p);
        let mut items=if self.tab==2{history.iter().map(|c|c.offer.clone()).collect::<Vec<_>>()}else{
            let mut list=self.offers(self.tab==1);
            if self.tab==0{list.retain(|o|!history.iter().any(|c|loot::same(o,&c.offer)));}
            list
        };
        if self.store!=0 && self.store!=4{items.retain(|o|o.platform==STORES[self.store]);}items
    }
    pub fn scroll(&mut self,p:&Panel,delta:i32){self.offset=(self.offset as i32-delta).clamp(0,self.list(p).len().saturating_sub(1) as i32) as usize;}
}
fn mix(a:u32,b:u32,k:u32)->u32{let c=|s:u32|((((a>>s)&255)*(100-k)+((b>>s)&255)*k)/100)<<s;c(16)|c(8)|c(0)}
unsafe fn rounded(dc:HDC,r:RECT,c:u32,radius:i32){
    let brush=CreateSolidBrush(rgb(c));let old=SelectObject(dc,brush);
    let pen=SelectObject(dc,GetStockObject(NULL_PEN));
    RoundRect(dc,r.left,r.top,r.right,r.bottom,radius,radius);
    SelectObject(dc,pen);SelectObject(dc,old);DeleteObject(brush);
}
unsafe fn text_px(dc:HDC,s:&str,mut r:RECT,color:u32,size:i32,bold:bool,center:bool,strike:bool){
    let f=CreateFontW(-size,0,0,0,if bold{600}else{400},0,0,strike as u32,1,0,0,4,0,wide("Segoe UI").as_ptr());
    let old=SelectObject(dc,f);SetBkMode(dc,TRANSPARENT as i32);SetTextColor(dc,rgb(color));
    let v=wide(s);DrawTextW(dc,v.as_ptr(),v.len() as i32-1,&mut r,DT_SINGLELINE|DT_VCENTER|DT_END_ELLIPSIS|DT_NOPREFIX|if center{DT_CENTER}else{0});
    SelectObject(dc,old);DeleteObject(f);
}
fn store(o:&Offer)->&str{if o.platform=="Epic"{"Epic Games"}else{&o.platform}}
fn store_color(o:&Offer)->u32{match o.platform.as_str(){"Steam"=>0x8abcf8,"GOG"=>0xc1a3fd,_=>0xcbd5e1}}
unsafe fn artwork(dc:HDC,a:&Loot,o:&Offer,r:RECT,bg:u32){
    let saved=SaveDC(dc);
    let region=CreateRoundRectRgn(r.left,r.top,r.right+1,r.bottom+1,13,13);
    ExtSelectClipRgn(dc,region,RGN_AND);DeleteObject(region);
    if let Some(Some(art))=a.art.get(&o.image){draw_art(dc,art,r.left,r.top,r.right-r.left,r.bottom-r.top);}
    else{fill(dc,r,bg);text_px(dc,store(o),r,store_color(o),16,true,true,false);}
    RestoreDC(dc,saved);
}
fn card_positions(a:&Loot,p:&Panel,b:i32,list:&[Offer])->Vec<(usize,RECT,bool)>{
    let w=p.w;let mut y=TOP;let mut out=Vec::new();let foot=if a.tab==0{FOOT}else{34};
    // First tile is a wide artwork hero; compact scrolling cards fit short/narrow fences.
    let hero_height=((w-24)*9/21).clamp(115,210)+112;
    let featured=a.tab==0&&a.offset==0&&b-TOP-foot>=hero_height&&w>=330;
    for i in a.offset.min(list.len().saturating_sub(1))..list.len(){
        let full=featured&&i==0;
        let height=if full{hero_height}else{ROW};
        if y+height>b-foot{break}
        out.push((i,rect(10,y,w-10,y+height-5),full));y+=height;
    }
    out
}
fn value_label(o:&Offer,history:bool)->String{
    match loot::cents(&o.worth){
        Some(n)=>format!("Value {}{}",loot::dollars(n),if history{""}else{" – FREE"}),
        None=>if history{"Value unavailable".into()}else{"FREE".into()}
    }
}
pub unsafe fn draw(dc:HDC,s:&State,b:i32,fg:u32,accent:u32){
    let p=&s.p;let a=&s.widget.loot;let w=p.w;
    let palette=tools::palette(s,GetTickCount64());
    let dark=fg>=0x808080;
    let card=if dark{mix(palette.bg,0x1c2330,72)}else{mix(palette.bg,fg,8)};
    let track=mix(card,fg,8);let muted=mix(fg,palette.bg,38);
    let green=if dark{0x77e3ab}else{0x13704c};let green_bg=if dark{0x77e3ab}else{0xc2efd8};
    let blue=if dark{0x93b8ff}else{0x275d9e};
    if b<=HEADER+12{return}
    let history=a.history(p);
    let available=a.offers(false).iter().filter(|o|!history.iter().any(|c|loot::same(o,&c.offer))).count();
    let labels=[format!("Available ({available})"),format!("Upcoming ({})",a.offers(true).len()),format!("History ({})",a.history(p).len())];
    text_px(dc,"Your free game collection",rect(12,HEADER+1,w-88,HEADER+27),muted,13,false,false,false);
    text_px(dc,"↻",rect(w-76,HEADER+1,w-42,HEADER+29),fg,24,false,true,false);
    text_px(dc,"⚙",rect(w-40,HEADER+1,w-8,HEADER+29),fg,22,false,true,false);
    rounded(dc,rect(10,HEADER+30,w-10,HEADER+61),track,15);
    let step=(w-20)/3;
    for(i,t)in labels.iter().enumerate(){let r=rect(12+i as i32*step,HEADER+32,10+(i as i32+1)*step-2,HEADER+59);
        if i==a.tab{rounded(dc,r,mix(track,accent,27),12);}
        text_px(dc,t,r,if i==a.tab{fg}else{muted},if w<330{12}else{14},i==a.tab,true,false);
    }
    if a.tab==2{
        text_px(dc,&format!("{}  ▾",STORES[a.store]),rect(13,HEADER+63,w/2,TOP-2),fg,14,true,false,false);
        text_px(dc,"Clear history",rect(w-111,HEADER+63,w-10,TOP-2),0xf09393,13,true,true,false);
    }else{
        text_px(dc,&format!("{}  ▾",STORES[a.store]),rect(13,HEADER+63,w/2,TOP-2),fg,14,true,false,false);
        text_px(dc,if a.tab==0{"✓ Free to keep"}else{"Upcoming giveaways"},rect(w/2,HEADER+63,w-10,TOP-2),if a.tab==0{green}else{blue},13,true,true,false);
    }
    let list=a.list(p);
    if list.is_empty(){
        let msg=if a.tab==2{"No claims recorded yet"}else if a.rx.is_some(){"Checking the stores…"}
            else if a.failures.iter().all(|x|*x){"Stores unavailable — use refresh"}
            else if a.tab==1{"No announced giveaways"}else{"No verified free games found"};
        text_px(dc,msg,rect(12,TOP,w-12,(TOP+45).min(b)),fg,15,true,true,false);
    }
    let saved=SaveDC(dc);IntersectClipRect(dc,0,TOP,w,(b-if a.tab==0{FOOT}else{34}).max(TOP));
    let positions=card_positions(a,p,b,&list);
    for(i,r,full)in positions{
        let o=&list[i];rounded(dc,r,card,16);
        let claim=history.iter().find(|c|loot::same(&c.offer,o));
        let button=if full{
            let ih=r.bottom-r.top-107;
            artwork(dc,a,o,rect(r.left,r.top,r.right,r.top+ih),track);
            let y=r.top+ih;
            text_px(dc,&o.title,rect(r.left+12,y+5,r.right-112,y+34),fg,19,true,false,false);
            text_px(dc,store(o),rect(r.right-112,y+5,r.right-9,y+34),store_color(o),12,true,true,false);
            let detail=if a.failed.contains(&o.id){"Unverified · retry".into()}else{countdown(&o.ends,false)};
            text_px(dc,&detail,rect(r.left+12,y+34,r.right-158,y+57),muted,12,false,false,false);
            text_px(dc,&value_label(o,false),rect(r.right-159,y+34,r.right-8,y+57),green,13,true,true,false);
            rect(r.left+12,r.bottom-42,r.right-12,r.bottom-10)
        }else{
            let iw=(w/3).clamp(76,132);
            artwork(dc,a,o,rect(r.left+6,r.top+7,r.left+6+iw,r.bottom-7),track);
            let x=r.left+iw+15;
            text_px(dc,&o.title,rect(x,r.top+3,r.right-8,r.top+29),fg,16,true,false,false);
            let detail=if a.tab==2{format!("{} · {}",store(o),claim.and_then(|c|c.recorded_at.get(..10)).unwrap_or(""))}
              else{format!("{} · {}",store(o),countdown(if o.upcoming{&o.starts}else{&o.ends},o.upcoming))};
            text_px(dc,&detail,rect(x,r.top+29,r.right-8,r.top+52),muted,12,false,false,false);
            if a.tab!=1{
                let value=value_label(o,a.tab==2);
                text_px(dc,&value,rect(x,r.top+53,r.right-8,r.top+72),green,13,true,false,false);
            }
            if a.failed.contains(&o.id)&&a.tab==0{text_px(dc,"Unverified",rect(x,r.top+71,r.right-75,r.bottom),muted,11,false,false,false);}
            rect(r.right-if a.tab==2{98}else{72},r.bottom-24,r.right-8,r.bottom-2)
        };
        let (label,color,bg)=if a.tab==2{(if claim.is_some_and(|c|c.confirmed){"✓ Claimed"}else{"Recorded"},green,mix(card,green,15))}
            else if a.tab==1{("Details",blue,mix(card,blue,18))}
            else{(if full{"Claim game"}else{"Claim"},0x10251b,green_bg)};
        rounded(dc,button,bg,9);text_px(dc,label,button,color,14,true,true,false);
    }
    RestoreDC(dc,saved);
    if a.tab==0&&b>=TOP+FOOT{
        let r=rect(10,b-FOOT+4,w-10,b-32);
        rounded(dc,r,mix(card,green,18),13);
        text_px(dc,if a.store==4{"Browse free games on GOG"}else{"Claim all available games"},r,green,15,true,true,false);
    }
    if b>HEADER+32{
        let msg=if a.tab==2{
            let prices:Vec<_>=list.iter().filter_map(|o|loot::cents(&o.worth)).collect();
            let total=loot::dollars(prices.iter().sum());
            if prices.len()==list.len(){format!("{} claims · Value {total}",list.len())}else{format!("{} claims · {total} known · {} unpriced",list.len(),list.len()-prices.len())}
        }else if a.rx.is_some(){format!("Checking stores…  {}",a.remaining)}
            else if a.failures.iter().any(|x|*x){let names=(0..5).filter(|i|a.failures[*i]).map(|i|["Epic","Steam","GOG","Epic search","GOG catalog"][i]).collect::<Vec<_>>().join(", ");format!("Unavailable: {names} · ↻ to retry")}
            else if let Some(t)=a.feeds.iter().map(|f|f.checked).filter(|t|*t>0).min(){format!("✓ Checked {} min ago · US catalog",unix_now().saturating_sub(t)/60)}else{"Waiting for store checks".into()};
        text_px(dc,&msg,rect(12,b-29,w-12,b-5),muted,12,false,true,false);
    }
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
    menu.add(101,"Sign in / manage Epic Games",false);
    menu.add(102,"Sign in / manage Steam",false);
    menu.add(103,"Sign in / manage GOG",false);
    menu.divider();menu.add(104,"Refresh giveaways",false);
    menu.add(105,"About claim history",false);
    match tools::popup(h,menu){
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
            if x>=w-43{return Action::Settings}
            if x>=w-78{a.refresh();}
            return Action::None
        }
        if y<HEADER+62{
            let step=((w-20)/3).max(1);a.tab=((x-10).max(0)/step).min(2) as usize;a.offset=0;a.store=0;return Action::None
        }
        if y<TOP {
            if x<w/2{return Action::Filter}
            if a.tab==2 && x>=w-111 {return Action::Clear(a.store,a.history(&s.p).into_iter().filter(|c|a.store==0||c.offer.platform==STORES[a.store]).collect())}
            return Action::None
        }
        let list=a.list(&s.p);
        if a.tab==0&&y>=b-FOOT&&y<b-30{
            if list.is_empty(){return Action::None}
            if a.store==4{return Action::Details("https://www.gog.com/en/games?price=between:0,0".into())}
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
            for (i,name) in STORES.iter().take(if state(h,|s|s.widget.loot.tab)==0{5}else{4}).enumerate(){menu.add(100+i as i32,*name,i==selected);}
            let choice=tools::popup(h,menu);
            if (100..105).contains(&choice){state(h,|s|{s.widget.loot.store=(choice-100)as usize;s.widget.loot.offset=0;});}
        },
        Action::Games(games)=>launch_claim(h,games,None),
        Action::Details(url)=>{let _=ShellExecuteW(h,wide("open").as_ptr(),wide(url).as_ptr(),null(),null(),SW_SHOWNORMAL);}
    }
    InvalidateRect(h,null(),0);
}

#[test]
#[ignore = "live storefront request; run explicitly, not in offline unit tests"]
fn live_store_sources(){
    for i in 0..5{
        let result=fetch_store(i);
        eprintln!("RustyLoot {}: {}",["Epic","Steam","GOG","Epic search","GOG catalog"][i],match result{Some(g)=>format!("{} qualifying offers: {:?}",g.len(),g.iter().map(|o|(&o.title,&o.worth)).collect::<Vec<_>>()),None=>"feed unavailable".into()});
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
