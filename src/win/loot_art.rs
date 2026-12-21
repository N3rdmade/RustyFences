use super::*;
use crate::sgdb;

pub(super) fn cover_key(o:&Offer)->String{
    if loot::image_url(&o.image).is_some(){o.image.clone()}
    else{format!("missing:{}:{}",o.platform,o.id)}
}
pub(super) fn logo_key(o:&Offer)->String{format!("logo:{}:{}",o.platform,o.id)}
pub(super) fn grid_key()->Option<String>{
    sgdb::valid_key(&fs::read_to_string(config().with_file_name("steamgriddb.key")).ok()?)
}
fn api(path:&str,token:&str)->Result<Vec<u8>,&'static str>{
    if !sgdb::allowed(sgdb::HOST,path){return Err("Invalid lookup")}
    net::get_with(sgdb::HOST,path,4<<20,false,&format!("Authorization: Bearer {token}\r\n"))
        .map_err(|e|match e{net::Failure::Denied=>"API key refused",net::Failure::Missing=>"No matching entry",_=>"Lookup unavailable"})
}
fn lookup(o:&Offer,logo:bool)->Result<String,&'static str>{
    use sha2::{Digest,Sha256};
    let key=grid_key().ok_or("No saved SteamGridDB key")?;
    let kind=if logo{"logos"}else{"heroes"};
    let id=format!("{:x}",Sha256::digest(format!("{kind}|{}|{}",o.id,o.title).as_bytes()));
    let dir=directory().join("art-map");
    let cache=dir.join(id);
    if fs::metadata(&cache).and_then(|m|m.modified()).ok().and_then(|m|m.elapsed().ok()).is_some_and(|t|t.as_secs()<7*86400){
        if let Ok(url)=fs::read_to_string(&cache){
            if sgdb::picture_source(&url).is_some(){return Ok(url)}
        }
    }
    let target=if let Some(id)=o.id.strip_prefix("steam:").and_then(|s|s.parse::<u32>().ok()){
        format!("steam/{id}")
    }else{
        let title=o.title.trim_start_matches("DLC · ");
        let name=loot::prime_title(title);
        if name.is_empty(){return Err("No title")}
        let bytes=api(&sgdb::search_path(title),&key)?;
        let mut matches=sgdb::parse_games(&bytes).into_iter().filter(|g|loot::prime_title(&g.name)==name);
        let game=matches.next().ok_or("No exact title")?;
        if matches.next().is_some(){return Err("Ambiguous title")}
        format!("game/{}",game.id)
    };
    let path=format!("/api/v2/{kind}/{target}?types=static&nsfw=false&humor=false&epilepsy=false");
    let reply=api(&path,&key)?;
    let url=sgdb::parse_icons(&reply).into_iter().flat_map(|i|i.sources).find(|(host,_)|host!=sgdb::HOST)
        .map(|(host,path)|format!("https://{host}{path}")).ok_or("No compatible artwork")?;
    if fs::create_dir_all(&dir).is_ok(){let _=fs::write(cache,&url);}
    Ok(url)
}
pub(super) fn fetch_art(o:&Offer,logo:bool,grid:bool)->(Option<Art>,String){
    let mut reason=String::new();
    let mut best=None;
    if !logo{
        for (label,src) in [("Store",o.image.as_str()),("Backup",o.image_fallback.as_deref().unwrap_or(""))]{
            if src.is_empty(){continue}
            for candidate in original_cover(src).as_deref().into_iter().chain(std::iter::once(src)){
                match load_cover(candidate){
                    Ok(a)=>{
                        reason.push_str(&format!("{label} {}×{}  ",a.source.0,a.source.1));
                        if a.source.0>=640{return (Some(a),reason)}
                        if best.as_ref().map_or(true,|old:&Art|old.source.0<a.source.0){best=Some(a);}
                    }
                    Err(e)=>reason.push_str(&format!("{label} · {e}  "))
                }
            }
        }
        if reason.is_empty(){reason.push_str("No store artwork supplied. ");}
    }
    if grid{
        match lookup(o,logo).and_then(|url|load_cover(&url)){
            Ok(a)=>{
                if best.as_ref().map_or(true,|old|old.source.0<a.source.0){
                    reason.push_str(&format!("SteamGridDB {}×{}",a.source.0,a.source.1));
                    best=Some(a);
                }
            }
            Err(e)=>reason.push_str(&format!("SteamGridDB · {e}"))
        }
    }
    (best,reason)
}
pub(super) unsafe fn draw_logo(c:&Canvas,art:&Art,r:RECT){
    GdiFlush();
    let scale=((r.right-r.left) as f32/art.w as f32).min((r.bottom-r.top) as f32/art.h as f32).min(1.);
    if scale<=0.{return}
    let w=(art.w as f32*scale) as i32;let h=(art.h as f32*scale) as i32;
    for y in 0..h{
        for x in 0..w{
            let u=r.left+x;let v=r.bottom-h+y;
            if !(0..c.w).contains(&u) || !(0..c.h).contains(&v){continue}
            let i=((y*art.h as i32/h)*art.w as i32+x*art.w as i32/w) as usize*4;
            let alpha=art.pixels[i+3] as u32;
            if alpha==0{continue}
            let col=|k:usize|(art.pixels[i+k] as u32*alpha+127)/255;
            let src=(alpha<<24)|(col(2)<<16)|(col(1)<<8)|col(0);
            let dst=c.bits.add((v*c.w+u) as usize);
            *dst=raster::composite(src,*dst);
        }
    }
}
