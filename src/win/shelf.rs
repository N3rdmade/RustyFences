use super::*;
use crate::library::Library;
use loot_widget::{ink, text_px, Canvas};
use std::path::Path;
use desktop::games;
#[path="gamepad_menu.rs"]
mod manager;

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
    let visible:Vec<_>=lib.tabs.iter().enumerate().filter_map(|(i,n)|
        (!lib.hidden.contains(n)).then_some(i)).collect();
    if visible.is_empty() && lib.hide_all_tab {
        return vec![(Button::Manage,rect(8,HEADER+3,w-8,HEADER+53))];
    }
    // Count All as one grid cell. Reserve the same space for controls
    // on every row so the column edges stay identical for hits and paint.
    let all=usize::from(!lib.hide_all_tab);
    let total=visible.len()+all;
    let rows=rows.clamp(1,total);
    let fit=|right:i32|((right-8)/68).clamp(2,11) as usize;
    let next=total>fit(w-43)*rows;
    let right=if next{w-77}else{w-43};
    let cols=total.div_ceil(rows).min(fit(right));
    let capacity=(cols*rows-all).max(1); // Only All may be visible.
    let selected=visible.iter().position(|&i|lib.tabs[i]==lib.selected).unwrap_or(0);
    let mut index=selected/capacity*capacity;
    let cells=(visible.len()-index).min(capacity)+all;
    let edge=|i:usize|8+(right-8)*i as i32/cols as i32;
    let mut out=Vec::with_capacity(cells+2);
    for row in 0..rows {
        let first=row==0;
        let count=cells/rows+usize::from(row<cells%rows);
        if count==0 {break}
        let top=HEADER+3+row as i32*52;
        for i in 0..count {
            let key=if first && i<all{Button::All}else{
                index+=1;
                Button::Tab(visible[index-1])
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
        Button::All=>(!lib.hide_all_tab).then(String::new),
        Button::Tab(i)=>lib.tabs.get(i).filter(|s|!lib.hidden.contains(*s)).cloned(),
        Button::Next=>{
            let last=buttons(lib,w,rows).into_iter().filter_map(|v|match v.0{Button::Tab(i)=>Some(i),_=>None}).last()?;
            lib.tabs[last+1..].iter().chain(&lib.tabs[..=last])
                .find(|name|!lib.hidden.contains(*name)).cloned()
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
                if button==Button::Manage && r.left==8 {
                    text_px(dc,"+  Manage launchers",r,mint,15,true,true,false);
                }else{
                    text_px(dc,if button==Button::Next{"»"}else{"+"},r,fg,23,true,true,false);
                }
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
    lib.reconcile_selection();
    s.scroll=0;
    s.hot=-1;s.prev_hot=-1;
    s.glide=Default::default();
    (s.files,s.ok)=s.p.items();
    s.p.show_group(&mut s.files);
}
// The launch target is independent of a game's pin. Never infer it from a game
// or interpret a custom group name as an executable or protocol.
fn target_name(p:&Panel,x:i32,y:i32)->Option<String>{
    let Button::Tab(i)=at(p,x,y)? else{return None};
    let lib=p.extra.library.as_ref()?;
    // The first click must have selected this same tab.
    lib.tabs.get(i).filter(|name|**name==lib.selected).cloned()
}

unsafe fn open_launcher(h:HWND,name:&str){
    let saved=state(h,|s|s.p.extra.library.as_ref()?.launchers.get(name).cloned());
    if let Some(file)=saved.as_ref().filter(|p|games::usable_launcher(p)){
        launch(h,file.clone());
        return
    }
    if saved.is_none() {
        if name.eq_ignore_ascii_case("Xbox") && games::open_xbox(h){return}
        if let Some(file)=games::installed(name){
            launch(h,file);
            return
        }
    }
    let msg=format!("Choose the app or shortcut for {name}? Rusty•Gamepad will remember it for this fence.");
    if !tools::confirm(h,&msg){return}
    if let Some(file)=games::choose_app(h) {
        if IsWindow(h)==0{return}
        state(h,|s|{
            if let Some(lib)=&mut s.p.extra.library {
                lib.launchers.insert(name.to_owned(),file.clone());
            }
        });
        save();
        launch(h,file);
    }
}

pub(super) unsafe fn double_click(h:HWND,x:i32,y:i32)->bool{
    let Some(name)=state(h,|s|target_name(&s.p,x,y)) else{return false};
    state(h,|s|s.busy=true);
    open_launcher(h,&name);
    if IsWindow(h)!=0 {state(h,|s|s.busy=false);}
    true
}

unsafe fn manage(h:HWND,lib:Library){
    let Some((updated,open))=manager::show(h,lib) else{return};
    if IsWindow(h)==0{return}
    state(h,|s|{
        let name=updated.selected.clone();
        let grow=s.p.extra.library.as_ref().is_some_and(|old|old.row_count()!=updated.row_count()
            || old.used_rows()<updated.used_rows());
        if grow {
            let needed=HEADER+6+updated.used_rows() as i32*52+s.p.row().max(s.p.size)+16;
            if s.p.h<needed {
                s.p.h=needed;
                s.roll=Roll::new(needed);
            }
        }
        s.p.extra.library=Some(updated);
        select(s,name);
    });
    apply(h);
    save();
    if let Some(name)=open {open_launcher(h,&name);}
}
pub(super) unsafe fn click(h:HWND,x:i32,y:i32)->bool{
    let Some(b)=state(h,|s|at(&s.p,x,y)) else{return false};
    if b==Button::Manage{
        state(h,|s|s.busy=true);
        let lib=state(h,|s|s.p.extra.library.clone().unwrap());
        manage(h,lib);
        if IsWindow(h)==0{return true}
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
        for hide_all_tab in [false,true] {
            for rows in 1..=5 {
                for w in [255,320,472,1024,6000]{
                    p.w=w;
                    let mut l=lib.clone();
                    l.rows=rows as u8;
                    l.hide_all_tab=hide_all_tab;
                    l.reconcile_selection();
                    let mut seen=std::collections::HashSet::new();
                    for _ in 0..lib.tabs.len(){
                        p.extra.library=Some(l.clone());
                        let targets=buttons(&l,w,rows);
                        assert_eq!(targets.iter().any(|v|v.0==Button::All),!hide_all_tab);
                        assert_eq!(destination(&l,w,rows,Button::All).is_none(),hide_all_tab);
                        for (button,r) in targets{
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
    }

    #[test]
    fn two_rows_balance_twelve_launchers_with_or_without_all(){
        let mut p=Panel::default();
        p.w=966;p.h=640;
        let mut lib=catalog();
        lib.rows=2;
        for n in lib.tabs.clone(){
            if !["Epic Games","Steam","Xbox","Gale","Blizzard Battle.net","Vortex",
                "Ubisoft Connect","Rockstar Games","Riot Client","CurseForge","EA Origin","Modrinth App"]
                .contains(&n.as_str()) {lib.show(&n,false);}
        }
        for hide in [false,true]{
            lib.hide_all_tab=hide;
            lib.reconcile_selection();
            p.extra.library=Some(lib.clone());
            let mut lines=[vec![],vec![]];
            for (b,r) in buttons(&lib,p.w,p.launcher_rows()){
                assert_ne!(b,Button::Next);
                if b==Button::Manage{continue}
                let row=((r.top-HEADER-3)/52) as usize;
                lines[row].push((r.left,r.right));
                assert_eq!(at(&p,r.left,r.top),Some(b));
                assert_eq!(at(&p,r.right-1,r.bottom-1),Some(b));
                if let Button::Tab(i)=b{
                    p.extra.library.as_mut().unwrap().selected=lib.tabs[i].clone();
                    assert_eq!(target_name(&p,(r.left+r.right)/2,r.top+10).as_ref(),Some(&lib.tabs[i]));
                }
            }
            assert_eq!(lines[0].len(),if hide{6}else{7});
            assert_eq!(lines[1],lines[0][..6]);
            assert_eq!(at(&p,lines[1][5].1,HEADER+64),None);
        }
    }

    #[test]
    fn disabling_all_frees_one_more_slot_on_a_full_page(){
        let mut lib=catalog();
        let count=|lib:&Library|buttons(lib,320,2).iter().filter(|(b,_)|matches!(b,Button::Tab(_))).count();
        let before=count(&lib);
        lib.hide_all_tab=true;
        lib.reconcile_selection();
        assert_eq!(count(&lib),before+1);
    }

    #[test]
    fn shared_columns_stay_aligned_through_paging_and_resizing(){
        for w in [255,320,475,966,1600]{
            for rows in 1..=5{
                for hide in [false,true]{
                    let mut lib=catalog();
                    lib.rows=rows as u8;
                    lib.hide_all_tab=hide;
                    lib.reconcile_selection();
                    let mut edges=Vec::new();
                    let mut shown=0;
                    while shown<lib.tabs.len(){
                        let mut counts=vec![0;rows];
                        let mut more=false;
                        let start=shown;
                        for (b,r) in buttons(&lib,w,rows){
                            match b{
                                Button::Next=>{more=true;continue}
                                Button::Manage=>continue,
                                Button::Tab(i)=>{assert_eq!(i,shown);shown+=1;}
                                Button::All=>{}
                            }
                            let row=((r.top-HEADER-3)/52) as usize;
                            let col=counts[row];
                            if col==edges.len(){edges.push((r.left,r.right));}
                            assert_eq!(edges[col],(r.left,r.right));
                            assert!(((r.right-r.left)-(edges[0].1-edges[0].0)).abs()<=1);
                            counts[row]+=1;
                        }
                        assert!(shown>start);
                        assert!(counts.windows(2).all(|v|v[0]>=v[1] && v[0]-v[1]<=1));
                        if shown<lib.tabs.len(){
                            assert!(more);
                            lib.selected=destination(&lib,w,rows,Button::Next).unwrap();
                        }
                    }
                    assert_eq!(destination(&lib,w,rows,Button::Next).unwrap(),lib.tabs[0]);
                }
            }
        }
    }

    #[test]
    fn rows_round_trip_and_fit_the_active_page(){
        let mut p=Panel::default();
        let mut lib:Library=serde_json::from_str("{}").unwrap();
        assert_eq!(lib.row_count(),1);
        lib=catalog();
        lib.rows=5;
        p.extra.library=Some(serde_json::from_str(&serde_json::to_string(&lib).unwrap()).unwrap());
        p.h=640;p.w=320;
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

#[test]
fn paging_and_launching_skip_hidden_tabs_and_controls(){
    let mut p=Panel::default();
    p.w=255;
    p.h=610;
    let mut lib=catalog();
    lib.rows=3;
    for (i,name) in lib.tabs.clone().iter().enumerate(){
        if i%2==0{lib.show(name,false);}
    }
    let mut reached=std::collections::HashSet::new();
    for _ in 0..lib.tabs.len() {
        p.extra.library=Some(lib.clone());
        let rows=p.launcher_rows();
        for (b,r) in buttons(&lib,p.w,rows){
            let x=(r.left+r.right)/2;
            let y=r.bottom-10;
            assert_eq!(at(&p,x,y),Some(b));
            if let Button::Tab(i)=b {
                assert!(lib.visible(&lib.tabs[i]));
                p.extra.library.as_mut().unwrap().selected=lib.tabs[i].clone();
                assert_eq!(target_name(&p,x,y),Some(lib.tabs[i].clone()));
                reached.insert(i);
            }else{assert_eq!(target_name(&p,x,y),None);}
        }
        if reached.len()==lib.tabs.len()/2{break}
        lib.selected=destination(&lib,p.w,rows,Button::Next).unwrap();
    }
    assert_eq!(reached.len(),lib.tabs.len()/2);
    for n in lib.tabs.clone(){lib.show(&n,false);}
    p.extra.library=Some(lib.clone());
    assert_eq!(p.launcher_rows(),1);
    let controls:Vec<_>=buttons(&lib,p.w,1).iter().map(|v|v.0).collect();
    assert_eq!(controls,[Button::All,Button::Manage]);
    assert!(destination(&lib,p.w,1,Button::Next).is_none());
}

#[test]
fn first_slot_opens_and_accepts_drops_when_all_is_off(){
    let mut p=Panel::default();
    let mut lib=catalog();
    lib.hide_all_tab=true;
    lib.show("Epic Games",false);
    assert_eq!(lib.selected,"Steam");
    p.extra.library=Some(lib);
    let (x,y)=(20,HEADER+33);
    assert_eq!(at(&p,x,y),Some(Button::Tab(1)));
    assert_eq!(target_name(&p,x,y).as_deref(),Some("Steam"));
    let path=Path::new("game.url");
    assign(&mut p,path,Some("Epic Games"));
    let lib=p.extra.library.as_mut().unwrap();
    assert_eq!(lib.group(path),Some("Steam"));
    for n in lib.tabs.clone(){lib.show(&n,false);}
    let targets=buttons(lib,320,1);
    assert_eq!(targets.len(),1);
    assert_eq!(targets[0].0,Button::Manage);
    assert_eq!(at(&p,x,y),Some(Button::Manage));
    assert_eq!(target_name(&p,x,y),None);
}
