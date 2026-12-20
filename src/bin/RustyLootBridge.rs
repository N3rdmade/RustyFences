// Browser native messaging host. Only a bounded, credential-free snapshot enters the
// RustyLoot data directory. The host is not a web server and does not execute commands.
#[path = "../loot.rs"]
mod loot;
use std::{fs, io::{self, Read, Write}, path::PathBuf, time::{SystemTime, UNIX_EPOCH}};
use serde_json::{json, Value};

fn root() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("RustyFences").join("RustyLoot"))
}
fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
fn process(mut snapshot: loot::Snapshot) -> Option<Value> {
    let dir = root()?;
    fs::create_dir_all(&dir).ok()?;
    snapshot.validate();
    let dest = dir.join("browser.json");
    let tmp = dir.join(format!("browser-{}.tmp", std::process::id()));
    fs::write(&tmp, serde_json::to_vec(&snapshot).ok()?).ok()?;
    if fs::rename(&tmp, &dest).is_err() { let _=fs::remove_file(&tmp); return None; }
    // A local, user-clicked intent is consumed once; no arbitrary code or URL is sent.
    let cmd = dir.join("check.json");
    let take = dir.join(format!("check-{}.tmp", std::process::id()));
    let action = if !snapshot.busy && fs::rename(&cmd, &take).is_ok() {
        let value=fs::read(&take).ok().and_then(|b|serde_json::from_slice::<Value>(&b).ok());
        let _=fs::remove_file(&take);
        value.filter(|v|v["at"].as_u64().is_some_and(|t|t<=now()&&now()-t<=120))
    } else {None};
    let check=action.as_ref().is_some_and(|v|v["kind"]=="check");
    let pick=action.and_then(|v|{
        if v["kind"]!="pick"{return None}
        let link=v["link"].as_str()?;let platform=v["platform"].as_str()?;
        if !matches!(platform,"Epic"|"GOG"|"IndieGala"){return None}
        snapshot.games.iter().find(|g|g.url==link&&g.platform==platform&&!g.owned&&!g.upcoming)
            .map(|g|json!({"link":g.url,"platform":if g.platform=="Epic"{"Epic Games"}else{&g.platform}}))
    });
    Some(json!({"ok":true,"check":check,"pick":pick}))
}
fn main() {
    let mut input=io::stdin().lock();
    let mut len=[0;4];
    if input.read_exact(&mut len).is_err() { return }
    let n=u32::from_le_bytes(len) as usize;
    if n == 0 || n > 2*1024*1024 { return }
    let mut data=vec![0;n];
    if input.read_exact(&mut data).is_err() { return }
    let result=serde_json::from_slice(&data).ok().and_then(process).unwrap_or(json!({"ok":false}));
    if let Ok(bytes)=serde_json::to_vec(&result) {
        let mut output=io::stdout().lock();
        let _=output.write_all(&(bytes.len() as u32).to_le_bytes());
        let _=output.write_all(&bytes);
        let _=output.flush();
    }
}
