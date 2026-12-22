use super::*;
use crate::release::{Channel, Release, CURRENT};
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};
use windows_sys::Win32::Security::Cryptography::*;

type Result<T> = std::result::Result<T, &'static str>;
const NETWORK: &str = "Could not reach GitHub. Check your connection and retry.";
pub(super) fn fetch(path: &str, limit: u64) -> Result<Vec<u8>> {
    net::get("raw.githubusercontent.com", path, limit, true).map_err(|e| match e {
        net::Failure::Missing => "Public update files are unavailable. Try again later.",
        net::Failure::TooLarge => "Unexpected download size. Update stopped.",
        net::Failure::Network | net::Failure::Denied | net::Failure::Moved(_) => NETWORK,
    })
}
fn digest(data: &[u8]) -> Result<String> {
    unsafe {
        let mut alg = nil();
        let mut bytes = [0u8; 32];
        if BCryptOpenAlgorithmProvider(&mut alg, BCRYPT_SHA256_ALGORITHM, null(), 0) < 0 {
            return Err("SHA-256 unavailable.");
        }
        let status = BCryptHash(
            alg,
            null(),
            0,
            data.as_ptr(),
            data.len() as u32,
            bytes.as_mut_ptr(),
            32,
        );
        BCryptCloseAlgorithmProvider(alg, 0);
        if status < 0 {
            return Err("Verification failed.");
        }
        Ok(bytes.iter().map(|v| format!("{v:02x}")).collect())
    }
}
struct Package {
    release: Release,
    path: PathBuf,
    channel: Channel,
    /// The person chose to move to this channel: it may be an older build than the one running.
    switching: bool,
}
impl Drop for Package {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}
impl Package {
    fn verify(&self) -> Result<()> {
        if fs::metadata(&self.path).map(|v| v.len()).ok() != Some(self.release.bytes) {
            return Err("The update file changed. Please retry.");
        }
        let data = fs::read(&self.path).map_err(|_| "Could not read the update.")?;
        if !self.release.accepts(&data, &digest(&data)?) {
            return Err("Checksum mismatch. Update stopped.");
        }
        Ok(())
    }
}
fn download(channel: Channel, switching: bool) -> Result<Option<Package>> {
    let release = Release::parse(
        &fetch(&format!("{}/latest.json", channel.root()), 8192)?,
        channel,
    )?;
    if !release.offered(CURRENT, switching) {
        return Ok(None);
    }
    let data = fetch(&release.path(channel), release.bytes)?;
    if !release.accepts(&data, &digest(&data)?) {
        return Err("Invalid installer or checksum. Update stopped.");
    }
    let folder = config().with_file_name("Updates");
    fs::create_dir_all(&folder).map_err(|_| "Could not create the update folder.")?;
    let path = folder.join(format!("RustyFences-{}-Setup.exe", release.version));
    fs::write(&path, &data).map_err(|_| "Could not save the update.")?;
    let p = Package {
        release,
        path,
        channel,
        switching,
    };
    p.verify()?;
    Ok(Some(p))
}
#[derive(Default)]
struct StateData {
    job: Option<Receiver<Result<Option<Package>>>>,
    channel: Channel,
    switching: bool,
    automatic: bool,
    ready: Option<Package>,
    status: String,
    next: Option<Instant>,
    restart: bool,
    disabled: bool,
}
thread_local! {static DATA:RefCell<StateData>=RefCell::new(StateData::default());}
fn pref() -> PathBuf {
    config().with_file_name("disable-auto-updates")
}
fn channel_file() -> PathBuf {
    config().with_file_name("update-channel")
}
pub(super) fn saved_channel() -> Channel {
    match fs::read_to_string(channel_file()) {
        Ok(v) if v.trim() == "beta" => Channel::Beta,
        Ok(v) if v.trim() == "testing" => Channel::Testing,
        _ => Channel::Stable,
    }
}
pub fn channel() -> Channel {
    DATA.with(|v| v.borrow().channel)
}
/// Moves to the other build line and offers its latest build, even if that is an older version.
/// This is how someone returns to the working build from a beta.
pub fn switch_to(channel: Channel) {
    set_channel(channel, true)
}
pub(super) fn set_channel(channel: Channel, check: bool) {
    let file = channel_file();
    let saved = if channel != Channel::Stable {
        fs::create_dir_all(file.parent().unwrap()).and_then(|_| fs::write(&file, channel.name()))
    } else {
        fs::remove_file(&file).or_else(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Ok(())
            } else {
                Err(e)
            }
        })
    };
    DATA.with(|v| {
        let mut d = v.borrow_mut();
        if saved.is_err() {
            d.status = "Could not save the update channel.".into();
            return;
        }
        d.channel = channel;
        d.status.clear();
        // Anything downloaded or still downloading belongs to the other channel.
        d.ready = None;
        d.job = None;
    });
    if saved.is_ok() && check {
        start("switch");
    }
}
pub fn init() {
    DATA.with(|v| {
        let mut d = v.borrow_mut();
        d.disabled = pref().exists();
        d.channel = saved_channel();
    });
    if enabled() {
        start("auto")
    }
}
pub fn enabled() -> bool {
    DATA.with(|v| !v.borrow().disabled)
}
pub fn toggle() {
    let disable = enabled();
    let file = pref();
    let result = if disable {
        fs::create_dir_all(file.parent().unwrap()).and_then(|_| fs::write(file, b"disabled"))
    } else {
        fs::remove_file(file)
    };
    DATA.with(|v| {
        let mut d = v.borrow_mut();
        if result.is_err() {
            d.status = "Could not save update settings.".into();
            return;
        }
        d.disabled = disable;
        if disable && d.automatic {
            d.ready = None;
            d.status = "Automatic updates off.".into();
        }
        if !disable {
            d.next = None
        }
    });
}
pub fn status() -> String {
    DATA.with(|v| {
        let d = v.borrow();
        if d.status.is_empty() {
            format!(
                "Installed version {CURRENT}  ·  following the {} build",
                d.channel.name()
            )
        } else {
            d.status.clone()
        }
    })
}
pub fn notes() -> String {
    DATA.with(|v| {
        v.borrow()
            .ready
            .as_ref()
            .map(|p| p.release.notes.clone())
            .unwrap_or_else(|| {
                "Checks at startup and daily. Updates install only when you approve.".into()
            })
    })
}
pub fn ready() -> bool {
    DATA.with(|v| v.borrow().ready.is_some())
}
pub fn start(action: &str) {
    DATA.with(|v| {
        let mut d = v.borrow_mut();
        if d.job.is_some() || d.ready.is_some() {
            return;
        }
        d.automatic = action == "auto";
        d.switching = action == "switch" || crate::release::version(CURRENT).is_some_and(|v|
            match d.channel { Channel::Testing => !v.is_testing(), Channel::Beta => v.is_testing(), Channel::Stable => v.is_beta() || v.is_testing() });
        let channel = d.channel;
        d.status = format!("Checking GitHub for the {} build…", channel.name());
        d.next = Some(Instant::now() + Duration::from_secs(86400));
        let (tx, rx) = mpsc::channel();
        let switching = d.switching;
        d.job = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(download(channel, switching));
        });
    });
}
pub unsafe fn restart() {
    if ready() {
        DATA.with(|v| v.borrow_mut().restart = true);
        PostQuitMessage(0);
    }
}
pub unsafe fn poll() {
    if DATA.with(|v| {
        let d = v.borrow();
        !d.disabled
            && d.next.is_none_or(|n| Instant::now() >= n)
            && d.ready.is_none()
            && d.job.is_none()
    }) {
        start("auto")
    }
    let notice=DATA.with(|v|{
 let mut d=v.borrow_mut();
 let result=match d.job.as_ref()?.try_recv(){Ok(r)=>r,Err(TryRecvError::Empty)=>return None,Err(_)=>Err("Could not finish the update check.")};
 d.job=None;
 if d.automatic && d.disabled{return None}
 match result{
 Err(e)=>{d.status=e.into();d.next=Some(Instant::now()+Duration::from_secs(3600));}
 Ok(None)=>d.status=if d.switching{format!("You're already on version {CURRENT}.")}else{format!("You're up to date. Version {CURRENT}  ·  {} build",d.channel.name())},
 Ok(Some(pkg))=>{
 let msg=if pkg.switching{
  format!("Switch to RustyFences {} ({} build)?\n\nThis replaces the version you are running now ({CURRENT}). Your fences and settings stay as they are.\n\n{}\n\nInstall now? RustyFences will close, install and reopen. Choose No to keep working. Nothing installs unless you approve; use Restart & install in Settings, About & updates, when ready.",pkg.release.version,pkg.channel.name(),pkg.release.notes)
 }else{
  format!("RustyFences {} is ready.\n\n{}\n\nInstall now? RustyFences will close, update and reopen. Choose No to keep working. Nothing installs unless you approve; use Restart & install in Settings, About & updates, when ready.",pkg.release.version,pkg.release.notes)
 };
 d.status=format!("Version {} verified. Ready to install.",pkg.release.version);
 d.ready=Some(pkg);return Some(msg)
 }}
 None});
    if let Some(msg) = notice {
        if MessageBoxW(
            nil(),
            wide(msg).as_ptr(),
            wide("RustyFences update").as_ptr(),
            MB_YESNO | MB_ICONINFORMATION | MB_SETFOREGROUND,
        ) == IDYES
        {
            restart()
        }
    }
}
pub unsafe fn on_exit() {
    let (p, restart) = DATA.with(|v| {
        let mut d = v.borrow_mut();
        (d.ready.take(), d.restart)
    });
    // Only an explicit Install now / Restart & install ever starts the installer.
    if let Some(p) = p.filter(|_| restart) {
        if let Err(e) = p.verify() {
            alert(nil(), e);
            return;
        }
        let mut cmd = std::process::Command::new(&p.path);
        cmd.args(["/S", "/RFUPDATE"]);
        if restart {
            cmd.arg("/RFRESTART");
        }
        if cmd.spawn().is_err() {
            alert(
                nil(),
                "Cannot start the installer. Download the update from GitHub.",
            );
        } else {
            std::mem::forget(p);
        }
    }
}
pub unsafe fn website(h: HWND) {
    let url = &format!(
        "https://github.com/N3rdmade/RustyFences/blob/{}/CHANGELOG.md",
        channel().branch()
    );
    if ShellExecuteW(
        h,
        wide("open").as_ptr(),
        wide(url).as_ptr(),
        null(),
        null(),
        SW_SHOWNORMAL,
    ) as isize
        <= 32
    {
        alert(h, url)
    }
}

