//! La red de la nube en Windows: WinHTTP (viene con Windows; es parte del crate `windows`, nada nuevo).

use windows::Win32::Networking::WinHttp::*;
use windows::core::{HSTRING, PCWSTR};

pub struct WinNet {
    session: *mut core::ffi::c_void,
}

// La sesión de WinHTTP se usa sólo desde el hilo de la nube.
unsafe impl Send for WinNet {}

impl WinNet {
    pub fn new() -> Option<WinNet> {
        let ua = HSTRING::from("PokeSurvivor-nativo");
        let session = unsafe { WinHttpOpen(&ua, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0) };
        if session.is_null() { None } else { Some(WinNet { session }) }
    }
}

impl Drop for WinNet {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.session);
        }
    }
}

/// Cierra un manejador al salir.
struct H(*mut core::ffi::c_void);
impl Drop for H {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

impl crate::nube::Net for WinNet {
    fn req(&mut self, method: &str, url: &str, headers: &[(&str, &str)], body: &str) -> Result<(u16, String), String> {
        let rest = url.strip_prefix("https://").ok_or("net")?;
        let (host, path) = rest.split_once('/').map(|(h, p)| (h, format!("/{p}"))).unwrap_or((rest, "/".into()));
        unsafe {
            let con = H(WinHttpConnect(self.session, &HSTRING::from(host), INTERNET_DEFAULT_HTTPS_PORT, 0));
            if con.0.is_null() {
                return Err("net".into());
            }
            let req = H(WinHttpOpenRequest(con.0, &HSTRING::from(method), &HSTRING::from(path.as_str()), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE));
            if req.0.is_null() {
                return Err("net".into());
            }
            let hdr: String = headers.iter().map(|(k, v)| format!("{k}: {v}\r\n")).collect();
            let hdr: Vec<u16> = hdr.encode_utf16().collect();
            let b = body.as_bytes();
            let ptr = if b.is_empty() { None } else { Some(b.as_ptr() as *const core::ffi::c_void) };
            WinHttpSendRequest(req.0, if hdr.is_empty() { None } else { Some(&hdr) }, ptr, b.len() as u32, b.len() as u32, 0).map_err(|_| "net".to_string())?;
            WinHttpReceiveResponse(req.0, std::ptr::null_mut()).map_err(|_| "net".to_string())?;
            let mut code: u32 = 0;
            let mut len = 4u32;
            WinHttpQueryHeaders(req.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut code as *mut u32 as *mut _), &mut len, std::ptr::null_mut())
                .map_err(|_| "net".to_string())?;
            let mut out: Vec<u8> = vec![];
            loop {
                let mut avail = 0u32;
                if WinHttpQueryDataAvailable(req.0, &mut avail).is_err() || avail == 0 {
                    break;
                }
                let start = out.len();
                out.resize(start + avail as usize, 0);
                let mut got = 0u32;
                if WinHttpReadData(req.0, out[start..].as_mut_ptr() as *mut _, avail, &mut got).is_err() {
                    return Err("net".into());
                }
                out.truncate(start + got as usize);
                if got == 0 {
                    break;
                }
            }
            Ok((code as u16, String::from_utf8_lossy(&out).into_owned()))
        }
    }
}
