// One small HTTPS client (WinHTTP) shared by everything that downloads: the updater and the
// Steam icon picker. It only ever makes GET requests over HTTPS, never follows a redirect, and
// stops reading at a size limit.
use super::*;
use std::ffi::c_void;
use windows_sys::Win32::Networking::WinHttp::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// No connection, a refused request, or any other server answer.
    Network,
    /// The server answered 404.
    Missing,
    /// The answer was bigger than the limit that was asked for.
    TooLarge,
    /// The server refused the request (401 or 403), for instance because of a wrong key.
    Denied,
    /// The server says the page lives somewhere else. Nothing follows this by itself: the
    /// caller decides whether the new address is somewhere it may go.
    Moved(String),
}
struct Handle(*mut c_void);
impl Handle {
    fn new(h: *mut c_void) -> Result<Self, Failure> {
        if h.is_null() {
            Err(Failure::Network)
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
/// Downloads `https://host/path`. `fresh` asks for the live copy instead of a cached one.
pub fn get(host: &str, path: &str, limit: u64, fresh: bool) -> Result<Vec<u8>, Failure> {
    get_with(host, path, limit, fresh, "")
}
/// Like `get`, with extra request headers, each ending in `\r\n`. Callers must make sure
/// nothing in them comes from outside the program unchecked.
pub fn get_with(
    host: &str,
    path: &str,
    limit: u64,
    fresh: bool,
    headers: &str,
) -> Result<Vec<u8>, Failure> {
    unsafe {
        let session = Handle::new(WinHttpOpen(
            wide(concat!("RustyFences/", env!("CARGO_PKG_VERSION"))).as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 8000, 12000, 15000, 30000);
        let host = Handle::new(WinHttpConnect(session.0, wide(host).as_ptr(), 443, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            host.0,
            wide("GET").as_ptr(),
            wide(path).as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE | if fresh { WINHTTP_FLAG_REFRESH } else { 0 },
        ))?;
        let extra = wide(headers);
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        if WinHttpSetOption(
            request.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&policy as *const u32).cast(),
            4,
        ) == 0
            || WinHttpSendRequest(
                request.0,
                if headers.is_empty() { null() } else { extra.as_ptr() },
                if headers.is_empty() { 0 } else { u32::MAX },
                null(),
                0,
                0,
                0,
            ) == 0
            || WinHttpReceiveResponse(request.0, nil()) == 0
        {
            return Err(Failure::Network);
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
            return Err(Failure::Network);
        }
        match status {
            200 => (),
            404 => return Err(Failure::Missing),
            401 | 403 => return Err(Failure::Denied),
            301 | 302 | 303 | 307 | 308 => {
                let mut buf = [0u16; 1024];
                let mut bytes = (buf.len() * 2) as u32;
                if WinHttpQueryHeaders(
                    request.0,
                    WINHTTP_QUERY_LOCATION,
                    null(),
                    buf.as_mut_ptr().cast(),
                    &mut bytes,
                    nil(),
                ) == 0
                {
                    return Err(Failure::Network);
                }
                let n = (bytes / 2) as usize;
                return Err(Failure::Moved(String::from_utf16_lossy(&buf[..n.min(buf.len())])));
            }
            _ => return Err(Failure::Network),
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
                return Err(Failure::Network);
            }
            if n == 0 {
                break;
            }
            if data.len() as u64 + n as u64 > limit {
                return Err(Failure::TooLarge);
            }
            data.extend_from_slice(&chunk[..n as usize]);
        }
        Ok(data)
    }
}
