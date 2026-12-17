use super::*;
use crate::release::{Release, CURRENT, ROOT};
use std::{
    ffi::c_void,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};
use windows_sys::Win32::{Networking::WinHttp::*, Security::Cryptography::*};

type Result<T> = std::result::Result<T, &'static str>;
const NETWORK: &str = "Could not reach GitHub. Check your connection and retry.";
struct Handle(*mut c_void);
impl Handle {
    fn new(h: *mut c_void) -> Result<Self> {
        if h.is_null() {
            Err(NETWORK)
        } else {
            Ok(Self(h))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
pub(super) fn fetch(path: &str, limit: u64) -> Result<Vec<u8>> {
    unsafe {
        let session = Handle::new(WinHttpOpen(
            wide(concat!("RustyFences/", env!("CARGO_PKG_VERSION"))).as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 8000, 12000, 15000, 30000);
        let host = Handle::new(WinHttpConnect(
            session.0,
            wide("raw.githubusercontent.com").as_ptr(),
            443,
            0,
        ))?;
        let request = Handle::new(WinHttpOpenRequest(
            host.0,
            wide("GET").as_ptr(),
            wide(path).as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE | WINHTTP_FLAG_REFRESH,
        ))?;
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        if WinHttpSetOption(
            request.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&policy as *const u32).cast(),
            4,
        ) == 0
            || WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(request.0, nil()) == 0
        {
            return Err(NETWORK);
        }
        let mut status = 0u32;
        let mut length = 4;
        if WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut status as *mut u32).cast(),
            &mut length,
            nil(),
        ) == 0
        {
            return Err(NETWORK);
        }
        match status {
            200 => (),
            404 => return Err("Public update files are unavailable. Try again later."),
            _ => return Err(NETWORK),
        }
        let mut data = Vec::new();
        let mut chunk = [0u8; 32768];
        loop {
            let mut n = 0;
            if WinHttpReadData(
                request.0,
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                &mut n,
            ) == 0
            {
                return Err(NETWORK);
            }
            if n == 0 {
                break;
            }
            if data.len() as u64 + n as u64 > limit {
                return Err("Unexpected download size. Update stopped.");
            }
            data.extend_from_slice(&chunk[..n as usize]);
        }
        Ok(data)
    }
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
fn download() -> Result<Option<Package>> {
    let release = Release::parse(&fetch(&format!("{ROOT}/latest.json"), 8192)?)?;
    if !release.newer() {
        return Ok(None);
    }
    let data = fetch(&release.path(), release.bytes)?;
    if !release.accepts(&data, &digest(&data)?) {
        return Err("Invalid installer or checksum. Update stopped.");
    }
    let folder = config().with_file_name("Updates");
    fs::create_dir_all(&folder).map_err(|_| "Could not create the update folder.")?;
    let path = folder.join(format!("RustyFences-{}-Setup.exe", release.version));
    fs::write(&path, &data).map_err(|_| "Could not save the update.")?;
    let p = Package { release, path };
    p.verify()?;
    Ok(Some(p))
}
#[derive(Default)]
struct StateData {
    job: Option<Receiver<Result<Option<Package>>>>,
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
pub fn init() {
    DATA.with(|v| v.borrow_mut().disabled = pref().exists());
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
            format!("Installed version {CURRENT}")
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
        d.status = "Checking GitHub and downloading any new version…".into();
        d.next = Some(Instant::now() + Duration::from_secs(86400));
        let (tx, rx) = mpsc::channel();
        d.job = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(download());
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
 Ok(None)=>d.status=format!("You're up to date. Version {CURRENT}"),
 Ok(Some(pkg))=>{
 let msg=format!("RustyFences {} is ready.\n\n{}\n\nInstall now? RustyFences will close, update and reopen. Choose No to keep working. Nothing installs unless you approve; use Restart & install in Settings, About & updates, when ready.",pkg.release.version,pkg.release.notes);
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
    let url = "https://github.com/N3rdmade/RustyFences/blob/main/CHANGELOG.md";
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
