// Launcher settings work on a draft. Only Apply or opening a launcher commits it.
use super::*;

const WIDTH:i32=394;
const TOP:i32=138;
const ROW:i32=35;
const FOOT:i32=143;
const BASE:u32=0x121b23;
const WELL:u32=0x202e39;
const TEXT:u32=0xf4f7fa;
const DIM:u32=0xadc0cb;
const MINT:u32=0x96f3cb;

#[derive(PartialEq,Eq,Clone,Copy,Debug)]
enum Hit {
    Add, Visibility, IncludeAll, Name(usize), Toggle(usize), More(usize),
    Track, Rows(u8), HideExtensions, Cancel, Apply,
}
struct View {
    lib:Library,
    query:String,
    hidden_view:bool,
    hide_extensions:bool,
    total:usize,
    names:Vec<String>,
    first:usize,
    lines:usize,
    hot:Option<Hit>,
    drag:Option<(usize,i32,i32)>,
    drop_at:Option<usize>,
}
impl View {
    fn new(lib:Library,lines:usize)->Self{
        let mut v=Self{lib,query:String::new(),hidden_view:false,hide_extensions:false,total:0,names:vec![],first:0,lines,hot:None,drag:None,drop_at:None};
        v.rebuild();
        if v.total==0 {v.flip_view();}
        v
    }
    fn bottom(&self)->i32{TOP+self.lines as i32*ROW}
    fn height(&self)->i32{self.bottom()+FOOT}
    fn limit(&self)->usize{self.names.len().saturating_sub(self.lines)}
    fn rebuild(&mut self){
        let mut names=self.lib.tabs.clone();
        for n in catalog().tabs {
            if !names.iter().any(|s|s.eq_ignore_ascii_case(&n)){names.push(n);}
        }
        names.retain(|n|self.lib.visible(n)!=self.hidden_view);
        self.total=names.len();
        let q=self.query.trim().to_lowercase();
        names.retain(|n|{
            let alias=match n.as_str(){
                "Xbox"=>"microsoft store","Blizzard Battle.net"=>"battlenet",
                "Amazon Games"=>"prime gaming","EA app"=>"electronic arts",_=>""
            };
            q.is_empty() || n.to_lowercase().contains(&q) ||
                short(n).to_lowercase().contains(&q) || alias.contains(&q)
        });
        if self.hidden_view {names.sort_by_cached_key(|s|s.to_lowercase());}
        self.names=names;
        self.first=self.first.min(self.limit());
        self.hot=None;
    }
    fn reorder(&mut self,from:usize,to:usize){
        if self.hidden_view || from==to || from>=self.names.len() || to>=self.names.len(){return}
        // Only rewrite slots in this search, leaving hidden and unmatched tabs in place.
        let mut slots=self.lib.tabs.iter_mut().filter(|n|self.names.contains(n)).collect::<Vec<_>>();
        if slots.len()!=self.names.len(){return}
        let moved=self.names.remove(from);
        self.names.insert(to,moved);
        for (slot,name) in slots.drain(..).zip(&self.names){slot.clone_from(name);}
        self.hot=None;
    }
    fn flip_view(&mut self) {
        self.hidden_view=!self.hidden_view;
        self.first=0;
        self.rebuild();
    }
    fn flip_all_tab(&mut self) {
        self.lib.hide_all_tab=!self.lib.hide_all_tab;
        self.lib.reconcile_selection();
    }
    fn toggle(&mut self,i:usize)->bool{
        let ok=self.lib.show(&self.names[i],self.hidden_view);
        self.rebuild();
        ok
    }
    fn hit(&self,x:i32,y:i32)->Option<Hit>{
        if !(12..WIDTH-10).contains(&x){return None}
        if (9..43).contains(&y) && x>=273{return Some(Hit::Add)}
        if (90..129).contains(&y) {
            if (16..118).contains(&x){return Some(Hit::Visibility)}
            if (219..378).contains(&x){return Some(Hit::IncludeAll)}
        }
        if (TOP..self.bottom()).contains(&y){
            if x>=372 && self.limit()>0{return Some(Hit::Track)}
            let i=self.first+((y-TOP)/ROW) as usize;
            if i>=self.names.len(){return None}
            return Some(if x>=324{Hit::Toggle(i)}else if x>=282{Hit::More(i)}else{Hit::Name(i)})
        }
        let dy=y-self.bottom();
        if (7..39).contains(&dy) && (211..376).contains(&x){
            return Some(Hit::Rows(((x-211)/33+1) as u8))
        }
        if (44..79).contains(&dy) && (16..378).contains(&x){return Some(Hit::HideExtensions)}
        if (85..118).contains(&dy){
            if x>=290{return Some(Hit::Apply)}
            if x>=211{return Some(Hit::Cancel)}
        }
        None
    }
}

unsafe fn draw(v:&View,dc:HDC,c:&Canvas){
    let text=|s:&str,r:RECT,color:u32,size:i32,bold:bool,center:bool|{
        text_px(dc,s,r,color,size,bold,center,false);
    };
    let switch=|x:i32,y:i32,on:bool|{
        let track=if on{MINT}else{0x485763};
        c.pane(rect(x,y,x+38,y+20),10,ink(track,255),ink(track,255));
        let knob=if on{0x163c30}else{0xdbe1e5};
        let left=x+if on{21}else{3};
        c.pane(rect(left,y+3,left+14,y+17),7,ink(knob,255),ink(knob,255));
    };
    let chip=|s:&str,r:RECT,on:bool,hit:Hit|{
        if on || v.hot==Some(hit){
            c.pane(r,7,ink(if on{MINT}else{0x334856},255),0);
        }
        text(s,r,if on{0x0c2822}else{TEXT},14,true,true);
    };
    fill(dc,rect(0,0,WIDTH,v.height()),BASE);
    c.pane(rect(0,0,WIDTH,v.height()),13,0,ink(0x495968,240));
    c.icon("games",17,14,24,MINT);
    text("Launchers",rect(51,6,201,45),TEXT,20,true,false);
    let count=if v.hidden_view{"hidden"}else{"visible"};
    text(&format!("{} {count}",v.total),rect(170,9,273,45),DIM,13,false,false);
    chip("+ Add custom",rect(273,10,379,42),false,Hit::Add);
    c.pane(rect(16,48,378,81),8,ink(WELL,255),ink(0x4c6571,255));
    c.pane(rect(16,90,378,129),8,ink(WELL,255),ink(WELL,255));
    let eye=if v.hidden_view{"eye-off"}else{"eye"};
    let eye_color=if v.hidden_view{MINT}else{0x0c2822};
    let eye_bg=if v.hidden_view{WELL}else if v.hot==Some(Hit::Visibility){0xb5ffdd}else{MINT};
    c.pane(rect(23,96,113,123),8,ink(eye_bg,255),ink(MINT,255));
    c.icon(eye,34,101,17,eye_color);
    text(if v.hidden_view{"Hidden"}else{"Visible"},rect(55,96,109,123),eye_color,13,true,true);
    text("Include “All” tab",rect(221,90,331,129),if v.hot==Some(Hit::IncludeAll){MINT}else{TEXT},14,false,true);
    switch(335,99,!v.lib.hide_all_tab);
    if v.names.is_empty(){
        let hint=match (v.hidden_view,v.total) {
            (true,0)=>"No hidden launchers",
            (false,0)=>"Click Visible to see hidden launchers",
            (true,_)=>"No hidden launchers match your search",
            (false,_)=>"No visible launchers match your search",
        };
        text(hint,rect(16,TOP,378,v.bottom()),DIM,15,false,true);
    }
    for (row,(i,name)) in v.names.iter().enumerate().skip(v.first).take(v.lines).enumerate(){
        let y=TOP+row as i32*ROW;
        let on=v.lib.visible(name);
        let active=&v.lib.selected==name;
        let hot=matches!(v.hot,Some(Hit::Name(j)|Hit::More(j)|Hit::Toggle(j)) if i==j);
        if active || hot {
            c.pane(rect(13,y+1,369,y+ROW-1),7,ink(if active{0x20443e}else{WELL},255),0);
        }
        launcher_icon(c,&v.lib,name,23,y+8,20,TEXT);
        if let (Some((from,_,_)),Some(to))=(v.drag,v.drop_at){
            if to==i && from!=to {
                let edge=if from<to{y+ROW-2}else{y};
                c.pane(rect(16,edge,368,edge+2),1,ink(MINT,255),0);
            }
        }
        text(name,rect(55,y,281,y+ROW),if active{MINT}else if on{TEXT}else{DIM},15,active,false);
        chip("•••",rect(286,y+3,321,y+ROW-3),false,Hit::More(i));
        switch(332,y+8,on);
    }
    let y=v.bottom();
    if v.limit()>0{
        let len=((y-TOP)*v.lines as i32/v.names.len() as i32).max(18);
        let pos=TOP+(y-TOP-len)*v.first as i32/v.limit() as i32;
        c.pane(rect(374,TOP,378,y),2,ink(WELL,255),0);
        c.pane(rect(373,pos,379,pos+len),3,ink(0x849eaa,255),0);
    }
    fill(dc,rect(16,y+1,378,y+2),0x374653);
    text("Launcher rows",rect(18,y+5,204,y+42),TEXT,14,true,false);
    for i in 1..=5u8{
        let x=211+33*(i as i32-1);
        chip(&i.to_string(),rect(x,y+8,x+30,y+38),v.lib.row_count()==i as usize,Hit::Rows(i));
    }
    if v.hot==Some(Hit::HideExtensions){
        c.pane(rect(16,y+44,378,y+79),7,ink(WELL,255),0);
    }
    text("Hide extensions",rect(18,y+44,312,y+79),TEXT,14,true,false);
    switch(335,y+51,v.hide_extensions);
    let y=y+35;
    text(if v.hidden_view{"Double-click a name to launch"}else{"Drag to sort · Double-click to open"},rect(17,y+48,211,y+84),DIM,12,false,false);
    chip("Cancel",rect(211,y+50,286,y+83),false,Hit::Cancel);
    chip("Apply",rect(290,y+50,378,y+83),true,Hit::Apply);
}

unsafe fn paint(win:HWND,v:&View){
    let mut ps=zeroed();
    let out=BeginPaint(win,&mut ps);
    let dc=CreateCompatibleDC(out);
    let mut info:BITMAPINFO=zeroed();
    info.bmiHeader.biSize=size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth=WIDTH;
    info.bmiHeader.biHeight= -v.height();
    info.bmiHeader.biPlanes=1;
    info.bmiHeader.biBitCount=32;
    let mut bits=nil();
    let bmp=CreateDIBSection(dc,&info,DIB_RGB_COLORS,&mut bits,nil(),0);
    if !bmp.is_null(){
        let old=SelectObject(dc,bmp);
        draw(v,dc,&Canvas{bits:bits.cast(),w:WIDTH,h:v.height()});
        BitBlt(out,0,0,WIDTH,v.height(),dc,0,0,SRCCOPY);
        SelectObject(dc,old);
        DeleteObject(bmp);
    }
    DeleteDC(dc);
    EndPaint(win,&ps);
}

unsafe extern "system" fn proc(win:HWND,msg:u32,w:usize,l:isize)->isize{
    match msg {
        WM_CTLCOLOREDIT=>{
            let dc=w as HDC;
            SetTextColor(dc,rgb(TEXT));
            SetBkColor(dc,rgb(WELL));
            SetDCBrushColor(dc,rgb(WELL));
            return GetStockObject(DC_BRUSH) as isize
        }
        WM_ERASEBKGND=>return 1,
        WM_PAINT=>{
            let ptr=GetWindowLongPtrW(win,GWLP_USERDATA) as *const View;
            if !ptr.is_null(){paint(win,&*ptr);return 0}
        }
        WM_CLOSE=>{ShowWindow(win,SW_HIDE);return 0}
        _=>{}
    }
    DefWindowProcW(win,msg,w,l)
}

pub(super) unsafe fn show(owner:HWND,lib:Library,hide_extensions:bool)->Option<(Library,Option<String>,bool)>{
    let mut pt=zeroed();
    GetCursorPos(&mut pt);
    let area=work(&rect(pt.x,pt.y,pt.x+1,pt.y+1));
    let lines=((area.3-area.1-TOP-FOOT-16)/ROW).clamp(2,8);
    let mut v=View::new(lib,lines as usize);
    v.hide_extensions=hide_extensions;
    let class=wide("RustyGamepadLaunchers");
    let mut wc:WNDCLASSW=zeroed();
    wc.lpszClassName=class.as_ptr();
    wc.lpfnWndProc=Some(proc);
    wc.hInstance=GetModuleHandleW(null());
    wc.hCursor=LoadCursorW(nil(),IDC_ARROW);
    wc.style=CS_DBLCLKS;
    RegisterClassW(&wc);
    let x=(pt.x-WIDTH+32).min(area.2-WIDTH).max(area.0);
    let y=(pt.y+8).min(area.3-v.height()).max(area.1);
    let win=CreateWindowExW(WS_EX_TOOLWINDOW|WS_EX_TOPMOST,class.as_ptr(),
        wide("Rusty•Gamepad launchers").as_ptr(),WS_POPUP|WS_CLIPCHILDREN,
        x,y,WIDTH,v.height(),owner,nil(),wc.hInstance,nil());
    if win.is_null(){return None}
    // The message loop owns the draft. WM_PAINT only reads it on this UI thread.
    SetWindowLongPtrW(win,GWLP_USERDATA,std::ptr::addr_of!(v) as isize);
    let round=CreateRoundRectRgn(0,0,WIDTH+1,v.height()+1,24,24);
    if SetWindowRgn(win,round,0)==0{DeleteObject(round);}
    let edit=CreateWindowExW(0,wide("EDIT").as_ptr(),null(),WS_CHILD|WS_VISIBLE|ES_AUTOHSCROLL as u32,
        27,55,338,21,win,nil(),wc.hInstance,nil());
    if edit.is_null(){DestroyWindow(win);return None}
    let font=CreateFontW(-15,0,0,0,400,0,0,0,1,0,0,4,0,wide("Segoe UI").as_ptr());
    SendMessageW(edit,WM_SETFONT,font as usize,1);
    SendMessageW(edit,0x1501,1,wide("Search launchers…").as_ptr() as isize);
    SendMessageW(edit,0xc5,100,0); // EM_SETLIMITTEXT
    ShowWindow(win,SW_SHOW);
    SetForegroundWindow(win);
    SetFocus(edit);
    let mut msg:MSG=zeroed();
    let mut open=None;
    let mut last_name=None;
    let commit=loop{
        if IsWindowVisible(win)==0 || GetForegroundWindow()!=win {break false}
        let ok=GetMessageW(&mut msg,nil(),0,0);
        if ok<=0 {
            if ok==0{PostQuitMessage(msg.wParam as i32);}
            break false
        }
        let local=msg.hwnd==win || msg.hwnd==edit;
        if !local && matches!(msg.message,WM_LBUTTONDOWN|WM_RBUTTONDOWN|WM_NCLBUTTONDOWN){break false}
        let x=msg.lParam as i16 as i32;
        let y=(msg.lParam>>16) as i16 as i32;
        let hit=v.hit(x,y);
        let mut refresh=true;
        if local && msg.message==WM_KEYDOWN && msg.wParam==VK_ESCAPE as usize {break false}
        if local && msg.message==WM_KEYDOWN && msg.wParam==VK_RETURN as usize {
            if !v.query.trim().is_empty(){
                if let Some(n)=v.names.iter().find(|n|v.lib.visible(n)){v.lib.selected=n.clone();}
            }
            break true
        }
        if v.drag.is_some() && GetCapture()!=win {
            v.drag=None;
            v.drop_at=None;
            last_name=None;
            InvalidateRect(win,null(),0);
        }
        if msg.hwnd==win && msg.message==WM_LBUTTONUP && v.drag.is_some(){
            let (from,_,_)=v.drag.take().unwrap();
            ReleaseCapture();
            if v.drop_at.take().is_some(){
                last_name=None;
                if (12..372).contains(&x) && (TOP..v.bottom()).contains(&y){
                    v.reorder(from,v.first+((y-TOP)/ROW) as usize);
                }
            }else{
                v.lib.selected=v.names[from].clone();
            }
        } else if local && msg.message==WM_MOUSEWHEEL {
            let delta=(msg.wParam>>16) as i16;
            if delta>0{v.first=v.first.saturating_sub(2);}
            if delta<0{v.first=(v.first+2).min(v.limit());}
            v.hot=None;
            last_name=None;
        } else if msg.hwnd==win && msg.message==WM_MOUSEMOVE {
            if let Some((_,sx,sy))=v.drag {
                if v.drop_at.is_some() || (x-sx).abs()>=5 || (y-sy).abs()>=5 {
                    last_name=None;
                    let row=((y-TOP).max(0)/ROW).min(v.lines as i32-1);
                    v.drop_at=Some(v.first+row as usize);
                    InvalidateRect(win,null(),0);
                }
            }
            if v.hot==hit{continue}
            v.hot=hit;
        } else if msg.hwnd==win && matches!(msg.message,WM_LBUTTONDOWN|WM_LBUTTONDBLCLK) {
            let previous=last_name.take();
            if msg.message==WM_LBUTTONDBLCLK {
                if let Some(Hit::Name(i))=hit {
                    if previous.as_ref()==Some(&v.names[i]){
                        open=Some(v.names[i].clone());
                        break true
                    }
                }
                continue
            }
            match hit{
                Some(Hit::Apply)=>break true,
                Some(Hit::Cancel)=>break false,
                Some(Hit::Rows(n))=>v.lib.rows=n,
                Some(Hit::HideExtensions)=>v.hide_extensions=!v.hide_extensions,
                Some(Hit::Visibility)=>v.flip_view(),
                Some(Hit::IncludeAll)=>v.flip_all_tab(),
                Some(Hit::Name(i))=>{
                    let n=v.names[i].clone();
                    if v.lib.visible(&n){
                        v.drag=Some((i,x,y));
                        SetCapture(win);
                    }
                    last_name=Some(n);
                }
                Some(Hit::Toggle(i))=>{
                    if !v.toggle(i){alert(win,"This fence holds 64 launchers. Remove a custom launcher to restore another.");}
                }
                Some(Hit::Track)=>{
                    v.first=(((y-TOP) as usize*v.names.len()/((v.bottom()-TOP) as usize))
                        .saturating_sub(v.lines/2)).min(v.limit());
                    v.hot=None;
                }
                Some(Hit::Add)=>{
                    if let Some(input)=tools::input(win,"New launcher name","",&[]){
                        let name=input.trim();
                        if catalog().tabs.iter().any(|n|n.eq_ignore_ascii_case(name)) || !v.lib.add(name) {
                            alert(win,"Choose a unique name of 1–40 characters. Use Hidden to restore a built-in launcher.");
                        }else{
                            v.lib.selected=name.into();
                            v.hidden_view=false;
                            SetWindowTextW(edit,null());
                            v.query.clear();
                            v.rebuild();
                            v.first=v.names.iter().position(|n|n==name).unwrap_or(0).min(v.limit());
                        }
                    }
                    SetForegroundWindow(win);
                    SetFocus(edit);
                }
                Some(Hit::More(i))=>{
                    let name=v.names[i].clone();
                    let mut menu=flyout::Menu::default();
                    menu.add(601,"Open launcher",false);
                    menu.add(605,"Change icon…",false);
                    if v.lib.launcher_icons.contains_key(&name){menu.add(606,"Reset icon",false);}
                    if v.lib.tabs.contains(&name){
                        menu.add(602,"Choose app or shortcut…",false);
                        if v.lib.launchers.contains_key(&name){menu.add(603,"Reset app selection",false);}
                        menu.divider();
                        menu.add(604,"Remove launcher…",false);
                    }
                    match tools::popup(win,menu) {
                        601=>{open=Some(name);break true}
                        605=>{
                            let target=v.lib.launchers.get(&name).cloned().unwrap_or_else(||PathBuf::from(&name));
                            if let Some(path)=icon_picker::choose_icon(win,Some(&target)){
                                LAUNCHER_ART.with(|cache|cache.borrow_mut().clear());
                                v.lib.launcher_icons.insert(name,path);
                            }
                        }
                        606=>{v.lib.launcher_icons.remove(&name);}
                        602=>if let Some(path)=games::choose_app(win){v.lib.launchers.insert(name,path);},
                        603=>{v.lib.launchers.remove(&name);}
                        604=>if tools::confirm(win,&format!("Remove {name} and clear its assignments? Games stay pinned and can be seen by enabling the All tab. To keep assignments, turn off its switch instead.")){
                            v.lib.remove(&name);
                            v.rebuild();
                        }
                        _=>{}
                    }
                    SetForegroundWindow(win);
                    SetFocus(edit);
                }
                None=>{}
            }
        } else {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            refresh=false;
            if msg.hwnd==edit {
                let mut buf=[0u16;104];
                let n=GetWindowTextW(edit,buf.as_mut_ptr(),104).max(0) as usize;
                let query=String::from_utf16_lossy(&buf[..n]);
                if query!=v.query{
                    if v.drag.take().is_some(){ReleaseCapture();}
                    v.drop_at=None;
                    v.query=query;
                    v.first=0;
                    last_name=None;
                    v.rebuild();
                    refresh=true;
                }
            }
        }
        if refresh{InvalidateRect(win,null(),0);}
    };
    if GetCapture()==win {ReleaseCapture();}
    if IsWindow(win)!=0{
        SetWindowLongPtrW(win,GWLP_USERDATA,0);
        DestroyWindow(win);
    }
    DeleteObject(font);
    commit.then_some((v.lib,open,v.hide_extensions))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filtered_drag_and_icons_survive_save_without_changing_launch_targets(){
        let mut lib=Library::default();
        for n in ["Store A","Hidden","Other","Store B","Store C"]{assert!(lib.add(n));}
        lib.show("Hidden",false);
        lib.launchers.insert("Store A".into(),"app.exe".into());
        let mut v=View::new(lib,3);
        v.query="store".into();
        v.rebuild();
        v.reorder(0,2);
        v.lib.launcher_icons.insert("Store A".into(),"my.ico".into());
        let mut saved:Library=serde_json::from_str(&serde_json::to_string(&v.lib).unwrap()).unwrap();
        assert_eq!(saved.tabs,["Store B","Hidden","Other","Store C","Store A"]);
        assert_eq!(saved.launchers["Store A"],PathBuf::from("app.exe"));
        assert_eq!(saved.launcher_icons["Store A"],PathBuf::from("my.ico"));
        saved.remove("Store A");
        assert!(saved.launcher_icons.is_empty());
    }
    #[test]
    fn search_aliases_toggles_and_restore_use_the_same_list(){
        let mut lib=catalog();
        lib.remove("GOG Galaxy");
        lib.selected="Xbox".into();
        let mut v=View::new(lib,5);
        v.query=" microSOFT ".into();
        v.rebuild();
        assert_eq!(v.names,["Xbox"]);
        assert!(v.toggle(0));
        assert!(v.names.is_empty());
        assert!(v.lib.selected.is_empty() && v.lib.visible("Steam"));
        v.flip_view();
        assert_eq!(v.query," microSOFT ");
        assert_eq!(v.total,2);
        assert_eq!(v.names,["Xbox"]);
        v.query.clear();
        v.rebuild();
        assert_eq!(v.names,["GOG Galaxy","Xbox"]);
        assert!(v.toggle(0));
        assert_eq!(v.names,["Xbox"]);
        assert!(v.toggle(0));
        assert!(v.names.is_empty());
        assert_eq!(v.lib.tabs.len(),games::APPS.len());
        v.flip_view();
        v.query="Prime".into();
        v.rebuild();
        assert_eq!(v.names,["Amazon Games"]);
        assert!(v.toggle(0));
        assert!(v.names.is_empty());
        assert!(v.lib.visible("Xbox"));
    }
    #[test]
    fn visibility_button_and_all_tab_switch_are_independent(){
        let mut v=View::new(catalog(),8);
        assert_eq!(v.hit(42,109),Some(Hit::Visibility));
        assert_eq!(v.hit(79,109),Some(Hit::Visibility));
        assert_eq!(v.hit(160,109),None);
        assert_eq!(v.hit(273,109),Some(Hit::IncludeAll));
        assert_eq!(v.hit(356,109),Some(Hit::IncludeAll));
        assert!(!v.hidden_view && !v.lib.hide_all_tab);
        v.first=5;
        v.flip_view();
        assert_eq!(v.first,0);
        assert!(v.hidden_view && v.names.is_empty() && !v.lib.hide_all_tab);
        v.flip_all_tab();
        assert!(v.hidden_view && v.lib.hide_all_tab);
        assert_eq!(v.lib.selected,"Epic Games");
        v.flip_view();
        assert_eq!(v.names.len(),games::APPS.len());
        assert!(v.lib.hide_all_tab);
        v.flip_all_tab();
        assert!(!v.lib.hide_all_tab);
        assert_eq!(v.lib.selected,"Epic Games");
    }
    #[test]
    fn no_visible_tabs_opens_the_recovery_list(){
        let mut lib=catalog();
        lib.hide_all_tab=true;
        for name in lib.tabs.clone(){lib.show(&name,false);}
        let mut v=View::new(lib,8);
        assert!(v.hidden_view);
        let restored=v.names[0].clone();
        assert!(v.toggle(0));
        assert_eq!(v.lib.selected,restored);
        assert!(!v.names.contains(&restored));
    }
    #[test]
    fn switch_and_overflow_are_separate_from_launch_even_when_scrolled(){
        let mut v=View::new(catalog(),6);
        v.first=v.limit();
        for i in 0..v.lines {
            let y=TOP+i as i32*ROW+ROW/2;
            assert_eq!(v.hit(110,y),Some(Hit::Name(v.first+i)));
            assert_eq!(v.hit(289,y),Some(Hit::More(v.first+i)));
            assert_eq!(v.hit(345,y),Some(Hit::Toggle(v.first+i)));
        }
        assert_eq!(v.hit(350,v.bottom()+25),Some(Hit::Rows(5)));
        assert_eq!(v.hit(350,v.bottom()+64),Some(Hit::HideExtensions));
        assert_eq!(v.hit(100,v.bottom()+64),Some(Hit::HideExtensions));
        assert_eq!(v.hit(245,v.bottom()+99),Some(Hit::Cancel));
        assert_eq!(v.hit(350,v.bottom()+99),Some(Hit::Apply));
    }
}
