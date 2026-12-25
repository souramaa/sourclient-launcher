//! Quick join's live server line: the player count, the ping and the server's own icon.
//! `home.serverStatus {addrs}` asks each server the same thing the game's Multiplayer list
//! does - the Server List Ping: handshake (next state 1), status request, then a ping/pong to time the round trip - and
//! answers `{servers: {"<addr>": {ok, online, max, ping, icon}}}`. `icon` is the server's own 64x64 PNG as a data URL.
//! An address without a port first looks up `_minecraft._tcp.<host>` (SRV, as the game does; Windows only, elsewhere
//! the host and 25565 are used). Answers are kept for a minute, so re-rendering Home never re-pings.

use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(4);
const KEEP: Duration = Duration::from_secs(60);
/// A status answer is a few KB plus the icon; refuse anything past this rather than read a hostile stream.
const MAX_PACKET: usize = 512 * 1024;
const MAX_ICON: usize = 96 * 1024;
const MAX_ADDRS: usize = 12;

static CACHE: Mutex<Option<HashMap<String, (Instant, Value)>>> = Mutex::new(None);
/// Held by the start-up ping (`prefetch`) while it runs, so the page's first ask waits for it and reads its answers
/// instead of pinging the same servers a second time.
static PREFETCH: Mutex<()> = Mutex::new(());
/// The addresses last written to `remembered`, so an unchanged list is not written again on every Home render.
static SAVED: Mutex<Option<Vec<String>>> = Mutex::new(None);

/// `<data>/cache/quickjoin-servers.json`: the addresses Quick join last asked about (plain server names).
fn remembered(app: &tauri::AppHandle) -> Option<std::path::PathBuf> {
    use tauri::Manager;
    let data = app.state::<crate::state::StateHub>().get(&["settings", "dataDirectory"]).and_then(|v| v.as_str().map(str::to_string))?;
    (!data.trim().is_empty()).then(|| std::path::Path::new(&data).join("cache").join("quickjoin-servers.json"))
}

/// Ping the servers Quick join showed last time, at process start so Home has the live player
/// count as soon as it opens.
pub fn prefetch(app: &tauri::AppHandle) {
    let Some(file) = remembered(app) else { return };
    let addrs: Vec<String> = std::fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|a| a.trim().to_lowercase())
        .filter(|a| !a.is_empty() && a.len() < 256)
        .take(MAX_ADDRS)
        .collect();
    if addrs.is_empty() {
        return;
    }
    *SAVED.lock().unwrap_or_else(|p| p.into_inner()) = Some(addrs.clone());
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<()>();
    let started = std::thread::Builder::new().name("sour-serverping-prefetch".into()).spawn(move || {
        let _held = PREFETCH.lock().unwrap_or_else(|p| p.into_inner());
        let _ = ready_tx.send(());
        let t0 = Instant::now();
        status_all(&addrs);
        crate::timing::took(&format!("server pings at start ({} server(s))", addrs.len()), t0);
    });
    // Only return once the thread holds the lock, so no ask from the page can slip in ahead of it.
    if started.is_ok() {
        let _ = ready_rx.recv_timeout(Duration::from_secs(1));
    }
}

/// Until the start-up ping is done, but never longer than `most`: a dead server it remembered (4 s timeout) must
/// not hold up an ask for servers Quick join no longer shows.
fn wait_for_prefetch(most: Duration) {
    let t0 = Instant::now();
    while t0.elapsed() < most {
        match PREFETCH.try_lock() {
            Ok(_) | Err(std::sync::TryLockError::Poisoned(_)) => return,
            Err(std::sync::TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

fn remember(app: &tauri::AppHandle, addrs: &[String]) {
    if addrs.is_empty() {
        return;
    }
    let mut saved = SAVED.lock().unwrap_or_else(|p| p.into_inner());
    if saved.as_deref() == Some(addrs) {
        return;
    }
    if let Some(file) = remembered(app) {
        let written = file.parent().map(std::fs::create_dir_all).unwrap_or(Ok(())).and_then(|()| std::fs::write(&file, json!(addrs).to_string()));
        if written.is_ok() {
            *saved = Some(addrs.to_vec());
        }
    }
}

pub async fn handle(app: &tauri::AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    if action != "home.serverStatus" {
        return None;
    }
    let addrs: Vec<String> = request["addrs"].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty() && s.len() < 256).take(MAX_ADDRS).collect()).unwrap_or_default();
    remember(app, &addrs);
    let answer = tauri::async_runtime::spawn_blocking(move || {
        wait_for_prefetch(Duration::from_millis(1500));
        status_all(&addrs)
    })
    .await.unwrap_or_else(|_| json!({ "servers": {} }));
    Some(Ok(answer.to_string()))
}

fn status_all(addrs: &[String]) -> Value {
    let mut out = Map::new();
    let mut todo = Vec::new();
    {
        let mut guard = CACHE.lock().unwrap_or_else(|p| p.into_inner());
        let cache = guard.get_or_insert_with(HashMap::new);
        cache.retain(|_, (t, _)| t.elapsed() < KEEP);
        for a in addrs {
            match cache.get(a) {
                Some((_, v)) => {
                    out.insert(a.clone(), v.clone());
                }
                None => todo.push(a.clone()),
            }
        }
    }
    // One thread per server: a slow or dead one never holds up the others.
    let done: Vec<(String, Value)> = std::thread::scope(|s| {
        let hs: Vec<_> = todo.iter().map(|a| s.spawn(move || (a.clone(), status(a)))).collect();
        hs.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    let mut guard = CACHE.lock().unwrap_or_else(|p| p.into_inner());
    let cache = guard.get_or_insert_with(HashMap::new);
    for (a, v) in done {
        cache.insert(a.clone(), (Instant::now(), v.clone()));
        out.insert(a, v);
    }
    json!({ "servers": out })
}

fn status(addr: &str) -> Value {
    match query(addr) {
        Ok(v) => v,
        Err(e) => {
            crate::slog!("[serverping] {addr}: {e}");
            json!({ "ok": false })
        }
    }
}

/// `host[:port]` -> where to connect and the host name to put in the handshake.
fn target(addr: &str) -> (String, u16) {
    if let Some((h, p)) = addr.rsplit_once(':') {
        if let Ok(port) = p.parse::<u16>() {
            return (h.to_string(), port);
        }
    }
    if let Some((h, p)) = srv(addr) {
        return (h, p);
    }
    (addr.to_string(), 25565)
}

fn query(addr: &str) -> Result<Value, String> {
    let (host, port) = target(addr);
    let sock: SocketAddr = (host.as_str(), port).to_socket_addrs().map_err(|e| format!("resolve {host}: {e}"))?.next().ok_or("no address")?;
    let mut s = TcpStream::connect_timeout(&sock, TIMEOUT).map_err(|e| format!("connect: {e}"))?;
    s.set_read_timeout(Some(TIMEOUT)).ok();
    s.set_write_timeout(Some(TIMEOUT)).ok();
    s.set_nodelay(true).ok();
    // handshake: protocol 47 (any number gets a status answer), host, port, next state 1 (status)
    let mut hs = Vec::new();
    varint(&mut hs, 0x00);
    varint(&mut hs, 47);
    varint(&mut hs, host.len() as i32);
    hs.extend_from_slice(host.as_bytes());
    hs.extend_from_slice(&port.to_be_bytes());
    varint(&mut hs, 1);
    send(&mut s, &hs)?;
    send(&mut s, &[0x00])?; // status request
    let body = recv(&mut s)?;
    let mut at = 0;
    if read_varint(&body, &mut at)? != 0x00 {
        return Err("not a status answer".into());
    }
    let len = read_varint(&body, &mut at)? as usize;
    let text = body.get(at..at + len).ok_or("short status")?;
    let j: Value = serde_json::from_slice(text).map_err(|e| format!("status json: {e}"))?;
    // ping: the round trip of one 8-byte packet, the number the game shows
    let mut ping_ms = Value::Null;
    let mut p = vec![0x01];
    p.extend_from_slice(&1i64.to_be_bytes());
    let t0 = Instant::now();
    if send(&mut s, &p).is_ok() && recv(&mut s).is_ok() {
        ping_ms = json!(t0.elapsed().as_millis() as u64);
    }
    let icon = j["favicon"].as_str().filter(|f| f.starts_with("data:image/png;base64,") && f.len() < MAX_ICON).map(|f| f.replace('\n', ""));
    Ok(json!({
        "ok": true,
        "online": j["players"]["online"].as_i64(),
        "max": j["players"]["max"].as_i64(),
        "ping": ping_ms,
        "icon": icon,
    }))
}

fn varint(out: &mut Vec<u8>, v: i32) {
    let mut v = v as u32;
    loop {
        if v & !0x7F == 0 {
            out.push(v as u8);
            return;
        }
        out.push((v & 0x7F | 0x80) as u8);
        v >>= 7;
    }
}

fn read_varint(b: &[u8], at: &mut usize) -> Result<i32, String> {
    let mut v: u32 = 0;
    for i in 0..5 {
        let byte = *b.get(*at).ok_or("short varint")?;
        *at += 1;
        v |= ((byte & 0x7F) as u32) << (7 * i);
        if byte & 0x80 == 0 {
            return Ok(v as i32);
        }
    }
    Err("varint too long".into())
}

fn send(s: &mut TcpStream, body: &[u8]) -> Result<(), String> {
    let mut p = Vec::with_capacity(body.len() + 5);
    varint(&mut p, body.len() as i32);
    p.extend_from_slice(body);
    s.write_all(&p).map_err(|e| format!("send: {e}"))
}

fn recv(s: &mut TcpStream) -> Result<Vec<u8>, String> {
    let mut v: u32 = 0;
    for i in 0..5 {
        let mut b = [0u8; 1];
        s.read_exact(&mut b).map_err(|e| format!("read: {e}"))?;
        v |= ((b[0] & 0x7F) as u32) << (7 * i);
        if b[0] & 0x80 == 0 {
            break;
        }
        if i == 4 {
            return Err("length varint too long".into());
        }
    }
    let len = v as usize;
    if len == 0 || len > MAX_PACKET {
        return Err(format!("packet length {len}"));
    }
    let mut body = vec![0u8; len];
    s.read_exact(&mut body).map_err(|e| format!("read body: {e}"))?;
    Ok(body)
}

/// `_minecraft._tcp.<host>`: the lowest-priority answer's target and port.
#[cfg(windows)]
fn srv(host: &str) -> Option<(String, u16)> {
    use windows::core::PCWSTR;
    use windows::Win32::NetworkManagement::Dns::{DnsFree, DnsFreeRecordList, DnsQuery_W, DNS_QUERY_STANDARD, DNS_RECORDA, DNS_RECORDW, DNS_TYPE_SRV};
    let name: Vec<u16> = format!("_minecraft._tcp.{host}").encode_utf16().chain(Some(0)).collect();
    let mut list: *mut DNS_RECORDA = std::ptr::null_mut();
    let rc = unsafe { DnsQuery_W(PCWSTR(name.as_ptr()), DNS_TYPE_SRV, DNS_QUERY_STANDARD, None, &mut list, None) };
    if rc.0 != 0 || list.is_null() {
        return None;
    }
    let mut best: Option<(u16, String, u16)> = None;
    let mut r = list as *mut DNS_RECORDW;
    while !r.is_null() {
        let rec = unsafe { &*r };
        if rec.wType == DNS_TYPE_SRV.0 {
            let d = unsafe { rec.Data.SRV };
            let target = unsafe { d.pNameTarget.to_string() }.unwrap_or_default();
            if !target.is_empty() && best.as_ref().map_or(true, |b| d.wPriority < b.0) {
                best = Some((d.wPriority, target.trim_end_matches('.').to_string(), d.wPort));
            }
        }
        r = rec.pNext;
    }
    unsafe { DnsFree(Some(list as *const _), DnsFreeRecordList) };
    best.map(|(_, h, p)| (h, p))
}

#[cfg(not(windows))]
fn srv(_host: &str) -> Option<(String, u16)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ask_waits_for_the_start_up_ping_but_not_forever() {
        // Free: no wait at all.
        let t0 = Instant::now();
        wait_for_prefetch(Duration::from_millis(500));
        assert!(t0.elapsed() < Duration::from_millis(100));
        // Held for 150 ms: the ask goes as soon as it is let go.
        let (tx, rx) = std::sync::mpsc::channel();
        let h = std::thread::spawn(move || {
            let _g = PREFETCH.lock().unwrap();
            tx.send(()).unwrap();
            std::thread::sleep(Duration::from_millis(150));
        });
        rx.recv().unwrap();
        let t0 = Instant::now();
        wait_for_prefetch(Duration::from_millis(2000));
        let waited = t0.elapsed();
        assert!(waited >= Duration::from_millis(100) && waited < Duration::from_millis(1000), "{waited:?}");
        h.join().unwrap();
        // Held past the cap: the ask stops waiting at the cap.
        let (tx, rx) = std::sync::mpsc::channel();
        let h = std::thread::spawn(move || {
            let _g = PREFETCH.lock().unwrap();
            tx.send(()).unwrap();
            std::thread::sleep(Duration::from_millis(600));
        });
        rx.recv().unwrap();
        let t0 = Instant::now();
        wait_for_prefetch(Duration::from_millis(200));
        let waited = t0.elapsed();
        assert!(waited >= Duration::from_millis(190) && waited < Duration::from_millis(500), "{waited:?}");
        h.join().unwrap();
    }

    #[test]
    fn varints_round_trip() {
        for v in [0, 1, 127, 128, 255, 25565, 2_097_151, i32::MAX, -1] {
            let mut b = Vec::new();
            varint(&mut b, v);
            let mut at = 0;
            assert_eq!(read_varint(&b, &mut at).unwrap(), v);
            assert_eq!(at, b.len());
        }
    }

    #[test]
    fn a_port_in_the_address_skips_srv() {
        assert_eq!(target("example.invalid:25570"), ("example.invalid".to_string(), 25570));
    }
}
