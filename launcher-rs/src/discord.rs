//! Discord Rich Presence. The launcher starts the games, so it knows when one runs.
//!
//! Rules:
//! - "Idle" with a start time while the launcher is open and no game runs; **cleared** (activity null) while a
//!   game runs, because the game sets its own presence and two would fight;
//! - the setting `discordRpcEnabled` is read on every pass, so flipping it applies within one heartbeat;
//! - one SET_ACTIVITY per change, at most one per 15 s except a clear, which always goes through;
//! - reconnect with backoff 5 s .. 60 s, doubling; any pipe error drops the pipe and reconnects;
//! - pipes `discord-ipc-0..9`, handshake `{v:1, client_id}`, each response frame drained.
//!
//! The pid in SET_ACTIVITY is the launcher's own: Discord clears a presence when that process dies.

/// Discord's IPC endpoint: a named pipe (opened as a file) on Windows, a unix socket elsewhere.
#[cfg(windows)]
type Pipe = std::fs::File;
#[cfg(not(windows))]
type Pipe = std::os::unix::net::UnixStream;
use std::io::{Read, Write};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const APPLICATION_ID: &str = "1525301022694572104";
const LARGE_IMAGE_KEY: &str = "sourclient_logo";
const IDLE: &str = "Idle";
const MIN_SEND_INTERVAL: Duration = Duration::from_millis(15_000);
const RECONNECT_MIN_MS: u64 = 5_000;
const RECONNECT_MAX_MS: u64 = 60_000;
const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;

#[derive(Default)]
struct Wanted {
    games: usize,
}

struct Rpc {
    wanted: Mutex<Wanted>,
    wake: Condvar,
}

static RPC: OnceLock<Rpc> = OnceLock::new();

/// The launcher owns the presence (both flags set).
pub fn owned() -> bool {
    std::env::var("SOUR_RUST_DISCORD").as_deref() == Ok("1") && std::env::var("SOUR_RUST_SPAWN").as_deref() == Ok("1")
}

pub fn start(app: &AppHandle) {
    if !owned() || RPC.get().is_some() {
        return;
    }
    let _ = RPC.set(Rpc { wanted: Mutex::new(Wanted::default()), wake: Condvar::new() });
    let app = app.clone();
    let started = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    crate::slog!("[discord] SOUR_RUST_DISCORD=1: the shell drives Discord presence");
    std::thread::Builder::new().name("sour-discord-rpc".into()).spawn(move || run(&app, started)).ok();
}

/// A game the shell started is running (spawn.rs). Counted, so the presence comes back only after the LAST.
pub fn game_started() {
    if let Some(rpc) = RPC.get() {
        rpc.wanted.lock().unwrap().games += 1;
        rpc.wake.notify_all();
    }
}

pub fn game_ended() {
    if let Some(rpc) = RPC.get() {
        let mut w = rpc.wanted.lock().unwrap();
        w.games = w.games.saturating_sub(1);
        rpc.wake.notify_all();
    }
}

fn enabled(app: &AppHandle) -> bool {
    // `Settings.discordRpcEnabled` defaults to true; only an explicit false turns it off.
    app.state::<crate::state::StateHub>().get(&["settings", "discordRpcEnabled"]).and_then(|v| v.as_bool()).unwrap_or(true)
}

struct Conn {
    pipe: Pipe,
    sent: Option<Option<String>>, // None = nothing sent on this pipe yet
    last_send: Option<Instant>,
    nonce: u64,
}

fn run(app: &AppHandle, started: u64) {
    let rpc = RPC.get().expect("started");
    let mut backoff = RECONNECT_MIN_MS;
    let mut conn: Option<Conn> = None;
    let (mut last_send, mut nonce) = (None, 0u64);
    loop {
        if conn.is_none() {
            match connect() {
                Some(pipe) => {
                    backoff = RECONNECT_MIN_MS;
                    // The last send time and the nonce outlive a reconnect; only what was sent resets.
                    conn = Some(Conn { pipe, sent: None, last_send, nonce });
                }
                None => {
                    std::thread::sleep(Duration::from_millis(backoff));
                    backoff = (backoff * 2).min(RECONNECT_MAX_MS);
                    continue;
                }
            }
        }
        let target = {
            let w = rpc.wanted.lock().unwrap();
            (w.games == 0 && enabled(app)).then(|| IDLE.to_string())
        };
        let result = reconcile(conn.as_mut().unwrap(), target, started);
        if let Some(c) = conn.as_ref() {
            (last_send, nonce) = (c.last_send, c.nonce);
        }
        if let Err(e) = result {
            crate::slog!("[discord] pipe dropped: {e}");
            conn = None;
            std::thread::sleep(Duration::from_millis(backoff));
            backoff = (backoff * 2).min(RECONNECT_MAX_MS);
            continue;
        }
        let w = rpc.wanted.lock().unwrap();
        let _ = rpc.wake.wait_timeout(w, MIN_SEND_INTERVAL);
    }
}

/// Send only a change; a non-clear change waits out the 15 s window.
fn reconcile(c: &mut Conn, target: Option<String>, started: u64) -> std::io::Result<()> {
    if c.sent.as_ref() == Some(&target) {
        return Ok(());
    }
    // "Never" (nothing on this pipe yet) counts as sent, a clear does not.
    let sent_something = !matches!(c.sent, Some(None));
    if target.is_some() && sent_something && c.last_send.is_some_and(|t| t.elapsed() < MIN_SEND_INTERVAL) {
        return Ok(());
    }
    c.nonce += 1;
    let payload = activity_payload(target.as_deref(), started, std::process::id(), c.nonce);
    write_frame(&mut c.pipe, OP_FRAME, &payload)?;
    read_frame(&mut c.pipe)?;
    c.sent = Some(target);
    c.last_send = Some(Instant::now());
    Ok(())
}

pub fn activity_payload(details: Option<&str>, started: u64, pid: u32, nonce: u64) -> String {
    let activity = match details {
        None => "null".to_string(),
        Some(d) => format!(
            r#"{{"details":"{}","timestamps":{{"start":{started}}},"assets":{{"large_image":"{LARGE_IMAGE_KEY}","large_text":"SourClient"}}}}"#,
            escape(d)
        ),
    };
    format!(r#"{{"cmd":"SET_ACTIVITY","args":{{"pid":{pid},"activity":{activity}}},"nonce":"{nonce}"}}"#)
}

/// Where `discord-ipc-N` may live. Windows: the pipe namespace. Linux: the runtime/temp dir, and the same under
/// the Flatpak and Snap Discord's own subfolders (what discord-rpc and the Linux RPC libraries search).
fn pipe_prefixes() -> Vec<String> {
    // SOUR_DISCORD_PIPE: tests only (tools/discord-fake.py) - a prefix other than Discord's own, so a test
    // launcher never sets a presence on the real account.
    if let Ok(p) = std::env::var("SOUR_DISCORD_PIPE") {
        return vec![p];
    }
    #[cfg(windows)]
    return vec![r"\\.\pipe\discord-ipc-".to_string()];
    #[cfg(not(windows))]
    {
        let base = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
            .iter()
            .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
            .unwrap_or_else(|| "/tmp".to_string());
        let base = base.trim_end_matches('/');
        ["", "app/com.discordapp.Discord/", "snap.discord/", ".flatpak/dev.vencord.Vesktop/xdg-run/"]
            .iter()
            .map(|sub| format!("{base}/{sub}discord-ipc-"))
            .collect()
    }
}

#[cfg(windows)]
fn open_pipe(path: &str) -> std::io::Result<Pipe> {
    std::fs::OpenOptions::new().read(true).write(true).open(path)
}

#[cfg(not(windows))]
fn open_pipe(path: &str) -> std::io::Result<Pipe> {
    Pipe::connect(path)
}

fn connect() -> Option<Pipe> {
    for (prefix, i) in pipe_prefixes().iter().flat_map(|p| (0..10).map(move |i| (p, i))) {
        let Ok(mut pipe) = open_pipe(&format!("{prefix}{i}")) else { continue };
        let hello = format!(r#"{{"v":1,"client_id":"{APPLICATION_ID}"}}"#);
        if write_frame(&mut pipe, OP_HANDSHAKE, &hello).is_ok() && read_frame(&mut pipe).is_ok() {
            crate::slog!("[discord] connected on discord-ipc-{i}");
            return Some(pipe);
        }
    }
    None
}

pub fn frame(op: u32, json: &str) -> Vec<u8> {
    let data = json.as_bytes();
    let mut out = Vec::with_capacity(8 + data.len());
    out.extend_from_slice(&op.to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    out
}

fn write_frame(pipe: &mut Pipe, op: u32, json: &str) -> std::io::Result<()> {
    pipe.write_all(&frame(op, json))
}

fn read_frame(pipe: &mut Pipe) -> std::io::Result<()> {
    let mut header = [0u8; 8];
    pipe.read_exact(&mut header)?;
    let length = i32::from_le_bytes([header[4], header[5], header[6], header[7]]);
    if !(0..=1 << 20).contains(&length) {
        return Err(std::io::Error::other(format!("Bad Discord IPC frame length: {length}")));
    }
    let mut body = vec![0u8; length as usize];
    pipe.read_exact(&mut body)
}

/// JSON string escape: `"` and `\` backslashed, controls as `\u00xx`, everything else as is.
fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 8);
    for c in value.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wire_is_javas() {
        assert_eq!(
            activity_payload(Some("Idle"), 1700000000, 42, 3),
            r#"{"cmd":"SET_ACTIVITY","args":{"pid":42,"activity":{"details":"Idle","timestamps":{"start":1700000000},"assets":{"large_image":"sourclient_logo","large_text":"SourClient"}}},"nonce":"3"}"#
        );
        assert_eq!(activity_payload(None, 1, 7, 1), r#"{"cmd":"SET_ACTIVITY","args":{"pid":7,"activity":null},"nonce":"1"}"#);
        assert_eq!(frame(1, "{}"), vec![1, 0, 0, 0, 2, 0, 0, 0, b'{', b'}']);
        assert_eq!(escape("a\"b\\c\u{1}"), "a\\\"b\\\\c\\u0001");
    }
}
