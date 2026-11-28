//! The shell's HTTP client (text fetches, file downloads, retries) on WinHTTP.
//!
//! WinHTTP and Windows' own SHA-1 (BCrypt) rather than reqwest + rustls: no new crates, the system's TLS
//! stack and certificate store, nothing to keep patched. Same choice as WIC for screenshots.
//!
//! A first try plus two retries waiting 1.5 s then 4 s; network faults, 408, 429 and 5xx are asked again,
//! any other status is final at once; the final network error names the host and the number of tries;
//! `.part` file, SHA-1 check, then a replacing rename. No proxy (`NO_PROXY`), HTTP/1.1 only, and a 30 s
//! stall timeout on each body read (a body that stops mid-file would otherwise hang Play forever; here it
//! becomes a retried network fault).

use std::fs;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

const CONNECT_TIMEOUT_MS: i32 = 30_000;
const RESPONSE_TIMEOUT_MS: i32 = 30_000;

/// Per-request options for [`Client::exchange_full`] (the backend.call ask). `follow` false = a 3xx is answered,
/// not followed. `timeout_ms` = the caller's timeout, applied to every
/// WinHTTP phase of this one request instead of the 30 s session defaults. WinHTTP rounds it UP to a ~4 s tick
/// (6 s gives up at 8 s; anything under 4 s at 4 s) - close to the caller's deadline, never the 30 s + 30 s default.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReqOpts {
    pub follow: bool,
    pub timeout_ms: Option<i32>,
    /// Ask for the body from this byte on (`Range: bytes=N-`). A server that ignores it and answers 200 gets its
    /// body left UNREAD (the caller restarts from byte 0 itself), so a full body is never appended to a partial file.
    pub range_from: Option<u64>,
}

impl Default for ReqOpts {
    fn default() -> Self {
        ReqOpts { follow: true, timeout_ms: None, range_from: None }
    }
}
const RETRY_WAITS_MS: [u64; 2] = [1_500, 4_000];
/// [`Client::download_resume_to`]: waits between tries that made NO progress. A try that got any bytes resets the
/// count, because resuming costs nothing - only a line that delivers nothing at all should end the download.
const RESUME_WAITS_MS: [u64; 5] = [1_500, 4_000, 8_000, 15_000, 30_000];
/// A hard ceiling on tries, progress or not, so a line that trickles a few bytes a minute cannot pin a thread.
const RESUME_MAX_TRIES: usize = 60;

/// A refusal the server answered (`HttpStatusException`) or a network fault (`IOException`).
#[derive(Debug)]
pub enum Fault {
    Status(String, u32),
    Network(String),
}

impl Fault {
    fn retryable(&self) -> bool {
        match self {
            Fault::Status(_, s) => *s == 408 || *s == 429 || *s >= 500,
            Fault::Network(_) => true,
        }
    }
}

/// One WinHTTP session for a whole step, so connections are kept alive across thousands of small files.
///
/// The session is SHARED per User-Agent for the life of the process.
/// WinHTTP keeps its keep-alive pool on the session handle, and almost every caller builds a `Client::new()` for
/// one request - so each backend call used to open a fresh TCP + TLS connection, about 0.1-0.15 s on top of the
/// ~0.06 s request itself. One shared session lets them reuse a warm connection. A WinHTTP session is safe to use
/// from many threads at once (gamefiles.rs already shares one across its workers), and nothing sets an option on
/// the session after it is opened - per-request timeouts go on the request handle.
#[derive(Clone)]
pub struct Client {
    session: std::sync::Arc<win::Handle>,
}

fn shared_session(agent: &str) -> Result<std::sync::Arc<win::Handle>, String> {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, OnceLock};
    static SESSIONS: OnceLock<Mutex<HashMap<String, Arc<win::Handle>>>> = OnceLock::new();
    let mut map = SESSIONS.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap_or_else(|p| p.into_inner());
    if let Some(s) = map.get(agent) {
        return Ok(s.clone());
    }
    let s = Arc::new(win::open_session(agent)?);
    map.insert(agent.to_string(), s.clone());
    Ok(s)
}

impl Client {
    pub fn new() -> Result<Client, String> {
        Client::with_agent("SourClient")
    }

    /// A session that names itself - Modrinth asks every client for a unique User-Agent.
    pub fn with_agent(agent: &str) -> Result<Client, String> {
        Ok(Client { session: shared_session(agent)? })
    }

    /// A text GET (retried): the Modrinth API, and version.rs's manifest fetch.
    pub fn get_text(&self, url: &str) -> Result<String, String> {
        let bytes = self.with_retries(url, || {
            let mut out = Vec::new();
            self.get(url, Some("Accept: application/json,text/plain,*/*"), &mut out, "GET failed for", url)?;
            Ok(out)
        })?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// POST a JSON body and read the JSON answer, retried like a GET (only idempotent lookups use it:
    /// Modrinth's `version_files`).
    pub fn post_json(&self, url: &str, body: &str) -> Result<String, String> {
        let bytes = self.with_retries(url, || {
            let mut out = Vec::new();
            self.send(url, "POST", Some("Accept: application/json\r\nContent-Type: application/json"), Some(body.as_bytes()), &mut out, "POST failed for", url)?;
            Ok(out)
        })?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// The network half of a file download: GET `url` into `temp` (replacing it), with retries.
    pub fn download_to(&self, url: &str, temp: &Path) -> Result<(), String> {
        self.with_retries(url, || {
            // Opened on the first byte of a 2xx body: a refused request leaves no `.part` behind.
            let mut file = LazyFile { path: temp, file: None };
            self.get(url, None, &mut file, "Download failed for", url)?;
            file.finish().map_err(|e| Fault::Network(format!("{}: {e}", temp.display())))
        })
    }

    /// `download_to`, keeping the final HTTP status apart from a network fault:
    /// the update delta treats a 4xx as "this file was never published", a dropped line as a failed check.
    pub fn download_status_to(&self, url: &str, temp: &Path) -> Result<(), (String, Option<u32>)> {
        self.with_retries_status(url, || {
            let mut file = LazyFile { path: temp, file: None };
            self.get(url, None, &mut file, "Download failed for", url)?;
            file.finish().map_err(|e| Fault::Network(format!("{}: {e}", temp.display())))
        })
    }

    /// GET `url` into `part`, CONTINUING it: bytes already in `part` are kept and only the rest is asked for
    /// (`Range: bytes=N-`), across retries within this call and across calls (a later check finds the same `part`).
    /// The update downloads use it - a dropped line used to throw the partial file away and the next check
    /// started from byte 0, which on a capped plan is the whole monthly allowance gone.
    ///
    /// `expected`: the final size when known (the delta index's entries); a `part` that already holds that many
    /// bytes is returned without a request, and one holding more is started over. The CALLER checks the hash: a
    /// resumed file is only as good as what was there before, so a mismatch must go back to byte 0 once.
    /// A server that ignores Range (200) restarts at byte 0; 416 (nothing left to send) is taken as complete
    /// for the hash to judge. Err keeps `part` on disk, so a network drop stays a FAILED check with nothing lost.
    pub fn download_resume_to(&self, url: &str, part: &Path, expected: Option<u64>) -> Result<(), (String, Option<u32>)> {
        let host = split_url(url).map(|p| p.host).unwrap_or_else(|| url.to_string());
        let mut idle = 0usize;
        let mut tries = 0usize;
        loop {
            tries += 1;
            let have = fs::metadata(part).map(|m| m.len()).unwrap_or(0);
            if let Some(size) = expected {
                if have == size {
                    return Ok(());
                }
                if have > size {
                    fs::remove_file(part).map_err(|e| (format!("{}: {e}", part.display()), None))?;
                    continue;
                }
            }
            let fault = match self.resume_once(url, part, have) {
                Ok(()) => return Ok(()),
                Err(f) => f,
            };
            let now = fs::metadata(part).map(|m| m.len()).unwrap_or(0);
            if now > have {
                idle = 0;
            }
            if !fault.retryable() || idle >= RESUME_WAITS_MS.len() || tries >= RESUME_MAX_TRIES {
                return Err(match fault {
                    Fault::Status(msg, status) => (msg, Some(status)),
                    Fault::Network(msg) => (format!("{msg} ({host}, {tries} tries, {now} bytes kept)"), None),
                });
            }
            std::thread::sleep(Duration::from_millis(RESUME_WAITS_MS[idle]));
            idle += 1;
        }
    }

    /// One try of [`Client::download_resume_to`] from byte `have`.
    fn resume_once(&self, url: &str, part: &Path, have: u64) -> Result<(), Fault> {
        let parts = split_url(url).ok_or_else(|| Fault::Network(format!("Unsupported URL: {url}")))?;
        let opts = ReqOpts { range_from: Some(have).filter(|&h| h > 0), ..ReqOpts::default() };
        let mut file = AppendFile { path: part, offset: have, file: None };
        let mut raw = String::new();
        let status = win::send(&self.session, "GET", &parts, None, None, &mut file, false, Some(&mut raw), opts)?;
        match status {
            206 if have > 0 => {
                // The server must be answering from where we are; anything else is not this file's tail.
                let from = parse_headers(&raw)
                    .into_iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("Content-Range"))
                    .and_then(|(_, v)| v.strip_prefix("bytes ").and_then(|r| r.split('-').next()).and_then(|n| n.trim().parse::<u64>().ok()));
                if from != Some(have) {
                    drop(file);
                    let _ = fs::remove_file(part);
                    return Err(Fault::Network(format!("Download of {url} resumed at the wrong place; starting over")));
                }
                file.finish().map_err(|e| Fault::Network(format!("{}: {e}", part.display())))?;
                drop(file);
                whole(part, have, &raw, url)
            }
            // A Range was asked and ignored: the body was left unread. Start over from byte 0.
            200 if have > 0 => {
                drop(file);
                fs::remove_file(part).map_err(|e| Fault::Network(format!("{}: {e}", part.display())))?;
                self.resume_once(url, part, 0)
            }
            416 if have > 0 => Ok(()),
            s if (200..300).contains(&s) => {
                file.finish().map_err(|e| Fault::Network(format!("{}: {e}", part.display())))?;
                drop(file);
                whole(part, 0, &raw, url)
            }
            s => Err(Fault::Status(format!("Download failed for {url} with HTTP {s}"), s)),
        }
    }

    /// One GET into `temp`, no retry (CoreModService.download): Ok(None) = 2xx written (the file is created on the
    /// first body byte, or empty for an empty body); Ok(Some(status)) = refused, nothing written; Err = network fault.
    pub fn once_to_file(&self, url: &str, temp: &Path) -> Result<Option<u32>, String> {
        let mut file = LazyFile { path: temp, file: None };
        let status = self.once(url, None, &mut file)?;
        if !(200..300).contains(&status) {
            return Ok(Some(status));
        }
        file.finish().map_err(|e| format!("{}: {e}", temp.display()))?;
        Ok(None)
    }

    /// One GET for text, no retry (CoreModService's manifest request): Ok(Ok(body)) / Ok(Err(status)) / Err(fault).
    pub fn once_text(&self, url: &str, header: Option<&str>) -> Result<Result<String, u32>, String> {
        let mut out = Vec::new();
        let status = self.once(url, header, &mut out)?;
        if !(200..300).contains(&status) {
            return Ok(Err(status));
        }
        Ok(Ok(String::from_utf8_lossy(&out).into_owned()))
    }

    /// One POST for text, no retry: Ok(Ok(body)) / Ok(Err(status)) / Err(fault). For a proxy that does its own
    /// retrying and caching (the backend's CurseForge routes), where a retry here would only add delay.
    pub fn once_post_text(&self, url: &str, header: &str, body: &str) -> Result<Result<String, u32>, String> {
        let parts = split_url(url).ok_or_else(|| format!("Unsupported URL: {url}"))?;
        let mut out = Vec::new();
        let status = win::send(&self.session, "POST", &parts, Some(header), Some(body.as_bytes()), &mut out, false, None, ReqOpts::default()).map_err(|f| match f {
            Fault::Network(m) | Fault::Status(m, _) => m,
        })?;
        if !(200..300).contains(&status) {
            return Ok(Err(status));
        }
        Ok(Ok(String::from_utf8_lossy(&out).into_owned()))
    }

    /// [`Client::exchange`] with the response headers and the body as bytes (the backend.call ask: images, and
    /// the one caller that reads `X-Sour-Cape-Anim`). `opts`: see [`ReqOpts`].
    pub fn exchange_full(&self, method: &str, url: &str, header: Option<&str>, body: Option<&[u8]>, opts: ReqOpts) -> Result<(u32, Vec<(String, String)>, Vec<u8>), String> {
        let parts = split_url(url).ok_or_else(|| format!("Unsupported URL: {url}"))?;
        let mut out = Vec::new();
        let mut raw = String::new();
        let status = win::send(&self.session, method, &parts, header, body, &mut out, true, Some(&mut raw), opts).map_err(|f| match f {
            Fault::Network(m) | Fault::Status(m, _) => m,
        })?;
        Ok((status, parse_headers(&raw), out))
    }

    /// One request, any method, status AND body whatever the status, no retry. `header` is CRLF-separated.
    /// For the sign-in chain (`msauth.rs`), which decides retries itself and reads error bodies.
    pub fn exchange(&self, method: &str, url: &str, header: Option<&str>, body: Option<&[u8]>) -> Result<(u32, String), String> {
        let parts = split_url(url).ok_or_else(|| format!("Unsupported URL: {url}"))?;
        let mut out = Vec::new();
        let status = win::send(&self.session, method, &parts, header, body, &mut out, true, None, ReqOpts::default()).map_err(|f| match f {
            Fault::Network(m) | Fault::Status(m, _) => m,
        })?;
        Ok((status, String::from_utf8_lossy(&out).into_owned()))
    }

    /// A long-lived GET read as it ARRIVES (server-sent events): `on_status` gets the status once the headers are
    /// in, then `sink` every chunk the moment WinHTTP has it (QueryDataAvailable, not a full-buffer read). A sink
    /// error ends the request, which is how the caller closes the stream. `stall_ms` bounds a read that gets
    /// nothing at all (a keep-alive must arrive inside it). Ok(status) when the server ends the stream.
    pub fn stream(&self, url: &str, header: &str, stall_ms: i32, on_status: &mut dyn FnMut(u32), sink: &mut dyn Write) -> Result<u32, String> {
        let parts = split_url(url).ok_or_else(|| format!("Unsupported URL: {url}"))?;
        win::stream(&self.session, &parts, header, stall_ms, on_status, sink).map_err(|f| match f {
            Fault::Network(m) | Fault::Status(m, _) => m,
        })
    }

    fn once(&self, url: &str, header: Option<&str>, sink: &mut dyn Write) -> Result<u32, String> {
        let parts = split_url(url).ok_or_else(|| format!("Unsupported URL: {url}"))?;
        win::send(&self.session, "GET", &parts, header, None, sink, false, None, ReqOpts::default()).map_err(|f| match f {
            Fault::Network(m) | Fault::Status(m, _) => m,
        })
    }

    fn with_retries<T>(&self, url: &str, call: impl FnMut() -> Result<T, Fault>) -> Result<T, String> {
        self.with_retries_status(url, call).map_err(|(msg, _)| msg)
    }

    /// `with_retries`, keeping the final status: (message, Some(status)) = the server refused, None = network.
    fn with_retries_status<T>(&self, url: &str, mut call: impl FnMut() -> Result<T, Fault>) -> Result<T, (String, Option<u32>)> {
        let host = split_url(url).map(|p| p.host).unwrap_or_else(|| url.to_string());
        let mut attempt = 0usize;
        loop {
            match call() {
                Ok(v) => return Ok(v),
                Err(fault) => {
                    if attempt >= RETRY_WAITS_MS.len() || !fault.retryable() {
                        return Err(match fault {
                            Fault::Status(msg, status) => (msg, Some(status)),
                            Fault::Network(msg) => (format!("{msg} ({host}, {} tries)", attempt + 1), None),
                        });
                    }
                    std::thread::sleep(Duration::from_millis(RETRY_WAITS_MS[attempt]));
                    attempt += 1;
                }
            }
        }
    }

    fn get(&self, url: &str, header: Option<&str>, sink: &mut dyn Write, verb: &str, shown: &str) -> Result<(), Fault> {
        self.send(url, "GET", header, None, sink, verb, shown)
    }

    #[allow(clippy::too_many_arguments)]
    fn send(&self, url: &str, method: &str, header: Option<&str>, body: Option<&[u8]>, sink: &mut dyn Write, verb: &str, shown: &str) -> Result<(), Fault> {
        let parts = split_url(url).ok_or_else(|| Fault::Network(format!("Unsupported URL: {url}")))?;
        let status = win::send(&self.session, method, &parts, header, body, sink, false, None, ReqOpts::default())?;
        if !(200..300).contains(&status) {
            return Err(Fault::Status(format!("{verb} {shown} with HTTP {status}"), status));
        }
        Ok(())
    }
}

struct LazyFile<'a> {
    path: &'a Path,
    file: Option<fs::File>,
}

impl LazyFile<'_> {
    fn open(&mut self) -> std::io::Result<&mut fs::File> {
        if self.file.is_none() {
            self.file = Some(fs::File::create(self.path)?);
        }
        Ok(self.file.as_mut().unwrap())
    }
    /// An empty 2xx body still makes an (empty) file, as Files.copy does.
    fn finish(&mut self) -> std::io::Result<()> {
        self.open()?.flush()
    }
}

impl Write for LazyFile<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.open()?.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        match self.file.as_mut() {
            Some(f) => f.flush(),
            None => Ok(()),
        }
    }
}

/// Did this try deliver everything the server promised? A dropped line does not always surface as a read error -
/// WinHTTP can end the body quietly - so a part shorter than `from + Content-Length` is a network fault (the bytes
/// stay for the next try), never a finished download. Found by the flaky-server test.
fn whole(part: &Path, from: u64, raw_headers: &str, url: &str) -> Result<(), Fault> {
    let promised = parse_headers(raw_headers)
        .into_iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("Content-Length"))
        .and_then(|(_, v)| v.trim().parse::<u64>().ok());
    let Some(promised) = promised else { return Ok(()) };
    let got = fs::metadata(part).map(|m| m.len()).unwrap_or(0);
    if got < from + promised {
        return Err(Fault::Network(format!("Download of {url} stopped early ({got} of {} bytes)", from + promised)));
    }
    Ok(())
}

/// The sink of a resumed download: opens `path` on the first body byte and writes from `offset` on (0 = a fresh
/// file, truncated). Every write goes straight to the file, so whatever arrived before a drop is still there.
struct AppendFile<'a> {
    path: &'a Path,
    offset: u64,
    file: Option<fs::File>,
}

impl AppendFile<'_> {
    fn open(&mut self) -> std::io::Result<&mut fs::File> {
        if self.file.is_none() {
            let f = if self.offset == 0 {
                fs::File::create(self.path)?
            } else {
                let f = fs::OpenOptions::new().write(true).open(self.path)?;
                // Drop anything past what we counted (a torn last write), then continue at the end.
                f.set_len(self.offset)?;
                use std::io::Seek;
                let mut f = f;
                f.seek(std::io::SeekFrom::Start(self.offset))?;
                f
            };
            self.file = Some(f);
        }
        Ok(self.file.as_mut().unwrap())
    }
    fn finish(&mut self) -> std::io::Result<()> {
        self.open()?.flush()
    }
}

impl Write for AppendFile<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.open()?.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        match self.file.as_mut() {
            Some(f) => f.flush(),
            None => Ok(()),
        }
    }
}

pub struct UrlParts {
    pub secure: bool,
    pub host: String,
    pub port: u16,
    /// Path plus query, always starting with '/'.
    pub path: String,
}

/// A raw header block (status line first, CRLF lines) as (name, value) pairs, in order. The status line and
/// anything without a colon are skipped.
pub fn parse_headers(raw: &str) -> Vec<(String, String)> {
    raw.split("\r\n")
        .skip(1)
        .filter_map(|line| line.split_once(':').map(|(k, v)| (k.trim().to_string(), v.trim().to_string())))
        .filter(|(k, _)| !k.is_empty())
        .collect()
}

pub fn split_url(url: &str) -> Option<UrlParts> {
    let (secure, rest) = if let Some(r) = url.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = url.strip_prefix("http://") {
        (false, r)
    } else {
        return None;
    };
    let (authority, path) = match rest.find(['/', '?']) {
        Some(i) if rest.as_bytes()[i] == b'/' => (&rest[..i], rest[i..].to_string()),
        Some(i) => (&rest[..i], format!("/{}", &rest[i..])),
        None => (rest, "/".to_string()),
    };
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() && p.chars().all(|c| c.is_ascii_digit()) && !p.is_empty() => (h, p.parse().ok()?),
        _ => (authority, if secure { 443 } else { 80 }),
    };
    if host.is_empty() {
        return None;
    }
    Some(UrlParts { secure, host: host.to_string(), port, path })
}

/// A file's SHA-1, lowercase hex.
pub fn sha1_file(path: &Path) -> Result<String, String> {
    digest_file(path, "SHA-1")
}

/// A digest on Windows' own CNG (BCrypt): the algorithms `MessageDigest` offers that sha2 does not cover here.
#[cfg(windows)]
pub struct Digest(windows::Win32::Security::Cryptography::BCRYPT_HASH_HANDLE, usize);

#[cfg(windows)]
impl Digest {
    /// `name` as `CoreModService.normalizedAlgorithm` spells it: SHA-1, MD5, SHA-384.
    pub fn new(name: &str) -> Result<Digest, String> {
        use windows::Win32::Security::Cryptography::*;
        let (alg, len) = match name {
            "SHA-1" => (BCRYPT_SHA1_ALG_HANDLE, 20),
            "MD5" => (BCRYPT_MD5_ALG_HANDLE, 16),
            "SHA-384" => (BCRYPT_SHA384_ALG_HANDLE, 48),
            other => return Err(format!("Unsupported checksum algorithm: {other}")),
        };
        let mut h = BCRYPT_HASH_HANDLE::default();
        let st = unsafe { BCryptCreateHash(alg, &mut h, None, None, 0) };
        if st.is_err() {
            return Err(format!("{name} not available ({:#x})", st.0));
        }
        Ok(Digest(h, len))
    }
    pub fn update(&mut self, data: &[u8]) -> Result<(), String> {
        let st = unsafe { windows::Win32::Security::Cryptography::BCryptHashData(self.0, data, 0) };
        if st.is_err() {
            return Err(format!("hash failed ({:#x})", st.0));
        }
        Ok(())
    }
    pub fn hex(self) -> Result<String, String> {
        let mut out = vec![0u8; self.1];
        let st = unsafe { windows::Win32::Security::Cryptography::BCryptFinishHash(self.0, &mut out, 0) };
        if st.is_err() {
            return Err(format!("hash failed ({:#x})", st.0));
        }
        Ok(out.iter().map(|b| format!("{b:02x}")).collect())
    }
}

#[cfg(windows)]
impl Drop for Digest {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Security::Cryptography::BCryptDestroyHash(self.0);
        }
    }
}

/// Off Windows: the same three algorithms from RustCrypto (sha1, md-5, sha2).
#[cfg(not(windows))]
pub enum Digest {
    Sha1(sha1::Sha1),
    Md5(md5::Md5),
    Sha384(sha2::Sha384),
}
#[cfg(not(windows))]
impl Digest {
    pub fn new(name: &str) -> Result<Digest, String> {
        use sha2::Digest as _;
        Ok(match name {
            "SHA-1" => Digest::Sha1(sha1::Sha1::new()),
            "MD5" => Digest::Md5(md5::Md5::new()),
            "SHA-384" => Digest::Sha384(sha2::Sha384::new()),
            other => return Err(format!("Unsupported checksum algorithm: {other}")),
        })
    }
    pub fn update(&mut self, data: &[u8]) -> Result<(), String> {
        use sha2::Digest as _;
        match self {
            Digest::Sha1(h) => h.update(data),
            Digest::Md5(h) => h.update(data),
            Digest::Sha384(h) => h.update(data),
        }
        Ok(())
    }
    pub fn hex(self) -> Result<String, String> {
        use sha2::Digest as _;
        let bytes: Vec<u8> = match self {
            Digest::Sha1(h) => h.finalize().to_vec(),
            Digest::Md5(h) => h.finalize().to_vec(),
            Digest::Sha384(h) => h.finalize().to_vec(),
        };
        Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
    }
}

/// The algorithms `Digest` serves.
pub fn digest_supported(name: &str) -> bool {
    matches!(name, "SHA-1" | "MD5" | "SHA-384")
}

/// Lowercase hex of `path` under `name` (SHA-1, MD5, SHA-384).
pub fn digest_file(path: &Path, name: &str) -> Result<String, String> {
    use std::io::Read;
    let mut hasher = Digest::new(name)?;
    let mut file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("{}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n])?;
    }
    hasher.hex()
}

#[cfg(windows)]
mod win {
    use super::{Fault, UrlParts, CONNECT_TIMEOUT_MS, RESPONSE_TIMEOUT_MS};
    use std::ffi::c_void;
    use std::io::Write;
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Networking::WinHttp::*;

    pub struct Handle(*mut c_void);
    // WinHTTP handles may be used from any thread. A synchronous session is shared by the parallel asset
    // workers (gamefiles.rs); each request gets its own connect + request handles.
    unsafe impl Send for Handle {}
    unsafe impl Sync for Handle {}
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    fn last_error(what: &str) -> Fault {
        let code = windows::core::Error::from_win32().code().0 as u32 & 0xFFFF;
        let name = match code {
            12002 => "timed out",
            12007 => "host not found",
            12029 => "cannot connect",
            12030 => "connection aborted",
            12031 => "connection reset",
            12152 => "invalid server response",
            12175 => "TLS failure",
            _ => "network error",
        };
        Fault::Network(format!("{what}: {name} (WinHTTP {code})"))
    }

    pub fn open_session(agent: &str) -> Result<Handle, String> {
        let h = unsafe { WinHttpOpen(&HSTRING::from(agent), WINHTTP_ACCESS_TYPE_NO_PROXY, PCWSTR::null(), PCWSTR::null(), 0) };
        if h.is_null() {
            return Err("WinHttpOpen failed".into());
        }
        unsafe {
            // resolve, connect, send, receive. Receive covers the headers AND each body read.
            let _ = WinHttpSetTimeouts(h, CONNECT_TIMEOUT_MS, CONNECT_TIMEOUT_MS, RESPONSE_TIMEOUT_MS, RESPONSE_TIMEOUT_MS);
        }
        Ok(Handle(h))
    }

    /// `error_body`: also read a non-2xx body (sign-in reads `authorization_pending` off a 400); off, it is
    /// left unread.
    /// `raw_headers`: when given, receives the response's header block (CRLF lines, status line first).
    #[allow(clippy::too_many_arguments)]
    /// `opts.follow`: false sets WINHTTP_OPTION_REDIRECT_POLICY_NEVER, so a 3xx comes back as itself (Location and
    /// all) instead of being followed - for a request carrying a bearer that must not be replayed to wherever a
    /// redirect points.
    pub fn send(session: &Handle, method: &str, url: &UrlParts, header: Option<&str>, body: Option<&[u8]>, sink: &mut dyn Write, error_body: bool, raw_headers: Option<&mut String>, opts: super::ReqOpts) -> Result<u32, Fault> {
        let connect = Handle(unsafe { WinHttpConnect(session.0, &HSTRING::from(url.host.as_str()), url.port, 0) });
        if connect.0.is_null() {
            return Err(last_error("connect"));
        }
        let flags = if url.secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let request = Handle(unsafe {
            WinHttpOpenRequest(connect.0, &HSTRING::from(method), &HSTRING::from(url.path.as_str()), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags)
        });
        if request.0.is_null() {
            return Err(last_error("request"));
        }
        if let Some(ms) = opts.timeout_ms.filter(|ms| *ms > 0) {
            unsafe { WinHttpSetTimeouts(request.0, ms, ms, ms, ms) }.map_err(|_| last_error("timeouts"))?;
            // Waiting for the response HEADERS has its own timer, which WinHttpSetTimeouts does not set.
            let wait = (ms as u32).to_ne_bytes();
            unsafe { WinHttpSetOption(Some(request.0 as *const c_void), WINHTTP_OPTION_RECEIVE_RESPONSE_TIMEOUT, Some(&wait)) }.map_err(|_| last_error("response timeout"))?;
        }
        if !opts.follow {
            let never = WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes();
            unsafe { WinHttpSetOption(Some(request.0 as *const c_void), WINHTTP_OPTION_REDIRECT_POLICY, Some(&never)) }.map_err(|_| last_error("redirect policy"))?;
        }
        let ranged = opts.range_from.map(|from| match header {
            Some(h) if !h.is_empty() => format!("{h}\r\nRange: bytes={from}-"),
            _ => format!("Range: bytes={from}-"),
        });
        let header = ranged.as_deref().or(header);
        let headers: Option<Vec<u16>> = header.map(|h| h.encode_utf16().collect());
        unsafe {
            let (data, len) = match body {
                Some(b) => (Some(b.as_ptr() as *const c_void), b.len() as u32),
                None => (None, 0),
            };
            WinHttpSendRequest(request.0, headers.as_deref(), data, len, len, 0).map_err(|_| last_error("send"))?;
            WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(|_| last_error("response"))?;
        }
        let mut status: u32 = 0;
        let mut len = std::mem::size_of::<u32>() as u32;
        unsafe {
            WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut status as *mut u32 as *mut c_void),
                &mut len,
                std::ptr::null_mut(),
            )
            .map_err(|_| last_error("status"))?;
        }
        if let Some(out) = raw_headers {
            let mut size: u32 = 0;
            unsafe {
                // Size probe: fails with ERROR_INSUFFICIENT_BUFFER and sets `size` in bytes.
                let _ = WinHttpQueryHeaders(request.0, WINHTTP_QUERY_RAW_HEADERS_CRLF, PCWSTR::null(), None, &mut size, std::ptr::null_mut());
            }
            if size > 0 {
                let mut wide = vec![0u16; (size as usize).div_ceil(2)];
                unsafe {
                    if WinHttpQueryHeaders(request.0, WINHTTP_QUERY_RAW_HEADERS_CRLF, PCWSTR::null(), Some(wide.as_mut_ptr() as *mut c_void), &mut size, std::ptr::null_mut()).is_ok() {
                        *out = String::from_utf16_lossy(&wide[..(size as usize / 2)]);
                    }
                }
            }
        }
        if !error_body && !(200..300).contains(&status) {
            return Ok(status); // body not read
        }
        if opts.range_from.is_some() && status == 200 {
            return Ok(status); // Range ignored: the caller starts over rather than append a whole file
        }
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut read: u32 = 0;
            unsafe {
                WinHttpReadData(request.0, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut read).map_err(|_| last_error("read"))?;
            }
            if read == 0 {
                break;
            }
            sink.write_all(&buf[..read as usize]).map_err(|e| Fault::Network(e.to_string()))?;
        }
        Ok(status)
    }

    /// See `Client::stream`.
    pub fn stream(session: &Handle, url: &UrlParts, header: &str, stall_ms: i32, on_status: &mut dyn FnMut(u32), sink: &mut dyn Write) -> Result<u32, Fault> {
        let connect = Handle(unsafe { WinHttpConnect(session.0, &HSTRING::from(url.host.as_str()), url.port, 0) });
        if connect.0.is_null() {
            return Err(last_error("connect"));
        }
        let flags = if url.secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let request = Handle(unsafe { WinHttpOpenRequest(connect.0, &HSTRING::from("GET"), &HSTRING::from(url.path.as_str()), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags) });
        if request.0.is_null() {
            return Err(last_error("request"));
        }
        unsafe { WinHttpSetTimeouts(request.0, CONNECT_TIMEOUT_MS, CONNECT_TIMEOUT_MS, CONNECT_TIMEOUT_MS, stall_ms) }.map_err(|_| last_error("timeouts"))?;
        let wait = (CONNECT_TIMEOUT_MS as u32).to_ne_bytes();
        unsafe { WinHttpSetOption(Some(request.0 as *const c_void), WINHTTP_OPTION_RECEIVE_RESPONSE_TIMEOUT, Some(&wait)) }.map_err(|_| last_error("response timeout"))?;
        let headers: Vec<u16> = header.encode_utf16().collect();
        unsafe {
            WinHttpSendRequest(request.0, Some(&headers), None, 0, 0, 0).map_err(|_| last_error("send"))?;
            WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(|_| last_error("response"))?;
        }
        let mut status: u32 = 0;
        let mut len = std::mem::size_of::<u32>() as u32;
        unsafe {
            WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut status as *mut u32 as *mut c_void), &mut len, std::ptr::null_mut())
                .map_err(|_| last_error("status"))?;
        }
        on_status(status);
        if status != 200 {
            return Ok(status);
        }
        let mut buf = Vec::new();
        loop {
            let mut available: u32 = 0;
            unsafe { WinHttpQueryDataAvailable(request.0, &mut available) }.map_err(|_| last_error("read"))?;
            if available == 0 {
                return Ok(status); // the server closed the stream
            }
            buf.resize(available as usize, 0);
            let mut read: u32 = 0;
            unsafe { WinHttpReadData(request.0, buf.as_mut_ptr() as *mut c_void, available, &mut read) }.map_err(|_| last_error("read"))?;
            if read == 0 {
                return Ok(status);
            }
            sink.write_all(&buf[..read as usize]).map_err(|e| Fault::Network(e.to_string()))?;
        }
    }
}

/// Off Windows the same `open_session` / `send` / `stream` on ureq (rustls, Mozilla's roots bundled): a static
/// binary's TLS that does not depend on which OpenSSL a distro ships, which matters for one AppImage on all of them.
#[cfg(not(windows))]
use unix as win;

#[cfg(not(windows))]
mod unix {
    use super::{Fault, ReqOpts, UrlParts, CONNECT_TIMEOUT_MS, RESPONSE_TIMEOUT_MS};
    use std::io::{Read, Write};
    use std::time::Duration;

    /// Two agents sharing nothing but settings: ureq sets the redirect policy per agent, not per request.
    /// An agent is a connection pool and is Send + Sync, so the parallel asset workers share one as with WinHTTP.
    pub struct Handle {
        follow: ureq::Agent,
        never: ureq::Agent,
        user_agent: String,
    }

    fn agent(user_agent: &str, redirects: u32, read_ms: i32) -> ureq::Agent {
        ureq::AgentBuilder::new()
            .user_agent(user_agent)
            .timeout_connect(Duration::from_millis(CONNECT_TIMEOUT_MS as u64))
            .timeout_read(Duration::from_millis(read_ms.max(1) as u64))
            .timeout_write(Duration::from_millis(RESPONSE_TIMEOUT_MS as u64))
            .redirects(redirects)
            .build()
    }

    pub fn open_session(user_agent: &str) -> Result<Handle, String> {
        Ok(Handle {
            follow: agent(user_agent, 5, RESPONSE_TIMEOUT_MS),
            never: agent(user_agent, 0, RESPONSE_TIMEOUT_MS),
            user_agent: user_agent.to_string(),
        })
    }

    fn url_of(url: &UrlParts) -> String {
        let scheme = if url.secure { "https" } else { "http" };
        let host = if url.host.contains(':') && !url.host.starts_with('[') { format!("[{}]", url.host) } else { url.host.clone() };
        format!("{scheme}://{host}:{}{}", url.port, url.path)
    }

    /// The caller's CRLF header block as ureq `set` calls.
    fn with_headers(mut req: ureq::Request, header: Option<&str>) -> ureq::Request {
        for line in header.unwrap_or("").split("\r\n") {
            if let Some((k, v)) = line.split_once(':') {
                if !k.trim().is_empty() {
                    req = req.set(k.trim(), v.trim());
                }
            }
        }
        req
    }

    /// The same short names WinHTTP's codes get, so a log line reads the same on both.
    fn transport(what: &str, t: &ureq::Transport) -> Fault {
        use ureq::ErrorKind::*;
        let text = t.to_string();
        let name = match t.kind() {
            Dns => "host not found",
            ConnectionFailed => "cannot connect",
            TooManyRedirects => "too many redirects",
            BadStatus | BadHeader => "invalid server response",
            InvalidUrl | UnknownScheme | InsecureRequestHttpsOnly => "bad URL",
            _ if text.contains("timed out") || text.contains("WouldBlock") => "timed out",
            _ if text.to_ascii_lowercase().contains("tls") || text.contains("certificate") => "TLS failure",
            _ => "network error",
        };
        Fault::Network(format!("{what}: {name} ({text})"))
    }

    fn respond(result: Result<ureq::Response, ureq::Error>, what: &str) -> Result<ureq::Response, Fault> {
        match result {
            Ok(r) => Ok(r),
            // ureq turns 4xx/5xx into an error; WinHTTP hands them back as a status, which is what callers expect.
            Err(ureq::Error::Status(_, r)) => Ok(r),
            Err(ureq::Error::Transport(t)) => Err(transport(what, &t)),
        }
    }

    fn pump(reader: &mut dyn Read, sink: &mut dyn Write) -> Result<(), Fault> {
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = match reader.read(&mut buf) {
                Ok(0) => return Ok(()),
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    let name = if matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock) { "timed out" } else { "connection aborted" };
                    return Err(Fault::Network(format!("read: {name} ({e})")));
                }
            };
            sink.write_all(&buf[..n]).map_err(|e| Fault::Network(e.to_string()))?;
        }
    }

    /// See the Windows `send`: same arguments, same answers.
    #[allow(clippy::too_many_arguments)]
    pub fn send(session: &Handle, method: &str, url: &UrlParts, header: Option<&str>, body: Option<&[u8]>, sink: &mut dyn Write, error_body: bool, raw_headers: Option<&mut String>, opts: ReqOpts) -> Result<u32, Fault> {
        let agent = if opts.follow { &session.follow } else { &session.never };
        let mut req = with_headers(agent.request(method, &url_of(url)), header);
        if let Some(from) = opts.range_from {
            req = req.set("Range", &format!("bytes={from}-"));
        }
        if let Some(ms) = opts.timeout_ms.filter(|ms| *ms > 0) {
            req = req.timeout(Duration::from_millis(ms as u64));
        }
        let result = match body {
            Some(b) => req.send_bytes(b),
            None => req.call(),
        };
        let response = respond(result, "send")?;
        let status = response.status() as u32;
        if let Some(out) = raw_headers {
            let mut text = format!("{} {} {}\r\n", response.http_version(), status, response.status_text());
            for name in response.headers_names() {
                // ureq lowercases names; WinHTTP keeps the server's spelling, and callers match "Content-Type",
                // "X-Sour-Cape-Anim" exactly. Title-Case-Per-Dash is what the backend and every CDN send.
                let shown = name
                    .split('-')
                    .map(|w| {
                        let mut c = w.chars();
                        c.next().map(|f| f.to_ascii_uppercase().to_string() + c.as_str()).unwrap_or_default()
                    })
                    .collect::<Vec<_>>()
                    .join("-");
                for value in response.all(&name) {
                    text.push_str(&format!("{shown}: {value}\r\n"));
                }
            }
            *out = text;
        }
        if !error_body && !(200..300).contains(&status) {
            return Ok(status); // body not read
        }
        if opts.range_from.is_some() && status == 200 {
            return Ok(status); // Range ignored: see the Windows `send`
        }
        pump(&mut response.into_reader(), sink)?;
        Ok(status)
    }

    /// See the Windows `stream`. `stall_ms` is the read timeout of an agent made for this one stream.
    pub fn stream(session: &Handle, url: &UrlParts, header: &str, stall_ms: i32, on_status: &mut dyn FnMut(u32), sink: &mut dyn Write) -> Result<u32, Fault> {
        let agent = agent(&session.user_agent, 5, stall_ms);
        let response = respond(with_headers(agent.get(&url_of(url)), Some(header)).call(), "send")?;
        let status = response.status() as u32;
        on_status(status);
        if status != 200 {
            return Ok(status);
        }
        // ureq's reader hands back each chunk as the socket delivers it, so an event is not held for a full buffer.
        pump(&mut response.into_reader(), sink)?;
        Ok(status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_urls_like_uri() {
        let u = split_url("https://resources.download.minecraft.net/ab/abcdef").unwrap();
        assert!(u.secure);
        assert_eq!((u.host.as_str(), u.port, u.path.as_str()), ("resources.download.minecraft.net", 443, "/ab/abcdef"));
        let u = split_url("http://127.0.0.1:8123/x?y=1").unwrap();
        assert_eq!((u.host.as_str(), u.port, u.path.as_str(), u.secure), ("127.0.0.1", 8123, "/x?y=1", false));
        let u = split_url("https://maven.minecraftforge.net").unwrap();
        assert_eq!(u.path, "/");
        assert!(split_url("ftp://x/y").is_none());
        assert!(split_url("https:///nohost").is_none());
    }

    /// A one-file HTTP server on 127.0.0.1: honours `Range: bytes=N-` when `ranges`, and on the first `cut`
    /// connections sends only part of what it promised and then hangs up (a dropped line). Returns the port and
    /// the log of what each request asked for.
    fn flaky_server(body: Vec<u8>, ranges: bool, cut: usize) -> (u16, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
        use std::io::{BufRead, BufReader};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for (n, stream) in listener.incoming().enumerate() {
                let Ok(mut stream) = stream else { break };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut from = 0u64;
                let mut range = String::from("-");
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = line.to_ascii_lowercase().strip_prefix("range: bytes=") {
                        range = v.trim().to_string();
                        from = range.trim_end_matches('-').parse().unwrap_or(0);
                    }
                }
                log.lock().unwrap().push(range);
                let from = if ranges { from.min(body.len() as u64) as usize } else { 0 };
                let tail = &body[from..];
                let head = if ranges && from > 0 {
                    let crlf = "\r\n";
                    format!("HTTP/1.1 206 Partial Content{crlf}Content-Length: {}{crlf}Content-Range: bytes {}-{}/{}{crlf}Connection: close{crlf}{crlf}", tail.len(), from, body.len() - 1, body.len())
                } else {
                    let crlf = "\r\n";
                    format!("HTTP/1.1 200 OK{crlf}Content-Length: {}{crlf}Connection: close{crlf}{crlf}", tail.len())
                };
                let _ = stream.write_all(head.as_bytes());
                let send = if n < cut { tail.len() / 3 } else { tail.len() };
                let _ = stream.write_all(&tail[..send]);
                let _ = stream.flush();
                let _ = stream.shutdown(std::net::Shutdown::Both);
            }
        });
        (port, seen)
    }

    fn body(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i * 31 % 251) as u8).collect()
    }

    fn part_file(tag: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("sour-resume-{tag}-{}.part", std::process::id()));
        let _ = fs::remove_file(&p);
        p
    }

    /// A drop mid-update used to throw the partial file away. Now the next try asks for the rest only.
    #[test]
    fn a_dropped_download_continues_from_the_bytes_it_has() {
        let data = body(600_000);
        let (port, seen) = flaky_server(data.clone(), true, 1);
        let part = part_file("drop");
        let client = Client::new().unwrap();
        client.download_resume_to(&format!("http://127.0.0.1:{port}/f"), &part, Some(data.len() as u64)).unwrap();
        assert_eq!(fs::read(&part).unwrap(), data);
        let seen = seen.lock().unwrap().clone();
        assert_eq!(seen.len(), 2, "one cut try, one resumed try: {seen:?}");
        assert_eq!(seen[0], "-");
        assert_eq!(seen[1], format!("{}-", data.len() / 3), "the second try asked only for the rest");
        let _ = fs::remove_file(&part);
    }

    /// A partial file left by an EARLIER launcher run (a failed check) is continued too, not deleted.
    #[test]
    fn a_partial_file_from_an_earlier_run_is_continued() {
        let data = body(300_000);
        let part = part_file("earlier");
        fs::write(&part, &data[..123_456]).unwrap();
        let (port, seen) = flaky_server(data.clone(), true, 0);
        Client::new().unwrap().download_resume_to(&format!("http://127.0.0.1:{port}/f"), &part, None).unwrap();
        assert_eq!(fs::read(&part).unwrap(), data);
        assert_eq!(seen.lock().unwrap().clone(), vec!["123456-".to_string()]);
        let _ = fs::remove_file(&part);
    }

    /// A server that ignores Range answers 200 with the whole file: never appended to the partial one.
    #[test]
    fn a_server_without_ranges_starts_over_cleanly() {
        let data = body(200_000);
        let part = part_file("norange");
        fs::write(&part, &data[..50_000]).unwrap();
        let (port, _) = flaky_server(data.clone(), false, 0);
        Client::new().unwrap().download_resume_to(&format!("http://127.0.0.1:{port}/f"), &part, None).unwrap();
        assert_eq!(fs::read(&part).unwrap(), data);
        let _ = fs::remove_file(&part);
    }

    /// Nothing to fetch when the part already holds the expected size; the caller's hash decides.
    #[test]
    fn a_complete_part_costs_no_request() {
        let data = body(10_000);
        let part = part_file("complete");
        fs::write(&part, &data).unwrap();
        let (port, seen) = flaky_server(data.clone(), true, 0);
        Client::new().unwrap().download_resume_to(&format!("http://127.0.0.1:{port}/f"), &part, Some(10_000)).unwrap();
        assert!(seen.lock().unwrap().is_empty());
        let _ = fs::remove_file(&part);
    }

    #[test]
    fn retry_rules_match_download_utils() {
        assert!(Fault::Status(String::new(), 503).retryable());
        assert!(Fault::Status(String::new(), 429).retryable());
        assert!(Fault::Status(String::new(), 408).retryable());
        assert!(!Fault::Status(String::new(), 404).retryable());
        assert!(!Fault::Status(String::new(), 403).retryable());
        assert!(Fault::Network(String::new()).retryable());
    }

    #[test]
    fn digests_match_known_vectors() {
        let abc = |name: &str| {
            let mut h = Digest::new(name).unwrap();
            h.update(b"abc").unwrap();
            h.hex().unwrap()
        };
        assert_eq!(abc("SHA-1"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(abc("MD5"), "900150983cd24fb0d6963f7d28e17f72");
        assert!(abc("SHA-384").starts_with("cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed"));
        assert_eq!(Digest::new("SHA-1").unwrap().hex().unwrap(), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(Digest::new("SHA-224").err().unwrap(), "Unsupported checksum algorithm: SHA-224");
    }
}
