// Local view preferences only. Store polling and scheduled claims use their own settings.
use super::*;

const TIMER:usize=75;
const OPEN_MS:u32=260;
const CLOSE_MS:u32=180;

pub(super) fn included(p:&Panel,store:&str)->bool{
    !p.extra.loot_hidden_from_all.iter().any(|s|s==store)
}
pub(super) fn label(p:&Panel)->&'static str{
    if STORES[1..].iter().all(|name|included(p,name)){"All"}else{"Filtered"}
}

#[derive(Default)]
pub(super) struct Picker {
    pub(super) open:bool,
    waiting:bool,
    hot:Option<usize>,
}

// Draw and hit-test the same five checkboxes. Anchor below All, or beside it
// on short fences, leaving a continuous path from the button to the menu.
struct Layout{bounds:RECT,row:i32}
impl Layout{
    fn new(w:i32,h:i32)->Self{
        let trigger=filter_rect(w,0);
        let below=h>=FILTER_END+158;
        let start=if below{FILTER_END+4}else{HEADER+2};
        let row=((h-start-12)/6).clamp(17,31);
        let height=row*6+8;
        let x=if below{((trigger.left+trigger.right-187)/2).max(trigger.left)}else{trigger.right+3};
        let y=if below{start}else{(h-height-3).min(FILTER_TOP).max(start)};
        Self{bounds:rect(x,y,(x+187).min(w-6),y+height),row}
    }
    fn line(&self,i:usize)->RECT{
        let y=self.bounds.top+4+i as i32*self.row;
        rect(self.bounds.left+4,y,self.bounds.right-4,y+self.row)
    }
    fn target(&self,x:i32,y:i32)->Option<usize>{
        let header=self.line(0);
        if x>=header.right-58 && hit(header,x,y){return Some(0)}
        (1..FILTERS.len()).find(|&i|hit(self.line(i),x,y)).map(|i|FILTERS[i])
    }
}
impl Picker{
    // Arm once per entry/exit. Moving between rows must not restart a timer.
    fn pointer(&mut self,w:i32,h:i32,x:i32,y:i32)->Option<u32>{
        let layout=Layout::new(w,h);
        let r=layout.bounds;
        let trigger=filter_at(w,x,y)==Some(0);
        let inside=trigger || (self.open && hit(rect(r.left-4,r.top-5,r.right+3,r.bottom+3),x,y));
        self.hot=if self.open{layout.target(x,y)}else{None};
        let wait=self.open!=inside;
        if self.waiting==wait{return None}
        self.waiting=wait;
        Some(if !wait{0}else if self.open{CLOSE_MS}else{OPEN_MS})
    }
    fn expire(&mut self){
        if self.waiting{self.open=!self.open;self.hot=None;self.waiting=false;}
    }
}
pub(super) fn change(a:&mut Loot,p:&mut Panel,id:usize){
    let hidden=&mut p.extra.loot_hidden_from_all;
    if id==0{hidden.clear();}
    else if hidden.iter().any(|s|s==STORES[id]){hidden.retain(|s|s!=STORES[id]);}
    else{hidden.push(STORES[id].to_string());}
    a.store=0;a.reset_grid();a.preview=false;a.hover_at=None;
}

pub(in crate::win) unsafe fn dismiss(h:HWND)->bool{
    let open=state(h,|s|{
        let menu=&mut s.widget.loot.picker;
        let was=menu.open;
        *menu=Picker::default();was
    });
    KillTimer(h,TIMER);
    if open{InvalidateRect(h,null(),0);}
    open
}
pub(in crate::win) unsafe fn timer(h:HWND){
    KillTimer(h,TIMER);
    state(h,|s|{
        let a=&mut s.widget.loot;
        if s.p.extra.kind!=loot::KIND || s.roll.height<FILTER_END || s.busy || a.slider{
            a.picker=Picker::default();
        }else{
            a.picker.expire();
            if a.picker.open{a.preview=false;a.hover_at=None;}
        }
    });
    InvalidateRect(h,null(),0);
}

pub(super) unsafe fn pointer(h:HWND,s:&mut State,x:i32,y:i32)->bool{
    let a=&mut s.widget.loot;
    if s.roll.height<FILTER_END || s.busy || a.slider || s.press.is_some(){
        if a.picker.waiting{KillTimer(h,TIMER);}
        let old=a.picker.open;a.picker=Picker::default();return old
    }
    let old=a.picker.hot;
    if let Some(ms)=a.picker.pointer(s.p.w,s.roll.height,x,y){
        if ms==0{KillTimer(h,TIMER);}else{SetTimer(h,TIMER,ms,None);}
    }
    old!=a.picker.hot
}

// Clicks in the menu, including margins, cannot reach the claim buttons behind it.
pub(in crate::win) unsafe fn click(h:HWND,x:i32,y:i32)->bool{
    let mut changed=false;
    let mut paint=false;
    let consume=state(h,|s|{
        if s.p.extra.kind!=loot::KIND{return false}
        let a=&mut s.widget.loot;
        let menu=Layout::new(s.p.w,s.roll.height);
        paint=a.picker.open;
        a.picker.waiting=false;
        if a.picker.open && hit(menu.bounds,x,y){
            if let Some(id)=menu.target(x,y){
                change(a,&mut s.p,id);
                a.picker.hot=Some(id);
                changed=true;
            }
            return true
        }
        if filter_at(s.p.w,x,y)==Some(0) && s.roll.height>=FILTER_END{
            if a.store!=0{a.store=0;a.reset_grid();changed=true;}
            a.picker.open=true;a.picker.hot=None;a.preview=false;a.hover_at=None;
            paint=true;
            return true
        }
        a.picker=Picker::default();
        paint && y>=TOP
    });
    KillTimer(h,TIMER);
    // Toggling several stores should not rotate the user's layout backups.
    if changed{persist(&[],false);}
    if paint{InvalidateRect(h,null(),0);}
    consume
}

pub(super) unsafe fn draw(dc:HDC,c:&Canvas,p:&Panel,a:&Loot){
    if !a.picker.open || c.h<FILTER_END{return}
    let layout=Layout::new(c.w,c.h);
    let r=layout.bounds;
    let mint=0xa3fbd1;
    c.pane(rect(r.left-2,r.top,r.right+2,r.bottom+3),12,ink(0x030812,95),0);
    c.pane(r,10,ink(0x161d26,253),ink(0x9fcec2,184));
    let top=layout.line(0);
    let small=layout.row<24;
    let size=if small{11}else{13};
    text_px(dc,"Show offers from",rect(top.left+7,top.top,top.right-54,top.bottom),0xdfebf6,size,true,false,false);
    text_px(dc,"Reset",rect(top.right-55,top.top,top.right,top.bottom),if a.picker.hot==Some(0){0xffffff}else{mint},size,true,true,false);
    fill(dc,rect(r.left+10,top.bottom-1,r.right-10,top.bottom),0x36444e);
    for (i,&id) in FILTERS.iter().enumerate().skip(1){
        let b=layout.line(i);
        let on=included(p,STORES[id]);
        let color=if on{0xf4f8fc}else{0xa0abba};
        if a.picker.hot==Some(id){c.pane(b,6,ink(mint,26),0);}
        let n=if small{13}else{17};
        let mid=(b.top+b.bottom)/2;
        c.icon(store_icon(STORES[id]),b.left+8,mid-n/2,n,color);
        text_px(dc,STORES[id],rect(b.left+34,b.top,b.right-32,b.bottom),color,size,on,false,false);
        let d=if small{6}else{8};
        let bx=b.right-17;
        c.pane(rect(bx-d,mid-d,bx+d,mid+d),4,if on{ink(mint,255)}else{ink(0x101922,220)},ink(if on{mint}else{0x8797a6},255));
        if on{c.icon("check",bx-d,mid-d,d*2,0x11261f);}
    }
}

#[cfg(test)]
mod tests{
    use super::*;

    #[test]
    fn all_picker_hovers_across_gap_and_closes_after_leaving(){
        let mut picker=Picker::default();
        let (w,h)=(469,980);
        assert_eq!(picker.pointer(w,h,30,130),Some(OPEN_MS));
        assert_eq!(picker.pointer(w,h,40,140),None);
        assert_eq!(picker.pointer(w,h,300,150),Some(0));
        picker.expire();assert!(!picker.open);
        picker.pointer(w,h,30,130);picker.expire();assert!(picker.open);
        assert_eq!(picker.pointer(w,h,45,FILTER_END+2),None);
        let r=Layout::new(w,h).line(4);
        assert_eq!(picker.pointer(w,h,r.left+10,r.top+3),None);
        assert_eq!(picker.hot,Some(5));
        assert_eq!(picker.pointer(w,h,w-8,h-8),Some(CLOSE_MS));
        assert_eq!(picker.pointer(w,h,40,140),Some(0));
        picker.expire();assert!(picker.open);
        picker.pointer(w,h,w-8,h-8);picker.expire();assert!(!picker.open);
    }

    #[test]
    fn all_picker_hit_targets_fit_short_and_wide_fences(){
        for w in [255,335,469,804,1600,6000]{
            for h in [164,183,240,321,322,375,980]{
                let m=Layout::new(w,h);
                let b=m.bounds;
                assert!(b.top>=HEADER && b.left>=0 && b.right<=w && b.bottom<=h);
                let button=filter_rect(w,0);
                assert!(b.left>=button.right || b.top>=button.bottom);
                for (i,id) in FILTERS.into_iter().enumerate(){
                    let r=m.line(i);
                    assert_eq!(m.target(r.right-15,r.top+2),Some(id));
                    if i>0{assert_eq!(m.target(r.left+6,r.bottom-1),Some(id));}
                }
                assert_eq!(m.target(b.left+7,b.top+5),None);
                assert_eq!(m.target(b.left,b.bottom),None);
            }
        }
    }

    #[test]
    fn filtered_view_is_local_to_fence_and_preserves_individual_store_buttons(){
        let mut p=Panel::default();let mut a=Loot::default();
        p.extra.loot_automatic=true;p.extra.loot_notify=true;
        let game=|store:&str|Offer{platform:store.into(),id:store.into(),title:store.into(),..Default::default()};
        a.feeds[0]=Feed{checked:unix_now(),games:vec![game("Epic")]};
        a.feeds[1]=Feed{checked:unix_now(),games:vec![game("Steam")]};
        assert_eq!(label(&p),"All");
        assert_eq!(a.list(&p).len(),2);
        a.store=1;a.offset=9;a.turn=5;
        change(&mut a,&mut p,1);
        assert_eq!((a.store,a.offset,a.turn),(0,0,0));
        assert_eq!(label(&p),"Filtered");
        assert!(enabled(&p,"Epic") && p.extra.loot_automatic && p.extra.loot_notify);
        assert_eq!(a.offers(&p,false).len(),2);
        assert_eq!(a.list(&p).into_iter().filter(Offer::collectable).collect::<Vec<_>>(),vec![game("Steam")]);
        assert!(a.compact_title(&p).contains("1 free"));
        a.store=1;assert_eq!(a.list(&p),vec![game("Epic")]);
        let saved:Panel=serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(label(&saved),"Filtered");
        assert_eq!(label(&Panel::default()),"All");
        change(&mut a,&mut p,2);assert!(a.list(&p).is_empty());
        change(&mut a,&mut p,1);assert_eq!(label(&p),"Filtered");
        change(&mut a,&mut p,2);assert_eq!(label(&p),"All");
        for id in 1..STORES.len(){change(&mut a,&mut p,id);}
        assert!(a.list(&p).is_empty());
        change(&mut a,&mut p,0);assert_eq!(a.list(&p).len(),2);
        assert_eq!(label(&p),"All");
    }

    #[test]
    fn source_filter_applies_to_upcoming_dlc_attention_and_keys(){
        let mut p=Panel::default();let mut a=Loot::default();
        let epic=Offer{platform:"Epic".into(),id:"epic:1".into(),title:"Game".into(),..Default::default()};
        let dlc=Offer{dlc:true,review:true,..epic.clone()};
        let future=Offer{upcoming:true,starts:"2098-01-01T00:00:00Z".into(),..epic};
        a.feeds[0]=Feed{checked:unix_now(),games:vec![dlc,future]};
        change(&mut a,&mut p,1);
        for tab in [1,3,4]{
            a.tab=tab;a.store=0;assert!(a.list(&p).is_empty());
            a.store=1;assert_eq!(a.list(&p).len(),1);
        }
        let g=Offer{platform:PRIME.into(),id:"prime:g".into(),title:"Key".into(),membership:true,
            url:"https://luna.amazon.com/claims/key-gog/dp/1".into(),..Default::default()};
        a.history.push(Claim{offer:g,code_saved:true,..Default::default()});
        a.tab=2;change(&mut a,&mut p,3);
        assert_eq!(a.list(&p).len(),1);
        change(&mut a,&mut p,5);assert!(a.list(&p).is_empty());
        a.store=3;assert_eq!(a.list(&p).len(),1);assert_eq!(a.history(&p).len(),1);
    }
}
