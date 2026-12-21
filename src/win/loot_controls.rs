// RustyLoot view controls. Keep store navigation and claiming separate.
use super::*;

pub(super) fn session(name:&str)->Value{
    fs::read(directory().join(format!("session-{name}.json"))).ok()
        .and_then(|v|serde_json::from_slice(&v).ok()).unwrap_or_default()
}
fn age(t:u64)->String{
    if t==0{return "Unknown".into()}
    let m=unix_now().saturating_sub(t)/60;
    if m<1{"Just now".into()}else if m<60{format!("{m}m ago")}else if m<1440{format!("{}h ago",m/60)}else{format!("{}d ago",m/1440)}
}
pub(super) unsafe fn dashboard(h:HWND,accounts:bool){
    let rows=state(h,|s|{
        let a=&s.widget.loot;let p=&s.p;
        let mut rows=Vec::new();
        for name in &STORES[1..]{
            let prime=*name==PRIME;
            let last=if prime{a.prime.checked}else{a.feeds.iter().enumerate().filter(|(i,_)|SOURCES[*i]==*name).map(|(_,f)|f.checked).max().unwrap_or(0)};
            let fail=if prime{!a.prime_ok()}else{SOURCES.iter().enumerate().any(|(i,n)|n==name && a.failures[i])};
            let feed=if !enabled(p,name){"Off"}else if fail{"Check failed"}else if last==0{"Waiting"}else{"Synced"};
            let v=session(name);
            let status=if prime && a.prime_ok(){"Signed in".to_owned()}
                else if prime && a.prime_status=="signed-out"{"Sign in".into()}
                else if prime && a.prime_status=="no-prime"{"Membership needed".into()}
                else if let Some(t)=v["state"].as_str(){format!("{t} · {}",age(v["at"].as_u64().unwrap_or(0)))}
                else{"Unknown".into()};
            rows.push(serde_json::json!({"group":"account","title":name,"store":feed,"note":status,"date":age(last)}));
        }
        let history=a.history(p);
        for c in &history{
            if c.already_owned || (c.code_saved && !a.pending_key(c)){continue}
            let price=loot::cents(&c.offer.worth).unwrap_or(0);
            let status=if c.code_saved{"Redeem code"}else if c.confirmed{"Verified"}else{"Recorded"};
            let label=if price>0 && !c.code_saved{format!("{status} · {}",loot::dollars(price))}else{status.to_string()};
            rows.push(serde_json::json!({"group":if c.code_saved{"key"}else{"claim"},"title":c.offer.title,
                "store":if c.offer.membership{destination(&c.offer)}else{c.offer.platform.as_str()},
                "note":label,"date":c.recorded_at.get(..10).unwrap_or(""),"cents":price}));
        }
        for o in a.offers(p,false){
            if timestamp(&o.ends).is_some_and(|t|t>unix_now() && t<=unix_now()+86400) && !history.iter().any(|c|loot::same(&o,&c.offer)){
                rows.push(serde_json::json!({"group":"ending","title":o.title,"store":o.platform,"note":countdown(&o.ends,false),"date":o.ends.get(..16).unwrap_or("").replace('T'," ")}));
            }
        }
        rows
    });
    if !start_helper(serde_json::json!({"login":if accounts{"Accounts"}else{"Overview"},"entries":rows})){
        alert(h,"Could not open the RustyLoot overview.");
    }
}
fn track(w:i32)->RECT{rect(w-(w/3).clamp(72,150),46,w-16,69)}
pub(super) unsafe fn toolbar(dc:HDC,c:&Canvas,p:&Panel,a:&Loot,custom:bool,accent:u32,fg:u32){
    let w=p.w;
    let mut r=track(w);
    if !custom{r.left-=76;r.right-=76;}
    let val=if p.extra.loot_card_width==0{((w-36)/2).clamp(112,360)}else{i32::from(p.extra.loot_card_width).clamp(112,360)};
    let x=r.left+(r.right-r.left)*(val-112)/248;
    let start=if custom{16}else{12};
    let label=if a.slider{format!("{} px · {} across",val,columns(p))}else if w<350{"Overview".into()}else{"Overview  ›".into()};
    text_px(dc,&label,rect(start,44,r.left-45,70),accent,13,true,false,false);
    text_px(dc,"Size",rect(r.left-43,44,r.left-8,70),fg,12,false,true,false);
    c.pane(rect(r.left,56,r.right,59),1,ink(fg,100),0);
    c.pane(rect(r.left,56,x,59),1,ink(accent,245),0);
    c.pane(rect(x-6,51,x+7,64),7,ink(accent,255),ink(fg,100));
}
fn bounds(s:&State)->RECT{
    let mut r=track(s.p.w);
    if !custom_header(s,s.roll.height){r.left-=76;r.right-=76;}
    r
}
fn set(s:&mut State,x:i32){
    let r=bounds(s);
    let val=112+248*(x-r.left).clamp(0,r.right-r.left)/(r.right-r.left);
    s.p.extra.loot_card_width=val as u16;
    s.widget.loot.reset_grid();
    s.widget.loot.preview=false;
}
pub(super) unsafe fn begin(h:HWND,x:i32,y:i32)->bool{
    if !(44..72).contains(&y){return false}
    let drag=state(h,|s|{
        let r=bounds(s);
        if x<r.left-7 || x>r.right+7{return false}
        s.widget.loot.slider=true;set(s,x);true
    });
    if drag{SetCapture(h);InvalidateRect(h,null(),0);}
    drag
}
pub(in crate::win) unsafe fn mouse(h:HWND,m:u32,x:i32,y:i32)->bool{
    let mut clear=false;
    let mut timer=false;
    let drag=state(h,|s|{
        if s.p.extra.kind!=loot::KIND{return false}
        if s.widget.loot.slider{
            if m==WM_MOUSEMOVE{set(s,x);}else{s.widget.loot.slider=false;}
            return true
        }
        let a=&mut s.widget.loot;
        if m==WM_MOUSEMOVE || m==0x02a3{
            let pos=if m==WM_MOUSEMOVE && y>=TOP && a.gallery(){Some((x,y))}else{None};
            if a.hover_at!=pos{
                clear=a.preview;a.preview=false;a.hover_at=pos;timer=pos.is_some();
            }
        }
        false
    });
    if timer{SetTimer(h,74,570,None);}
    if drag && m!=WM_MOUSEMOVE{if GetCapture()==h{ReleaseCapture();}save();}
    if drag || clear{InvalidateRect(h,null(),0);}
    drag
}
pub(in crate::win) unsafe fn show_preview(h:HWND){
    KillTimer(h,74);
    if state(h,|s|{
        let a=&mut s.widget.loot;
        a.preview=s.p.extra.kind==loot::KIND && a.gallery() && a.hover_at.is_some() && !a.slider;
        a.preview
    }){InvalidateRect(h,null(),0);}
}
pub(super) unsafe fn preview(dc:HDC,c:&Canvas,a:&Loot,p:&Panel,list:&[Offer]){
    if !a.preview || !a.gallery(){return}
    let Some((x,y))=a.hover_at else{return};
    let Some((i,r,hero))=card_positions(a,p,c.h,list).into_iter().find(|(_,r,_)|hit(*r,x,y))else{return};
    if hit(gallery_button(r,hero),x,y) || (hero && arrows(r).iter().any(|v|hit(*v,x,y))){return}
    let o=&list[i];
    let mut meta=vec![store(o).to_string()];
    if o.addon(){meta.push("DLC".into());}
    if let Some(t)=&o.steam{
        if let Some(score)=t.rating{meta.push(format!("{score}% positive"));}
        meta.extend(t.tags.iter().take(3).cloned());
    }
    if let Some(n)=loot::cents(&o.worth){meta.push(format!("Was {}",loot::dollars(n)));}
    let desc=if o.description.is_empty(){"Right-click for artwork and store preview"}else{&o.description};
    let top=if y>=TOP+134{y-128}else{(y+13).min(c.h-127)};
    let r=rect(14,top,c.w-14,top+119);
    c.pane(r,10,ink(0x101a26,251),ink(0x9be7cc,165));
    for (n,t) in [o.title.clone(),meta.join(" · "),desc.to_string(),format!("{}  ·  {}",countdown(&o.ends,false),o.ends.get(..16).map(|s|format!("{} UTC",s.replace('T'," "))).unwrap_or_default())].iter().enumerate(){
        let y=top+6+27*n as i32;
        text_px(dc,t,rect(25,y,c.w-25,y+26),if n==3{0x93ebc8}else{0xffffff},if n==0{16}else{13},n==0,false,false);
    }
}

pub(in crate::win) unsafe fn context(h:HWND,x:i32,y:i32)->bool{
    if y<TOP{return false}
    let Some((offer,report))=state(h,|s|{
        if s.p.extra.kind!=loot::KIND{return None}
        let a=&mut s.widget.loot;
        a.preview=false;
        let list=a.list(&s.p);
        let (i,_,_)=card_positions(a,&s.p,s.roll.height,&list).into_iter().find(|(_,r,_)|hit(*r,x,y))?;
        let o=&list[i];
        let k=cover_key(o);
        let source=loot::image_url(&o.image).map_or("No supported image",|(host,_)|host);
        let info=a.art.errors.get(&k).cloned().unwrap_or_else(||if a.art.find(&k).is_some(){"Cached cover".into()}else{"Waiting for image worker".into()});
        let retry=a.art.retry.get(&k).map(|(n,t)|format!("\nAttempt {n} · Next try in {}s while visible",t.saturating_sub(unix_now()))).unwrap_or_default();
        Some((o.clone(),format!("{}\n{}\n\n{}{}",o.title,source,info,retry)))
    })else{return false};
    let mut menu=flyout::Menu::default();
    menu.add(1,"Artwork diagnostics",false);
    menu.add(2,"Retry this cover",false);
    if loot::safe_url(&offer.url){menu.add(3,"Store preview and trailers…",false);}
    menu.divider();menu.add(4,"Fence menu…",false);
    match tools::popup(h,menu){
        1=>{MessageBoxW(h,wide(report).as_ptr(),wide("RustyLoot · Artwork").as_ptr(),MB_OK);},
        2=>state(h,|s|{
            let a=&mut s.widget.loot;
            for k in [cover_key(&offer),logo_key(&offer)]{
                a.art.failed.retain(|url|url!=&k);a.art.retry.remove(&k);a.art.errors.remove(&k);
                a.art.ready.retain(|(key,_)|key!=&k);
                a.art.large.retain(|(key,_)|key!=&k);
                a.art.skipped.retain(|key|key!=&k);
            }
            a.view=None;
        }),
        3=>{
            if !start_helper(serde_json::json!({"login":"Preview","preview":offer})){
                alert(h,"Could not start the store preview.");
            }
        }
        4=>return false,
        _=>()
    }
    InvalidateRect(h,null(),0);true
}
