//! Settings > Game > Show the game log (`showGameLogConsole`): a live log window beside each game.
//!
//! The game's stdout and stderr already go to `<instance>/logs/launcher-<stamp>.log` (run.rs `start`), so the
//! window follows that file: `v2/gamelog.html` asks `gamelog.read {pid, from}` a few times a second and gets the
//! bytes written since `from`. Nothing is piped, so a closed or crashed window can never stall the game.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

/// One read at most this much, so a log that grew by megabytes while the window was hidden comes in pieces.
const CHUNK: u64 = 256 * 1024;

struct Watched {
    log: PathBuf,
    profile: String,
    /// Start order (pids are not), for "oldest first" and for dropping the oldest closed game.
    seq: u64,
}

static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

static GAMES: Mutex<Option<HashMap<u32, Watched>>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut HashMap<u32, Watched>) -> R) -> R {
    let mut guard = GAMES.lock().unwrap_or_else(|p| p.into_inner());
    f(guard.get_or_insert_with(HashMap::new))
}

/// Games kept for the launcher's Game log page once they have closed (the newest ones), so a crash log can still be read.
const KEEP_CLOSED: usize = 4;

/// A game just started: the launcher's own Game log page follows every game, and
/// the separate log window opens as well when the setting is on. Never takes focus from the game.
pub fn game_started(app: &AppHandle, pid: u32, log: &str, profile: &str) {
    if log.trim().is_empty() {
        return;
    }
    with(|g| {
        // A new run of the same profile replaces that profile's closed log: the page starts fresh, and
        // the older files stay in the instance's logs folder (Open folder).
        g.retain(|p, w| w.profile != profile || crate::play::pid_alive(*p));
        let mut closed: Vec<(u64, u32)> = g.iter().filter(|(p, _)| !crate::play::pid_alive(**p)).map(|(p, w)| (w.seq, *p)).collect();
        closed.sort_unstable();
        while closed.len() >= KEEP_CLOSED {
            g.remove(&closed.remove(0).1);
        }
        let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        g.insert(pid, Watched { log: PathBuf::from(log), profile: profile.to_string(), seq })
    });
    app.state::<crate::PushQueue>().push(app, json!({ "type": "gamelog.started", "pid": pid, "profile": profile, "log": log }));
    let on = app.state::<crate::state::StateHub>().get(&["settings", "showGameLogConsole"]).and_then(|v| v.as_bool()).unwrap_or(false);
    if !on {
        return;
    }
    let app = app.clone();
    let title = format!("Game log \u{00b7} {profile}");
    // Windows are made on the main thread.
    let _ = app.clone().run_on_main_thread(move || {
        let label = format!("gamelog-{pid}");
        if app.get_webview_window(&label).is_some() {
            return;
        }
        let built = WebviewWindowBuilder::new(&app, label, WebviewUrl::App(format!("v2/gamelog.html?pid={pid}").into()))
            .title(title)
            .inner_size(820.0, 520.0)
            .min_inner_size(420.0, 240.0)
            .focused(false)
            .build();
        if let Err(e) = built {
            crate::slog!("[gamelog] could not open the log window for pid {pid}: {e}");
        }
    });
}

/// `gamelog.read {pid, from}`: `{ok, text, next, alive, profile}`. `from` past the end (a log that was replaced)
/// starts again at 0.
/// `gamelog.folder {pid}`: opens the folder that game's log is in.
/// `gamelog.list {}`: `{games: [{pid, profile, alive}]}`, oldest first - the page asks once on load, so a launcher
/// reopened while a game runs still has its log.
pub async fn handle(_app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    if action == "gamelog.list" {
        let mut games = with(|g| g.iter().map(|(pid, w)| (w.seq, *pid, w.profile.clone(), w.log.to_string_lossy().into_owned())).collect::<Vec<_>>());
        games.sort_unstable_by_key(|g| g.0);
        let list: Vec<Value> = games.into_iter().map(|(_, pid, profile, log)| json!({ "pid": pid, "profile": profile, "log": log, "alive": crate::play::pid_alive(pid) })).collect();
        return Some(Ok(json!({ "games": list }).to_string()));
    }
    if action == "gamelog.history" {
        // The Logs page's sidebar: earlier games' logs, from every profile's logs folder, newest first.
        let (root, names) = instances_root(_app);
        let logs = tauri::async_runtime::spawn_blocking(move || history(&root, &names, HISTORY_MAX)).await.unwrap_or_default();
        return Some(Ok(json!({ "logs": logs }).to_string()));
    }
    if action == "gamelog.file" {
        // One earlier log, read like a live one. A big file opens on its last TAIL bytes.
        let (root, _) = instances_root(_app);
        let Some(path) = checked_path(&root, request["path"].as_str().unwrap_or("")) else {
            return Some(Ok(json!({ "ok": false, "error": "That log could not be found." }).to_string()));
        };
        let from = request["from"].as_u64();
        let answer = tauri::async_runtime::spawn_blocking(move || {
            let start = match from {
                Some(f) => f,
                None => tail_start(&path).unwrap_or(0),
            };
            read_from(&path, start).map(|(text, next)| (text, next, start))
        })
        .await
        .unwrap_or_else(|e| Err(e.to_string()));
        return Some(Ok(match answer {
            Ok((text, next, start)) => json!({ "ok": true, "text": text, "next": next, "start": start }),
            Err(e) => json!({ "ok": false, "error": e }),
        }
        .to_string()));
    }
    if action == "gamelog.save" {
        // Download: the whole log file, to where the player picks.
        let Some((log, profile)) = target(_app, request) else {
            return Some(Ok(json!({ "ok": false, "error": "This game's log is no longer open." }).to_string()));
        };
        let owner = crate::shots::owner(_app);
        let answer = tauri::async_runtime::spawn_blocking(move || save_copy(owner, &log, &profile)).await.unwrap_or_else(|e| Err(e.to_string()));
        return Some(Ok(match answer {
            Ok(Some(path)) => json!({ "ok": true, "path": path }),
            Ok(None) => json!({ "ok": true, "cancelled": true }),
            Err(e) => json!({ "ok": false, "error": e }),
        }
        .to_string()));
    }
    if action == "gamelog.folder" {
        // Open folder: the instance's logs folder, where every older log is kept.
        let Some(dir) = target(_app, request).and_then(|(log, _)| log.parent().map(PathBuf::from)) else {
            return Some(Ok(json!({ "ok": false, "error": "This game's log is no longer open." }).to_string()));
        };
        return Some(Ok(match crate::profiles::open_folder(&dir) {
            Ok(()) => json!({ "ok": true }),
            Err(e) => json!({ "ok": false, "error": e }),
        }
        .to_string()));
    }
    if action != "gamelog.read" {
        return None;
    }
    let pid = request["pid"].as_u64().unwrap_or(0) as u32;
    let from = request["from"].as_u64().unwrap_or(0);
    let Some((log, profile)) = with(|g| g.get(&pid).map(|w| (w.log.clone(), w.profile.clone()))) else {
        return Some(Ok(json!({ "ok": false, "error": "This game's log is no longer open." }).to_string()));
    };
    let alive = crate::play::pid_alive(pid);
    let answer = tauri::async_runtime::spawn_blocking(move || read_from(&log, from)).await.unwrap_or_else(|e| Err(e.to_string()));
    Some(Ok(match answer {
        Ok((text, next)) => json!({ "ok": true, "text": text, "next": next, "alive": alive, "profile": profile }),
        Err(e) => json!({ "ok": false, "error": e, "alive": alive, "profile": profile }),
    }
    .to_string()))
}

/// Earlier logs listed on the Logs page.
const HISTORY_MAX: usize = 40;
/// An earlier log bigger than this opens on its end (the part with the crash), like the live view's line cap.
const TAIL: u64 = 2 * 1024 * 1024;

/// `<data dir>/instances` and, for each profile, its instance folder name -> the profile's own name.
fn instances_root(app: &AppHandle) -> (PathBuf, HashMap<String, String>) {
    let hub = app.state::<crate::state::StateHub>();
    let data = hub.get(&["settings", "dataDirectory"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    let root = if data.trim().is_empty() { PathBuf::new() } else { PathBuf::from(crate::launch::jpath(&data)).join("instances") };
    let mut names = HashMap::new();
    for p in hub.get(&["profiles"]).and_then(|p| p.as_array().cloned()).unwrap_or_default() {
        let name = crate::profiles::profile_name(&p);
        names.insert(crate::launch::safe(&name), name);
    }
    (root, names)
}

/// A tracked game by `pid`, or an earlier log by `path` (checked to be a game log under the instances folder).
fn target(app: &AppHandle, request: &Value) -> Option<(PathBuf, String)> {
    if let Some(pid) = request["pid"].as_u64() {
        return with(|g| g.get(&(pid as u32)).map(|w| (w.log.clone(), w.profile.clone())));
    }
    let (root, names) = instances_root(app);
    let path = checked_path(&root, request["path"].as_str()?)?;
    let folder = path.parent()?.parent()?.file_name()?.to_string_lossy().into_owned();
    let profile = names.get(&folder).cloned().unwrap_or(folder);
    Some((path, profile))
}

/// Only `<root>/<instance>/logs/launcher-*.log` is ever read, whatever the page sends.
fn checked_path(root: &std::path::Path, raw: &str) -> Option<PathBuf> {
    if root.as_os_str().is_empty() || raw.is_empty() {
        return None;
    }
    let path = std::fs::canonicalize(raw).ok()?;
    let root = std::fs::canonicalize(root).ok()?;
    let name = path.file_name()?.to_string_lossy().into_owned();
    let logs = path.parent()?;
    let ok = name.starts_with("launcher-")
        && name.ends_with(".log")
        && logs.file_name().map(|n| n == "logs").unwrap_or(false)
        && logs.parent()?.parent()? == root.as_path()
        && path.is_file();
    ok.then_some(path)
}

/// The newest `max` game logs across every instance: `{path, profile, at (ms), size}`.
fn history(root: &std::path::Path, names: &HashMap<String, String>, max: usize) -> Vec<Value> {
    let mut all: Vec<(u128, u64, PathBuf, String)> = Vec::new();
    let Ok(instances) = std::fs::read_dir(root) else { return Vec::new() };
    for inst in instances.flatten() {
        let folder = inst.file_name().to_string_lossy().into_owned();
        let Ok(files) = std::fs::read_dir(inst.path().join("logs")) else { continue };
        for f in files.flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            if !(name.starts_with("launcher-") && name.ends_with(".log")) {
                continue;
            }
            let Ok(meta) = f.metadata() else { continue };
            if !meta.is_file() || meta.len() == 0 {
                continue;
            }
            let at = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis()).unwrap_or(0);
            let profile = names.get(&folder).cloned().unwrap_or_else(|| folder.clone());
            all.push((at, meta.len(), f.path(), profile));
        }
    }
    all.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    all.truncate(max);
    all.into_iter().map(|(at, size, path, profile)| json!({ "path": path.to_string_lossy(), "profile": profile, "at": at as u64, "size": size })).collect()
}

/// Where a big log's last TAIL bytes begin, moved to the start of a line.
fn tail_start(path: &PathBuf) -> Option<u64> {
    let len = std::fs::metadata(path).ok()?.len();
    if len <= TAIL {
        return Some(0);
    }
    let mut file = std::fs::File::open(path).ok()?;
    let at = len - TAIL;
    file.seek(SeekFrom::Start(at)).ok()?;
    let mut buf = vec![0u8; 4096];
    let n = file.read(&mut buf).ok()?;
    Some(buf[..n].iter().position(|b| *b == b'\n').map(|i| at + i as u64 + 1).unwrap_or(at))
}

/// A file-name-safe "<profile> game log <yyyy-mm-dd hh-mm>.txt" for the Save As box.
fn save_name(profile: &str, stamp: &str) -> String {
    let clean: String = profile.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) || c.is_control() { '_' } else { c }).collect();
    let clean = clean.trim();
    format!("{} game log {stamp}.txt", if clean.is_empty() { "Minecraft" } else { clean })
}

fn save_copy(owner: isize, log: &PathBuf, profile: &str) -> Result<Option<String>, String> {
    #[cfg(windows)]
    {
        let stamp = chrono::Local::now().format("%Y-%m-%d %H-%M").to_string();
        let downloads = crate::install::home().join("Downloads");
        let start = downloads.is_dir().then(|| downloads.to_string_lossy().into_owned());
        let Some(dest) = crate::shots::win::save_file(owner, "Save the game log", &save_name(profile, &stamp), start.as_deref(), "txt", "Text files")? else {
            return Ok(None);
        };
        let text = std::fs::read(log).map_err(|e| format!("Could not save the log: {e}"))?;
        std::fs::write(&dest, redact(&String::from_utf8_lossy(&text))).map_err(|e| format!("Could not save the log: {e}"))?;
        Ok(Some(dest))
    }
    #[cfg(not(windows))]
    {
        let _ = (owner, log, profile);
        Err("Saving the log is not available here yet.".into())
    }
}

/// The bytes from `from` (at most CHUNK) as text, and where the next read starts. A cut through a UTF-8 character
/// is held back for the next read rather than shown as a replacement character.
fn read_from(log: &PathBuf, from: u64) -> Result<(String, u64), String> {
    let mut file = std::fs::File::open(log).map_err(|e| format!("{}: {e}", log.display()))?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    let start = if from > len { 0 } else { from };
    let want = (len - start).min(CHUNK);
    if want == 0 {
        return Ok((String::new(), start));
    }
    file.seek(SeekFrom::Start(start)).map_err(|e| e.to_string())?;
    let mut bytes = vec![0u8; want as usize];
    file.read_exact(&mut bytes).map_err(|e| e.to_string())?;
    let keep = match std::str::from_utf8(&bytes) {
        Ok(_) => bytes.len(),
        Err(e) if e.error_len().is_none() => e.valid_up_to(),
        Err(_) => bytes.len(),
    };
    bytes.truncate(keep);
    // A token cut by the end of a read would show its first half unredacted: hold back an unfinished last line that
    // could carry one until its newline arrives (a single line longer than a whole read is shown as it is).
    let tail_at = bytes.iter().rposition(|&b| b == b'\n').map(|i| i + 1).unwrap_or(0);
    if tail_at < bytes.len() && lower_has_token(&bytes[tail_at..]) && (tail_at > 0 || (bytes.len() as u64) < CHUNK) {
        bytes.truncate(tail_at);
    }
    let shown = bytes.len() as u64;
    Ok((redact(&String::from_utf8_lossy(&bytes)), start + shown))
}

fn lower_has_token(b: &[u8]) -> bool {
    b.windows(5).any(|w| w.eq_ignore_ascii_case(b"token"))
}

/// Hides the Minecraft access token wherever a game log prints it: vanilla 1.8.9 logs
/// `(Session ID is token:<access token>:<uuid>)` at start-up, and a command line echoed by a mod or wrapper carries
/// `--accessToken <token>`. The log page shows old logs from disk and people share them for help, so the page and
/// Download never pass one through.
fn redact(text: &str) -> String {
    let mut out = text.to_string();
    for key in ["token:", "--accessToken ", "accessToken="] {
        let mut from = 0;
        while let Some(at) = out[from..].find(key) {
            let value = from + at + key.len();
            let end = out[value..].find(|c: char| c.is_whitespace() || matches!(c, ')' | '"' | '\'' | ',' | ']' | '}')).map(|e| value + e).unwrap_or(out.len());
            if end > value && &out[value..end] != "<hidden>" {
                out.replace_range(value..end, "<hidden>");
            }
            from = value + "<hidden>".len().min(out.len() - value);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_names_are_safe_file_names() {
        assert_eq!(save_name("g", "2026-12-07 21-30"), "g game log 2026-12-07 21-30.txt");
        assert_eq!(save_name("a/b:c*", "x"), "a_b_c_ game log x.txt");
        assert_eq!(save_name("  ", "x"), "Minecraft game log x.txt");
    }

    #[test]
    fn history_lists_only_game_logs_newest_first_and_paths_are_checked() {
        let root = std::env::temp_dir().join(format!("sc-gamelog-hist-{}", std::process::id())).join("instances");
        let a = root.join("My_Profile").join("logs");
        let b = root.join("other").join("logs");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(a.join("launcher-20261201-100000.log"), "old\n").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(b.join("launcher-20261202-100000.log"), "new\n").unwrap();
        std::fs::write(b.join("latest.log"), "not ours\n").unwrap();
        std::fs::write(b.join("launcher-empty.log"), "").unwrap();
        let mut names = HashMap::new();
        names.insert("My_Profile".to_string(), "My Profile".to_string());
        let h = history(&root, &names, 10);
        assert_eq!(h.len(), 2);
        assert_eq!(h[0]["profile"], "other");
        assert_eq!(h[1]["profile"], "My Profile");
        let good = h[1]["path"].as_str().unwrap();
        assert!(checked_path(&root, good).is_some());
        assert!(checked_path(&root, b.join("latest.log").to_str().unwrap()).is_none());
        assert!(checked_path(&root.join("other"), good).is_none());
        assert!(checked_path(&root, "").is_none());
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn a_big_log_opens_at_a_line_start_near_its_end() {
        let dir = std::env::temp_dir().join(format!("sc-gamelog-tail-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("launcher-x.log");
        let line = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde\n"; // 64 bytes
        std::fs::write(&log, line.repeat((TAIL as usize / 64) + 100)).unwrap();
        let at = tail_start(&log).unwrap();
        assert!(at > 0 && at % 64 == 0);
        std::fs::write(&log, "small\n").unwrap();
        assert_eq!(tail_start(&log), Some(0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_access_token_is_never_shown() {
        let line = "[22:14:49] [Client thread/INFO]: (Session ID is token:eyJh.bc-d_e:1b2c3d4e)\n";
        assert_eq!(redact(line), "[22:14:49] [Client thread/INFO]: (Session ID is token:<hidden>)\n");
        assert_eq!(redact("java --username x --accessToken abc.def --uuid u"), "java --username x --accessToken <hidden> --uuid u");
        assert_eq!(redact("token:<hidden> and token: spaced"), "token:<hidden> and token: spaced");
        // A read that ends inside the token line waits for the rest of it.
        let dir = std::env::temp_dir().join(format!("sc-gamelog-tok-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("launcher.log");
        std::fs::write(&log, "ok\n(Session ID is token:eyJhbGci").unwrap();
        assert_eq!(read_from(&log, 0).unwrap(), ("ok\n".to_string(), 3));
        std::fs::write(&log, "ok\n(Session ID is token:eyJhbGciXYZ:uuid)\n").unwrap();
        assert_eq!(read_from(&log, 3).unwrap().0, "(Session ID is token:<hidden>)\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_in_order_and_holds_back_a_split_character() {
        let dir = std::env::temp_dir().join(format!("sc-gamelog-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("launcher.log");
        // "ab" then the first byte of "é" (0xC3 0xA9): the half character waits for the next read.
        std::fs::write(&log, [b'a', b'b', 0xC3]).unwrap();
        assert_eq!(read_from(&log, 0).unwrap(), ("ab".to_string(), 2));
        std::fs::write(&log, [b'a', b'b', 0xC3, 0xA9, b'\n']).unwrap();
        assert_eq!(read_from(&log, 2).unwrap(), ("\u{e9}\n".to_string(), 5));
        assert_eq!(read_from(&log, 5).unwrap(), (String::new(), 5));
        // A log shorter than where we were (replaced) starts over.
        assert_eq!(read_from(&log, 99).unwrap().1, 5);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// One file to send for a support question. Once the game has closed, the launcher's own lines
/// for that launch (launcher-shell.log from Play) and any game output that never reached log4j (launcher-<stamp>.log
/// lines missing from latest.log: a JVM that died before logging started, native crashes, early stderr) are appended
/// to `<instance>/logs/latest.log` under a clear header. A latest.log older than this launch is left alone, so the
/// block never lands on the previous session's log. Each part is capped; nothing here can fail the launcher.
pub fn combine(instance: &std::path::Path, launch_log: &std::path::Path, started: std::time::SystemTime, code: i32) {
    const CAP: usize = 512 * 1024;
    let latest = instance.join("logs").join("latest.log");
    let fresh = std::fs::metadata(&latest).and_then(|m| m.modified()).map(|t| t >= started).unwrap_or(false);
    if !fresh {
        crate::slog!("[gamelog] {} is not from this launch; launcher lines not added", latest.display());
        return;
    }
    let shell = crate::log::marked()
        .and_then(|(path, from)| {
            let mut f = std::fs::File::open(path).ok()?;
            f.seek(SeekFrom::Start(from)).ok()?;
            let mut bytes = Vec::new();
            f.take(CAP as u64).read_to_end(&mut bytes).ok()?;
            Some(String::from_utf8_lossy(&bytes).into_owned())
        })
        .unwrap_or_default();
    let game_text = std::fs::read_to_string(&latest).unwrap_or_default();
    let known: std::collections::HashSet<&str> = game_text.lines().map(str::trim_end).collect();
    let raw = std::fs::read(launch_log).unwrap_or_default();
    let raw = String::from_utf8_lossy(&raw);
    let mut missing = String::new();
    for line in raw.lines() {
        let line = line.trim_end();
        if line.is_empty() || known.contains(line) {
            continue;
        }
        if missing.len() + line.len() > CAP {
            missing.push_str("... (cut, the rest is in the launch log)\n");
            break;
        }
        missing.push_str(line);
        missing.push('\n');
    }
    let mut block = String::new();
    block.push_str(&format!("\n######## SourClient launcher, this launch (added after the game closed, exit code {code}) ########\n"));
    block.push_str("######## launcher-shell.log, from Play ########\n");
    block.push_str(if shell.trim().is_empty() { "(nothing)\n" } else { &shell });
    block.push_str(&format!("######## game output that is not above ({}) ########\n", launch_log.display()));
    block.push_str(if missing.is_empty() { "(nothing)\n" } else { &missing });
    block.push_str("######## end of launcher lines ########\n");
    match std::fs::OpenOptions::new().append(true).open(&latest).and_then(|mut f| std::io::Write::write_all(&mut f, block.as_bytes())) {
        Ok(()) => crate::slog!("[gamelog] launcher lines added to {}", latest.display()),
        Err(e) => crate::slog!("[gamelog] could not add launcher lines to {}: {e}", latest.display()),
    }
}

#[cfg(test)]
mod combine_tests {
    #[test]
    fn adds_only_lines_the_game_log_lacks_and_skips_a_stale_log() {
        let dir = std::env::temp_dir().join(format!("sour-combine-{}", std::process::id()));
        let logs = dir.join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        let latest = logs.join("latest.log");
        std::fs::write(&latest, "[00:00:01] [main/INFO]: hello\n").unwrap();
        let launch = logs.join("launcher-x.log");
        std::fs::write(&launch, "[00:00:01] [main/INFO]: hello\r\n# A fatal error has been detected\r\n").unwrap();
        // older than this launch: untouched
        super::combine(&dir, &launch, std::time::SystemTime::now() + std::time::Duration::from_secs(60), 1);
        assert_eq!(std::fs::read_to_string(&latest).unwrap(), "[00:00:01] [main/INFO]: hello\n");
        super::combine(&dir, &launch, std::time::UNIX_EPOCH, 1);
        let out = std::fs::read_to_string(&latest).unwrap();
        assert!(out.contains("exit code 1"));
        assert!(out.contains("# A fatal error has been detected\n"));
        assert_eq!(out.matches("hello").count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
