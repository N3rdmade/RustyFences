// The + menu works on a draft. Only Apply or opening a launcher commits it.
use super::*;

const WIDTH:i32=394;
const TOP:i32=128;
const ROW:i32=38;
const FOOT:i32=94;
const BASE:u32=0x151d25;
const WELL:u32=0x23303c;
const TEXT:u32=0xf4f7fa;
const DIM:u32=0xadc0cb;
const MINT:u32=0x96f3cb;

#[derive(PartialEq,Eq,Clone,Copy,Debug)]
enum Hit {
    Add, Filter(usize), Bulk, Name(usize), Toggle(usize), More(usize),
    Track, Rows(u8), Cancel, Apply,
}
struct View {
    lib:Library,
    query:String,
    filter:usize,
    names:Vec<String>,
    first:usize,
    lines:usize,
    hot:Option<Hit>,
}
impl View {
    fn new(lib:Library,lines:usize)->Self{
        let mut v=Self{lib,query:String::new(),filter:0,names:vec![],first:0,lines,hot:None};
        v.rebuild();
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
        let q=self.query.trim().to_lowercase();
        names.retain(|n|{
            let on=self.lib.visible(n);
            let alias=match n.as_str(){
                "Xbox"=>"microsoft store","Blizzard Battle.net"=>"battlenet",
                "Amazon Games"=>"prime gaming","EA app"=>"electronic arts",_=>""
            };
            (self.filter==0 || (self.filter==1)==on) &&
                (q.is_empty() || n.to_lowercase().contains(&q) ||
                    short(n).to_lowercase().contains(&q) || alias.contains(&q))
        });
        names.sort_by_cached_key(|s|s.to_lowercase());
        self.names=names;
        self.first=self.first.min(self.limit());
        self.hot=None;
    }
    fn all_on(&self)->bool{self.names.iter().all(|n|self.lib.visible(n))}
    fn toggle(&mut self,target:Option<usize>)->bool{
        let on=target.map_or_else(||!self.all_on(),|i|!self.lib.visible(&self.names[i]));
        let mut ok=true;
        for (i,n) in self.names.iter().enumerate(){
            if target.is_none() || target==Some(i){ok &= self.lib.show(n,on);}
        }
        self.rebuild();
        ok
    }
    fn hit(&self,x:i32,y:i32)->Option<Hit>{
        if !(12..WIDTH-10).contains(&x){return None}
        if (9..43).contains(&y) && x>=273{return Some(Hit::Add)}
        if (88..120).contains(&y){
            if x>=282 && !self.names.is_empty(){return Some(Hit::Bulk)}
            if (16..265).contains(&x){return Some(Hit::Filter(((x-16)/83) as usize))}
        }
        if (TOP..self.bottom()).contains(&y){
            if x>=369 && self.limit()>0{return Some(Hit::Track)}
            let i=self.first+((y-TOP)/ROW) as usize;
            if i>=self.names.len(){return None}
            return Some(if x>=317{Hit::Toggle(i)}else if x>=275{Hit::More(i)}else{Hit::Name(i)})
        }
        let dy=y-self.bottom();
        if (7..39).contains(&dy) && (211..376).contains(&x){
            return Some(Hit::Rows(((x-211)/33+1) as u8))
        }
        if (50..83).contains(&dy){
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
    let visible=v.lib.tabs.iter().filter(|n|v.lib.visible(n)).count();
    text(&format!("{visible} visible"),rect(170,9,273,45),DIM,13,false,false);
    chip("+ Add custom",rect(273,10,379,42),false,Hit::Add);
    c.pane(rect(16,48,378,81),8,ink(WELL,255),ink(0x4c6571,255));
    for (i,label) in ["All","Visible","Hidden"].iter().enumerate(){
        let x=16+i as i32*83;
        chip(label,rect(x,90,x+80,119),v.filter==i,Hit::Filter(i));
    }
    if !v.names.is_empty(){
        chip(if v.all_on(){"Hide all"}else{"Show all"},rect(282,90,378,119),false,Hit::Bulk);
    }else{
        text("No matching launchers",rect(16,TOP,378,v.bottom()),DIM,15,false,true);
    }
    for (row,(i,name)) in v.names.iter().enumerate().skip(v.first).take(v.lines).enumerate(){
        let y=TOP+row as i32*ROW;
        let on=v.lib.visible(name);
        let active=&v.lib.selected==name;
        let hot=matches!(v.hot,Some(Hit::Name(j)|Hit::More(j)|Hit::Toggle(j)) if i==j);
        if active || hot {
            c.pane(rect(13,y+1,369,y+ROW-1),7,ink(if active{0x20443e}else{WELL},255),0);
        }
        c.icon(brands::key(name),23,y+9,20,TEXT);
        text(name,rect(54,y,275,y+ROW),if active{MINT}else if on{TEXT}else{DIM},15,active,false);
        chip("•••",rect(277,y+4,312,y+ROW-4),false,Hit::More(i));
        let track=if on{MINT}else{0x485763};
        c.pane(rect(323,y+9,361,y+29),10,ink(track,255),ink(track,255));
        let x=if on{344}else{326};
        let knob=if on{0x163c30}else{0xdbe1e5};
        c.pane(rect(x,y+12,x+14,y+26),7,ink(knob,255),ink(knob,255));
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
    text("Double-click a name to launch",rect(17,y+48,211,y+84),DIM,12,false,false);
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

pub(super) unsafe fn show(owner:HWND,lib:Library)->Option<(Library,Option<String>)>{
    let mut pt=zeroed();
    GetCursorPos(&mut pt);
    let area=work(&rect(pt.x,pt.y,pt.x+1,pt.y+1));
    let lines=((area.3-area.1-TOP-FOOT-16)/ROW).clamp(2,8);
    let mut v=View::new(lib,lines as usize);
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
        if local && msg.message==WM_MOUSEWHEEL {
            let delta=(msg.wParam>>16) as i16;
            if delta>0{v.first=v.first.saturating_sub(2);}
            if delta<0{v.first=(v.first+2).min(v.limit());}
            v.hot=None;
            last_name=None;
        } else if msg.hwnd==win && msg.message==WM_MOUSEMOVE {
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
                Some(Hit::Filter(n))=>{v.filter=n;v.first=0;v.rebuild();}
                Some(Hit::Name(i))=>{
                    let n=v.names[i].clone();
                    if v.lib.visible(&n){v.lib.selected=n.clone();}
                    last_name=Some(n);
                }
                Some(Hit::Toggle(_)|Hit::Bulk)=>{
                    let i=if let Some(Hit::Toggle(i))=hit{Some(i)}else{None};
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
                            v.filter=0;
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
                    if v.lib.tabs.contains(&name){
                        menu.add(602,"Choose app or shortcut…",false);
                        if v.lib.launchers.contains_key(&name){menu.add(603,"Reset app selection",false);}
                        menu.divider();
                        menu.add(604,"Remove launcher…",false);
                    }
                    match tools::popup(win,menu) {
                        601=>{open=Some(name);break true}
                        602=>if let Some(path)=games::choose_app(win){v.lib.launchers.insert(name,path);},
                        603=>{v.lib.launchers.remove(&name);}
                        604=>if tools::confirm(win,&format!("Remove {name} and clear its assignments? Games stay in All. To keep assignments, turn off its switch instead.")){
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
    if IsWindow(win)!=0{
        SetWindowLongPtrW(win,GWLP_USERDATA,0);
        DestroyWindow(win);
    }
    DeleteObject(font);
    commit.then_some((v.lib,open))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_aliases_toggles_and_restore_use_the_same_list(){
        let mut lib=catalog();
        lib.remove("GOG Galaxy");
        lib.selected="Xbox".into();
        let mut v=View::new(lib,5);
        v.query=" microSOFT ".into();
        v.rebuild();
        assert_eq!(v.names,["Xbox"]);
        assert!(v.toggle(None));
        assert!(v.lib.selected.is_empty() && v.lib.visible("Steam"));
        v.query.clear();
        v.filter=2;
        v.rebuild();
        assert_eq!(v.names,["GOG Galaxy","Xbox"]);
        assert!(v.toggle(None));
        assert!(v.names.is_empty());
        assert_eq!(v.lib.tabs.len(),games::APPS.len());
        v.filter=1;
        v.query="Prime".into();
        v.rebuild();
        assert_eq!(v.names,["Amazon Games"]);
        assert!(v.toggle(Some(0)));
        assert!(v.names.is_empty());
        assert!(v.lib.visible("Xbox"));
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
        assert_eq!(v.hit(350,v.bottom()+64),Some(Hit::Apply));
    }
}
