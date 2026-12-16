use super::*;
use std::io::{BufRead, BufReader};
use std::process::Stdio;
use std::sync::mpsc::{self, Receiver, TryRecvError};
thread_local! {
 static JOB:RefCell<Option<Receiver<String>>>=const{RefCell::new(None)};
 static STATUS:RefCell<String>=RefCell::new("Ready to check your private GitHub repository.".to_owned());
}
pub fn status() -> String {
    STATUS.with(|s| s.borrow().clone())
}
pub fn start(action: &'static str) {
    if JOB.with(|j| j.borrow().is_some()) {
        return;
    }
    let (tx, rx) = mpsc::channel();
    JOB.with(|j| *j.borrow_mut() = Some(rx));
    STATUS.with(|s| {
        *s.borrow_mut() = match action {
            "download" => "Downloading and checking the installer…",
            "login" => "Opening GitHub sign-in…",
            _ => "Checking GitHub…",
        }
        .into()
    });
    std::thread::spawn(move || {
        let Ok(mut child) = widgets::powershell(include_str!("update.ps1"))
            .env("RF_PID", std::process::id().to_string())
            .env("RUSTY_CURRENT", env!("CARGO_PKG_VERSION"))
            .env("RF_ACTION", action)
            .stdout(Stdio::piped())
            .spawn()
        else {
            return;
        };
        let mut line = String::new();
        if BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .is_ok()
            && !line.trim().is_empty()
        {
            let _ = tx.send(line.trim().to_owned());
        }
        let _ = child.wait();
    });
}
pub unsafe fn poll() {
    let response = JOB.with(|j| {
        let mut j = j.borrow_mut();
        let msg = match j.as_ref()?.try_recv() {
            Ok(v) => v,
            Err(TryRecvError::Empty) => return None,
            Err(_) => "Update check failed. Check PowerShell or open GitHub below.".into(),
        };
        *j = None;
        Some(msg)
    });
    if let Some(msg) = response {
        if msg == "RESTART" {
            PostQuitMessage(0);
        }
        STATUS.with(|s| *s.borrow_mut() = msg)
    }
}
pub unsafe fn website(h: HWND, cli: bool) {
    let url = if cli {
        "https://cli.github.com/"
    } else {
        "https://github.com/N3rdmade/RustyFences#updates"
    };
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
