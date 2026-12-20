use super::*;
use crate::loot::{self, Claim, Offer, Snapshot};
use serde_json::Value;
use std::{sync::mpsc::{self, Receiver, TryRecvError}, time::{SystemTime, UNIX_EPOCH}};

const POLL: u64 = 30 * 60 * 1000;
const RETRY: u64 = 5 * 60 * 1000;
const ROW: i32 = 89;
const TOP: i32 = HEADER + 76;
const FOOT: i32 = 42;
const BRIDGE_ID: &str = include_str!("../../companion/chromium-id.txt");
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
fn fetch_epic()->Option<Vec<Offer>>{
    let data=net::get("store-site-backend-static-ipv4.ak.epicgames.com","/freeGamesPromotions?locale=en-US",8*1024*1024,true).ok()?;
    let v:Value=serde_json::from_slice(&data).ok()?;
    loot::parse_epic(&v,&utc_now())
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
        let scale=(200.0/w as f64).min(120.0/h as f64).min(1.0);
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
#[derive(Default)]
pub struct Loot {
    epic: Vec<Offer>,
    browser: Snapshot,
    rx: Option<Receiver<Option<Vec<Offer>>>>,
    art_rx: Option<Receiver<(String,Option<Art>)>>,
    art: HashMap<String,Option<Art>>,
    next: u64,
    next_browser: u64,
    offset: usize,
    tab: usize,
    store: usize,
    status: String,
    connected: bool,
    fresh: bool,
    queued_until: u64,
}
const STORES:[&str;6]=["All stores","Epic","Steam","GOG","Prime Gaming","IndieGala"];
impl Loot {
    pub fn refresh(&mut self){self.next=0;self.next_browser=0;}
    pub fn tick(&mut self)->bool{
        let now=unsafe{GetTickCount64()};
        let mut changed=false;
        if now>=self.next_browser{
            self.next_browser=now+5000;
            if let Ok(data)=fs::read(directory().join("browser.json")){
                if data.len()<=2*1024*1024{
                    if let Ok(mut s)=serde_json::from_slice::<Snapshot>(&data){
                        s.validate();
                        if s.busy && s.games.is_empty(){s.games=self.browser.games.clone();}
                        if s!=self.browser{if s.busy||s.claims!=self.browser.claims{self.queued_until=0;}self.browser=s;changed=true;}
                    }
                }
            }
            let connected=timestamp(&self.browser.updated).is_some_and(|t|unix_now().saturating_sub(t)<180);
            let fresh=timestamp(&self.browser.checked).is_some_and(|t|unix_now().saturating_sub(t)<26*3600);
            changed|=connected!=self.connected||fresh!=self.fresh;
            self.connected=connected;self.fresh=fresh;
        }
        if let Some(rx)=&self.rx{
            match rx.try_recv(){
                Err(TryRecvError::Empty)=>(),
                Ok(Some(games))=>{self.epic=games;self.next=now+POLL;self.rx=None;self.status="Epic updated".into();changed=true;}
                _=>{self.next=now+RETRY;self.rx=None;self.status="Epic feed unavailable".into();changed=true;}
            }
        }
        if self.rx.is_none()&&now>=self.next{
            let(tx,rx)=mpsc::channel();
            if std::thread::Builder::new().name("rustyloot-feed".into()).spawn(move||{let _=tx.send(fetch_epic());}).is_ok(){
                self.rx=Some(rx);self.status="Checking Epic…".into();changed=true;
            }else{self.next=now+RETRY;}
        }
        if let Some(rx)=&self.art_rx {
            match rx.try_recv(){
                Ok((url,art))=>{self.art.insert(url,art);self.art_rx=None;changed=true;}
                Err(TryRecvError::Disconnected)=>{self.art_rx=None;}
                _=>()
            }
        }
        if self.art_rx.is_none(){
            let images=self.epic.iter().chain(self.browser.games.iter()).chain(self.browser.claims.iter().take(25).map(|c|&c.offer));
            if let Some(offer)=images.filter(|o|!o.image.is_empty()&&loot::image_url(&o.image).is_some()).find(|o|!self.art.contains_key(&o.image)){
                let url=offer.image.clone();let (tx,rx)=mpsc::channel();
                if self.art.len()>300 { self.art.retain(|k,_| self.epic.iter().chain(self.browser.games.iter()).any(|o| &o.image==k)); }
                self.art.insert(url.clone(),None);
                if std::thread::Builder::new().name("rustyloot-art".into()).spawn(move||{
                    let art=get_art(&url);let _=tx.send((url,art));
                }).is_ok(){self.art_rx=Some(rx);}
            }
        }
        changed
    }
    fn history(&self,p:&Panel)->Vec<Claim>{
        let mut out=self.browser.claims.clone();
        for c in &p.extra.loot_claims {if !out.iter().any(|v|loot::same(&v.offer,&c.offer)){out.push(c.clone());}}
        out.sort_by(|a,b|b.recorded_at.cmp(&a.recorded_at));out
    }
    fn list(&self,p:&Panel)->Vec<Offer>{
        let history=self.history(p);
        let mut items=if self.tab==2{history.iter().map(|c|c.offer.clone()).collect::<Vec<_>>()}
            else{
                // Use direct Epic results first, augmented by the companion. Never use generic sale listings.
                let other=if self.fresh {self.browser.games.as_slice()}else{&[]};
                let mut list=loot::merge(&self.epic,other);
                for o in &mut list {
                    if let Some(s)=other.iter().find(|s|loot::same(o,s)&&s.upcoming==o.upcoming){
                        o.owned|=s.owned;if o.image.is_empty(){o.image=s.image.clone();}
                    }
                }
                list.retain(|o|o.upcoming==(self.tab==1)&&
                    timestamp(&o.ends).map_or(true,|t|t>unix_now())&&
                    (!o.upcoming||timestamp(&o.starts).is_some_and(|t|t>unix_now())));
                list.sort_by_key(|o|(o.owned||history.iter().any(|c|loot::same(&c.offer,o)),
                    if o.upcoming{o.starts.clone()}else if o.ends.is_empty(){"9999".into()}else{o.ends.clone()},o.title.clone()));
                list
            };
        if self.store!=0 {items.retain(|o|o.platform==STORES[self.store]);}
        items
    }
    pub fn scroll(&mut self,p:&Panel,delta:i32){
        self.offset=(self.offset as i32-delta).clamp(0,self.list(p).len().saturating_sub(1) as i32) as usize;
    }
    fn offset_for(&self,len:usize,b:i32)->usize{
        let visible=((b-TOP-FOOT)/ROW).max(1) as usize;
        self.offset.min(len.saturating_sub(visible))
    }
}
fn color_mix(a:u32,b:u32,k:u32)->u32{
    let channel=|shift:u32|((((a>>shift)&255)*(100-k)+((b>>shift)&255)*k)/100)<<shift;
    channel(16)|channel(8)|channel(0)
}
fn date(s:&str)->&str{s.get(..10).unwrap_or("Unknown")}
pub unsafe fn draw(dc:HDC,s:&State,b:i32,fg:u32,accent:u32){
    let p=&s.p;let a=&s.widget.loot;let w=p.w;
    let palette=tools::palette(s,GetTickCount64());
    let card=color_mix(palette.bg,palette.fg,8);
    let green=if fg<0x808080{0x14734a}else{0x75e0aa};
    let chip=color_mix(card,accent,22);
    let step=(w-12)/3;
    for(i,title)in ["Current","Upcoming","History"].iter().enumerate(){
        let x=6+i as i32*step;
        if i==a.tab{fill(dc,rect(x,HEADER+6,x+step-3,HEADER+34),chip);}
        label(dc,title,rect(x,HEADER+6,x+step-3,HEADER+34),if i==a.tab{accent}else{fg},i==a.tab,true);
    }
    let half=w/2;
    label(dc,&format!("{}  ▾",STORES[a.store]),rect(9,HEADER+38,half,HEADER+62),accent,true,false);
    let online=if a.queued_until>unix_now()&&!a.browser.busy{"Request queued"}else if a.connected{if a.browser.busy{"Checking stores…"}else if a.browser.auto_claim{"Auto-claim on"}else{"List-only mode"}}
        else if a.fresh{"Browser offline · cached"}else{"Connect browser"};
    label(dc,online,rect(half,HEADER+38,w-9,HEADER+62),if a.connected{green}else{accent},false,true);
    let list=a.list(p);let history=a.history(p);
    if list.is_empty(){
        let msg=match a.tab{1=>"No announced upcoming games",2=>"No claim history yet",
            _ if a.rx.is_some()=>"Checking free games…",_ if !a.connected=>"No Epic freebies found · connect other stores",_=>"No free games found"};
        label(dc,msg,rect(10,TOP,w-10,(TOP+34).min(b)),fg,false,true);
    }
    let offset=a.offset_for(list.len(),b);
    for(i,o)in list.iter().skip(offset).enumerate(){
        let y=TOP+i as i32*ROW;
        if y+ROW>b-FOOT{break}
        let iw=(w/4).clamp(64,118);let ih=iw*9/16;
        let left=14+iw+8;let action_w=if w<320{76}else{105};
        fill(dc,rect(6,y,w-6,y+ROW-5),card);
        let iy=y+(ROW-5-ih)/2;
        if let Some(Some(art))=a.art.get(&o.image){draw_art(dc,art,14,iy,iw,ih);}
        else {fill(dc,rect(14,iy,14+iw,iy+ih),palette.bar);label(dc,&o.platform,rect(14,iy,14+iw,iy+ih),accent,true,true);}
        let claim=history.iter().find(|c|loot::same(&c.offer,o));
        let owned=o.owned||claim.is_some();
        label(dc,&o.title,rect(left,y+5,w-10,y+27),fg,true,false);
        let detail=if a.tab==2{format!("{} · {}",o.platform,claim.map(|c|date(&c.recorded_at)).unwrap_or("Owned"))}
            else{format!("{} · {}",o.platform,countdown(if o.upcoming{&o.starts}else{&o.ends},o.upcoming))};
        label(dc,&detail,rect(left,y+28,w-10,y+48),fg,false,false);
        let price=if o.membership{"Prime required".into()}else if o.upcoming{"UPCOMING".into()}
            else if !o.worth.is_empty(){format!("FREE · was {}",o.worth)}else{"FREE".into()};
        label(dc,&price,rect(left,y+53,w-action_w-10,y+75),green,true,false);
        let caption=if owned{if claim.is_some_and(|c|!c.confirmed)&&!o.owned{"Recorded"}else{"✓ Owned"}}else if o.upcoming{"Details"}else{"Claim ↗"};
        let button=rect(w-action_w-10,y+49,w-12,y+76);
        fill(dc,button,color_mix(card,if owned{green}else{accent},18));
        label(dc,caption,button,if owned{green}else{accent},false,true);
    }
    if b>HEADER+FOOT{
        let y=b-FOOT;
        let confirmed=history.iter().filter(|c|c.confirmed).count();
        label(dc,&format!("{} confirmed  ·  {} displayed",confirmed,list.len()),rect(8,y,w-8,y+16),fg,false,true);
        label(dc,"Check now",rect(8,y+16,w/2,y+40),accent,true,true);
        label(dc,"Browser setup",rect(w/2,y+16,w-8,y+40),accent,true,true);
    }
}
fn request_command(data:Value)->bool{
    let dir=directory();
    if fs::create_dir_all(&dir).is_err(){return false}
    let tmp=dir.join("check-write.tmp");let cmd=dir.join("check.json");
    fs::write(&tmp,data.to_string()).is_ok()&&fs::rename(tmp,cmd).is_ok()
}
pub unsafe fn click(h:HWND,x:i32,y:i32){
    enum Action{None,Setup,Check,Filter,Pick(Offer),Open(String)}
    let action=state(h,|s|{
        let w=s.p.w;let a=&mut s.widget.loot;
        if y<HEADER+35{
            let step=(w-12)/3;a.tab=((x-6).max(0)/step).min(2) as usize;a.offset=0;return Action::None
        }
        if y<TOP{
            if x<w/2 {return Action::Filter;}
            return Action::Setup
        }
        if y>=s.roll.height-FOOT{
            return if x<w/2{a.refresh();if a.connected{Action::Check}else{Action::None}}else{Action::Setup}
        }
        let list=a.list(&s.p);let row=(y-TOP)/ROW;
        let i=a.offset_for(list.len(),s.roll.height)+row as usize;
        if TOP+(row+1)*ROW>s.roll.height-FOOT{return Action::None}
        let Some(offer)=list.get(i)else{return Action::None};
        if a.tab==0&&a.connected&&a.fresh&&!offer.owned&&matches!(offer.platform.as_str(),"Epic"|"GOG"|"IndieGala"){
            if let Some(game)=a.browser.games.iter().find(|g|loot::same(g,offer)&&!g.owned&&!g.upcoming){
                return Action::Pick(game.clone())
            }
        }
        if loot::safe_url(&offer.url){Action::Open(offer.url.clone())}else{Action::None}
    });
    match action{
        Action::Setup=>setup(h),
        Action::Check=>{
            if request_command(serde_json::json!({"at":unix_now(),"kind":"check"})){
                state(h,|s|s.widget.loot.queued_until=unix_now()+120);
            }else{alert(h,"Could not queue the browser check.");}
        },
        Action::Pick(offer)=>{
            if request_command(serde_json::json!({"at":unix_now(),"kind":"pick","link":offer.url,"platform":offer.platform})){
                state(h,|s|s.widget.loot.queued_until=unix_now()+120);
            }else{alert(h,"Could not queue the browser claim.");}
        },
        Action::Filter=>{
            let selected=state(h,|s|s.widget.loot.store);
            let mut menu=flyout::Menu::default();
            for (i,name) in STORES.iter().enumerate(){menu.add(100+i as i32,*name,i==selected);}
            let choice=tools::popup(h,menu);
            if (100..106).contains(&choice){state(h,|s|{s.widget.loot.store=(choice-100) as usize;s.widget.loot.offset=0;});}
        },
        Action::Open(url)=>{let _=ShellExecuteW(h,wide("open").as_ptr(),wide(url).as_ptr(),null(),null(),SW_SHOWNORMAL);},
        Action::None=>()
    }
    InvalidateRect(h,null(),0);
}
unsafe fn setup(h:HWND){
    use windows_sys::Win32::System::Registry::*;
    let Ok(exe)=std::env::current_exe()else{return};
    let Some(folder)=exe.parent()else{return};
    let bridge=folder.join("RustyLootBridge.exe");
    let companion=folder.join("RustyLootCompanion");
    if !bridge.is_file()||!companion.join("manifest.json").is_file(){
        alert(h,"Install the full RustyLoot preview installer to use its optional browser companion.");return
    }
    let dir=directory();let manifest=dir.join("native-host.json");
    let host=serde_json::json!({"name":"local.rustyfences.loot","description":"RustyLoot local game list bridge",
        "path":bridge,"type":"stdio","allowed_origins":[format!("chrome-extension://{}/",BRIDGE_ID.trim())]});
    if fs::create_dir_all(&dir).is_err()||fs::write(&manifest,host.to_string()).is_err(){alert(h,"Cannot create the browser connection.");return}
    let value=wide(manifest.as_os_str());
    let keys=[r"Software\Google\Chrome\NativeMessagingHosts\local.rustyfences.loot",
       r"Software\Microsoft\Edge\NativeMessagingHosts\local.rustyfences.loot"];
    let registered=keys.iter().map(|k|RegSetKeyValueW(HKEY_CURRENT_USER,wide(k).as_ptr(),null(),REG_SZ,
        value.as_ptr().cast(),(value.len()*2) as u32)==ERROR_SUCCESS).collect::<Vec<_>>().into_iter().any(|ok|ok);
    if !registered{alert(h,"Could not register the browser connection.");return}
    MessageBoxW(h,wide(format!("One-time setup (Chrome or Edge):\n\n1. Open chrome://extensions or edge://extensions.\n2. Enable Developer mode, select Load unpacked.\n3. Choose this folder:\n{}\n4. Pin RustyLoot Companion, sign into your stores, enable their switches and choose List-only or auto-claim.\n\nThe fence syncs automatically. Steam claims remain manual.",companion.display())).as_ptr(),
        wide("Connect RustyLoot").as_ptr(),MB_OK|MB_ICONINFORMATION);
    let _=ShellExecuteW(h,wide("open").as_ptr(),wide(companion.as_os_str()).as_ptr(),null(),null(),SW_SHOWNORMAL);
}
