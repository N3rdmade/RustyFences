use super::*;
use crate::library::Library;
use loot_widget::{ink, text_px, Canvas};
use std::path::Path;
use desktop::games;

pub(super) fn catalog() -> Library {
    let mut lib=Library::default();
    for name in ["Epic Games","Steam","GOG Galaxy","Xbox","Amazon Games","IndieGala"] {
        lib.add(name);
    }
    for &(name,_,_) in games::APPS { lib.add(name); }
    lib
}
fn short(name:&str)->&str {
    match name {
        ""=>"All","Epic Games"=>"Epic","GOG Galaxy"=>"GOG","Amazon Games"=>"Prime",
        "EA app"=>"EA","Blizzard Battle.net"=>"Battle.net","Ubisoft Connect"=>"Ubisoft",
        "Riot Client"=>"Riot","Rockstar Games"=>"Rockstar","Call of Duty HQ"=>"CoD HQ",
        "Wargaming Game Center"=>"Wargaming","Heroic Games Launcher"=>"Heroic",
        "Mod Organizer 2"=>"MO2","Modrinth App"=>"Modrinth","Prism Launcher"=>"Prism",
        "Humble App"=>"Humble","EA Origin"=>"Origin",_=>name
    }
}
fn detect(raw:&str)->Option<&'static str>{
    let s=raw.to_ascii_lowercase().replace('/',"\\");
    for (key,name) in [
        ("steam:","Steam"),("steam.exe","Steam"),("\\steamapps\\","Steam"),
        ("com.epicgames.launcher:","Epic Games"),("\\epic games\\","Epic Games"),
        ("goggalaxy:","GOG Galaxy"),("\\gog games\\","GOG Galaxy"),
        ("ms-xbox","Xbox"),("\\xboxgames\\","Xbox"),("microsoft.gamingapp","Xbox"),
        ("amazon-games:","Amazon Games"),("itch:","itch.io"),("battlenet:","Blizzard Battle.net"),
        ("bnet:","Blizzard Battle.net"),("origin2:","EA app"),("link2ea:","EA app"),
        ("uplay:","Ubisoft Connect"),("rockstargames:","Rockstar Games"),
        ("\\riot games\\","Riot Client"),("heroic:","Heroic Games Launcher"),
        ("playnite:","Playnite"),("wgc:","Wargaming Game Center")
    ] {if s.contains(key){return Some(name)}}
    games::APPS.iter().find(|(_,_,files)| files.iter().any(|f|s.ends_with(&f.to_ascii_lowercase()))).map(|r|r.0)
}
// Inspect only the explicit drop. Do not invoke a link or scan the games drive.
pub(super) unsafe fn guess(path:&Path)->Option<&'static str>{
    if items::suffix(path,"lnk"){
        if let Some((target,args))=games::link_info(path){
            if let Some(name)=detect(&target).or_else(||detect(&args)){return Some(name);}
        }
    }else if items::suffix(path,"url"){
        use std::io::Read;
        let mut data=vec![];
        fs::File::open(path).ok()?.take(65536).read_to_end(&mut data).ok()?;
        let text=if let Some(raw)=data.strip_prefix(&[255,254]){
            String::from_utf16_lossy(&raw.chunks_exact(2).map(|b|u16::from_le_bytes([b[0],b[1]])).collect::<Vec<_>>())
        }else{String::from_utf8_lossy(&data).into_owned()};
        for line in text.lines(){
            if let Some((k,v))=line.split_once('='){
                if k.trim().eq_ignore_ascii_case("URL"){return detect(v)}
            }
        }
    }
    detect(&path.to_string_lossy())
}
pub(super) fn assign(p:&mut Panel, path:&Path, guessed:Option<&str>){
    if let Some(lib)=p.extra.library.as_mut(){
        if !lib.selected.is_empty(){
            let name=lib.selected.clone();
            lib.assign(path,&name);
        }else if lib.group(path).is_none(){
            if let Some(name)=guessed{lib.assign(path,name);}
        }
    }
}

#[derive(Clone,Copy,Debug,PartialEq)]
pub(super) enum Button { All, Tab(usize), Next, Manage }
fn buttons(lib:&Library,w:i32,rows:usize)->Vec<(Button,RECT)>{
    // Reserve space for All and both controls only on the first line.
    let first_cap=((w-85)/68-1).clamp(1,10) as usize;
    let rest=((w-16)/68).clamp(1,11) as usize;
    let capacity=first_cap+rows.saturating_sub(1)*rest;
    let selected=lib.tabs.iter().position(|s|s==&lib.selected).unwrap_or(0);
    let mut index=selected/capacity*capacity;
    let next=lib.tabs.len()>capacity;
    let mut out=Vec::new();
    for row in 0..rows {
        let first=row==0;
        let count=(if first{first_cap}else{rest}).min(lib.tabs.len()-index);
        if count==0 && !first { break }
        let right=if !first{w-8}else if next{w-77}else{w-43};
        let cols=count+first as usize;
        let top=HEADER+3+row as i32*52;
        let edge=|i:usize|8+(right-8)*i as i32/cols as i32;
        for i in 0..cols {
            let key=if first && i==0{Button::All}else{
                index+=1;
                Button::Tab(index-1)
            };
            out.push((key,rect(edge(i),top,edge(i+1),top+50)));
        }
        if first {
            if next{out.push((Button::Next,rect(right,top,w-43,top+50)));}
            out.push((Button::Manage,rect(w-43,top,w-8,top+50)));
        }
    }
    out
}
fn at(p:&Panel,x:i32,y:i32)->Option<Button>{
    if !(HEADER..p.grid_top()).contains(&y){return None}
    buttons(p.extra.library.as_ref()?,p.w,p.launcher_rows()).into_iter()
        .find(|(_,r)|x>=r.left && x<r.right && y>=r.top && y<r.bottom).map(|v|v.0)
}
fn destination(lib:&Library,w:i32,rows:usize,b:Button)->Option<String>{
    match b {
        Button::All=>Some(String::new()),
        Button::Tab(i)=>lib.tabs.get(i).cloned(),
        Button::Next=>{
            let last=buttons(lib,w,rows).into_iter().filter_map(|v|match v.0{Button::Tab(i)=>Some(i),_=>None}).last()?;
            lib.tabs.get((last+1)%lib.tabs.len()).cloned()
        }
        Button::Manage=>None
    }
}
pub(super) unsafe fn draw(c:&Canvas,dc:HDC,p:&Panel,fg:u32){
    let Some(lib)=&p.extra.library else{return};
    let mint=if fg>=0x808080{0xa3fbd1}else{0x07553d};
    for (button,r) in buttons(lib,p.w,p.launcher_rows()){
        if r.left==8 { c.pane(rect(7,r.top,p.w-7,r.bottom),9,ink(fg,14),ink(fg,44)); }
        let center=(r.left+r.right)/2;
        if r.left>8{c.pane(rect(r.left,r.top+7,r.left+1,r.bottom-7),0,0,ink(fg,49));}
        let name=match button{
            Button::All=>"",
            Button::Tab(i)=>&lib.tabs[i],
            Button::Next|Button::Manage=>{
                text_px(dc,if button==Button::Next{"»"}else{"+"},r,fg,23,true,true,false);
                continue;
            }
        };
        let on=lib.selected==name;
        let color=if on{mint}else{fg};
        if on{
            c.pane(r,7,ink(mint,18),0);
            c.pane(rect(r.left+4,r.bottom-3,r.right-4,r.bottom),1,ink(mint,255),0);
        }
        c.icon(brands::key(name),center-10,r.top+5,20,color);
        text_px(dc,short(name),rect(r.left+2,r.top+25,r.right-2,r.bottom-3),color,12,true,true,false);
    }
}
pub(super) unsafe fn badge(bits:*mut u32,w:i32,b:i32,p:&Panel,path:&Path,x:i32,y:i32){
    let Some(name)=p.extra.library.as_ref().and_then(|l|l.group(path)) else{return};
    let c=Canvas{bits,w,h:b};
    let n=(p.size/4).clamp(14,22);
    let (x,y)=(x+p.size-n,y+p.size-n);
    if y<p.grid_top() || y+n>b-5{return}
    c.pane(rect(x-2,y-2,x+n+2,y+n+2),6,ink(0x0c1216,242),ink(0xffffff,100));
    if x<0 || x+n>w{return}
    c.icon(brands::key(name),x,y,n,0xffffff);
}
fn select(s:&mut State,name:String){
    let Some(lib)=s.p.extra.library.as_mut() else{return};
    lib.selected=name;
    s.scroll=0;
    s.hot=-1;s.prev_hot=-1;
    s.glide=Default::default();
    (s.files,s.ok)=s.p.items();
    s.p.show_group(&mut s.files);
}
unsafe fn manage(h:HWND,mut lib:Library){
    let mut menu=flyout::Menu::default();
    menu.add(305,format!("Launcher rows ({})  ›",lib.row_count()),false);
    menu.add(301,"Add custom launcher…",false);
    if !lib.selected.is_empty(){menu.add(302,format!("Remove {} tab",short(&lib.selected)),false);}
    menu.divider();
    menu.add(303,"All games",lib.selected.is_empty());
    for (i,name) in lib.tabs.iter().enumerate(){menu.add_icon(1000+i as i32,name,name==&lib.selected,brands::key(name));}
    let missing:Vec<_>=catalog().tabs.into_iter().filter(|s|!lib.tabs.contains(s)).collect();
    if !missing.is_empty(){menu.add(304,"Restore a launcher…",false);}
    match tools::popup(h,menu){
        305=>{
            let mut m=flyout::Menu::default();
            for n in 1..=5 {
                let label=if n==1{"1 row".to_string()}else{format!("{n} rows")};
                m.add(400+n,label,n as usize==lib.row_count());
            }
            let n=tools::popup(h,m)-400;
            if !(1..=5).contains(&n){return}
            lib.rows=n as u8;
            state(h,|s|{
                let needed=HEADER+6+n*52+s.p.row().max(s.p.size)+16;
                if s.p.h<needed {
                    s.p.h=needed;
                    s.roll=Roll::new(needed);
                }
            });
        }
        301=>{
            let Some(name)=tools::input(h,"New launcher name","",&[]) else{return};
            if !lib.add(&name){alert(h,"Choose a unique name of 1–40 characters. Each fence holds up to 64 tabs.");return}
            lib.selected=name.trim().into();
        }
        302=>{
            if !tools::confirm(h,"Remove this tab? Its games will stay in All."){return}
            lib.remove(&lib.selected.clone());
        }
        303=>lib.selected.clear(),
        304=>{
            let mut m=flyout::Menu::default();
            for(i,name)in missing.iter().enumerate(){m.add_icon(1000+i as i32,name,false,brands::key(name));}
            let Some(name)=missing.get((tools::popup(h,m)-1000) as usize) else{return};
            if !lib.add(name){alert(h,"Remove a launcher before adding another.");return}
            lib.selected=name.clone();
        }
        k if k>=1000 && (k-1000) < lib.tabs.len() as i32=>lib.selected=lib.tabs[(k-1000) as usize].clone(),
        _=>return
    }
    state(h,|s|{
        let name=lib.selected.clone();
        s.p.extra.library=Some(lib);
        select(s,name);
    });
    apply(h);
    save();
}
pub(super) unsafe fn click(h:HWND,x:i32,y:i32)->bool{
    let Some(b)=state(h,|s|at(&s.p,x,y)) else{return false};
    if b==Button::Manage{
        state(h,|s|s.busy=true);
        let lib=state(h,|s|s.p.extra.library.clone().unwrap());
        manage(h,lib);
        state(h,|s|s.busy=false);
    }else{
        state(h,|s|{
            if let Some(name)=destination(s.p.extra.library.as_ref().unwrap(),s.p.w,s.p.launcher_rows(),b){select(s,name);}
        });
        persist(&[],false);
    }
    InvalidateRect(h,null(),0);
    true
}
#[derive(Default)]
pub(super) struct Hover {
    start: Option<(String,i32)>,
    waiting:Option<(Button,u64)>,
}
impl Hover{
    fn ready(&mut self,b:Option<Button>,now:u64)->bool{
        let Some(b)=b else{self.waiting=None;return false};
        match self.waiting{
            Some((prev,at)) if prev==b && now.saturating_sub(at)<350=>false,
            Some((prev,_)) if prev==b=>{self.waiting=None;true}
            _=>{self.waiting=Some((b,now));false}
        }
    }
}
pub(super) unsafe fn hover_tab(h:HWND,pt:POINT) {
    if h.is_null() || IsWindow(h)==0 || !state(h,|s|s.p.extra.library.is_some() && !s.p.extra.locked){return}
    let mut q=pt;
    ScreenToClient(h,&mut q);
    let (x,y)=stack::coords(h,q.x,q.y);
    let changed=state(h,|s|{
        let b=at(&s.p,x,y);
        if !s.shelf.ready(b,GetTickCount64()){return false}
        let lib=s.p.extra.library.as_ref().unwrap();
        let Some(name)=destination(lib,s.p.w,s.p.launcher_rows(),b.unwrap())else{return false};
        if name==lib.selected{return false}
        s.shelf.start.get_or_insert_with(||(lib.selected.clone(),s.scroll));
        select(s,name);
        true
    });
    if changed{InvalidateRect(h,null(),0);}
}
pub(super) unsafe fn end_hover(h:HWND,commit:bool){
    if h.is_null() || IsWindow(h)==0{return}
    let repaint=state(h,|s|{
        let hover=std::mem::take(&mut s.shelf);
        if !commit{
            if let Some((name,scroll))=hover.start{
                select(s,name);s.scroll=scroll;return true
            }
        }
        false
    });
    if repaint{InvalidateRect(h,null(),0);}
}
pub(super) fn landing(s:&mut State,x:i32,y:i32){
    if let Some(b @ (Button::Tab(_)|Button::All))=at(&s.p,x,y){
        let lib=s.p.extra.library.as_ref().unwrap();
        if let Some(name)=destination(lib,s.p.w,s.p.launcher_rows(),b){
            if name!=lib.selected{select(s,name);}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_requested_launchers_and_old_catalog_are_reachable(){
        let mut p=Panel::default();
        let lib=catalog();
        for name in ["Steam","Epic Games","GOG Galaxy","Xbox","Amazon Games","itch.io",
            "Humble App","Blizzard Battle.net","EA app","Ubisoft Connect","Rockstar Games",
            "Riot Client","Call of Duty HQ","HoYoPlay","REDlauncher","Wargaming Game Center",
            "Arc","Glyph","IndieGala"]{
            assert!(lib.tabs.iter().any(|s|s==name),"{name}");
        }
        assert_eq!(lib.tabs.len(),games::APPS.len());
        p.h=640;
        for rows in 1..=5 {
            for w in [255,320,472,1024,6000]{
                p.w=w;
                let mut l=lib.clone();
                l.rows=rows as u8;
                let mut seen=std::collections::HashSet::new();
                for _ in 0..lib.tabs.len(){
                    p.extra.library=Some(l.clone());
                    for (button,r) in buttons(&l,w,rows){
                        assert!(r.left>=0 && r.right<=w && r.right>r.left);
                        assert_eq!(at(&p,(r.left+r.right)/2,r.top+1),Some(button));
                        if let Button::Tab(i)=button{seen.insert(i);}
                    }
                    if seen.len()==lib.tabs.len(){break}
                    l.selected=destination(&l,w,rows,Button::Next).unwrap();
                }
                assert_eq!(seen.len(),lib.tabs.len());
            }
        }
    }

    #[test]
    fn rows_round_trip_and_fit_the_active_page(){
        let mut p=Panel::default();
        let mut lib:Library=serde_json::from_str("{}").unwrap();
        assert_eq!(lib.row_count(),1);
        lib.rows=5;
        p.extra.library=Some(serde_json::from_str(&serde_json::to_string(&lib).unwrap()).unwrap());
        p.h=640;
        assert_eq!(p.grid_top(),HEADER+266);
        p.h=164;
        assert_eq!(p.launcher_rows(),1);
        p.h=640;
        assert_eq!(p.launcher_rows(),5);
    }
    #[test]
    fn hover_waits_then_drop_overrides_detection_without_changing_target(){
        let mut p=Panel::default();
        p.extra.library=Some(catalog());
        let path=PathBuf::from("my game.url");
        p.pins.push(path.clone());
        assign(&mut p,&path,detect("steam://rungameid/123"));
        let mut hover=Hover::default();
        let b=Button::Tab(0);
        assert!(!hover.ready(Some(b),1));
        assert!(!hover.ready(None,330));
        assert!(!hover.ready(Some(b),345));
        assert!(!hover.ready(Some(b),694));
        assert!(hover.ready(Some(b),695));
        let l=p.extra.library.as_mut().unwrap();
        l.selected=destination(l,472,1,b).unwrap();
        assert_eq!(l.group(&path),Some("Steam"));
        assign(&mut p,&path,Some("Steam"));
        let l=p.extra.library.as_ref().unwrap();
        assert_eq!(l.group(&path),Some("Epic Games"));
        assert_eq!(l.groups.len(),1);
        assert_eq!(p.pins,vec![path]);
        assert_eq!(detect("com.epicgames.launcher://apps/123"),Some("Epic Games"));
        assert_eq!(detect("https://example.org"),None);
    }
}
