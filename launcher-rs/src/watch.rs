//! The game watch's playtime bookkeeping.
//!
//! play.rs asks with `{pid, dataDir, startedAt, profile, version, instance, account, accounts}` when a game
//! is up; [`check`] refuses what cannot be watched, and [`watch`] then runs on its own thread:
//! - drops the start marker `<data>/stats/pending-<start>-<pid>.tsv` (so a session nobody sees finish is
//!   recovered by [`reconcile_pending`] on the next start);
//! - once a second, reads `<instance>/sourclient/active-account.json`: an in-game switch to another account
//!   cuts the session (the stretch so far is written under the old account, a new marker opens for the new
//!   one) and is pushed as `helper.game.account {pid, accountId}`;
//! - when the pid exits, writes the last stretch (servers scraped from `logs/latest.log`) to
//!   `<data>/stats/playtime.tsv` and pushes `helper.game.watched {pid, accountId}`. play.rs waits for
//!   that push (a few seconds at most) before saying `launch.done`, so the Playtime page never reads early.
//!
//! The rows keep the on-disk format existing installs already use: same columns, tabs and newlines flattened,
//! the platform's line separator, marker deleted BEFORE the row is appended.

use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const FILE_NAME: &str = "playtime.tsv";
const PENDING_PREFIX: &str = "pending-";
const SEP: &str = if cfg!(windows) { "\r\n" } else { "\n" };

/// Tabs and newlines become spaces, so a field never breaks a row.
fn sanitize(v: &str) -> String {
    v.replace(['\t', '\n', '\r'], " ")
}

/// A uuid as 32 lower-case hex digits, dashes dropped, or None.
pub fn normalize_uuid(raw: &str) -> Option<String> {
    let hex = raw.replace('-', "").to_lowercase();
    (hex.len() == 32 && hex.chars().all(|c| c.is_ascii_hexdigit())).then_some(hex)
}

/// Every char <= ' ' off both ends (control characters included, not just whitespace).
fn jtrim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// A server host as stored: trimmed, trailing dots off, lower case.
pub fn normalize_host(raw: &str) -> String {
    let mut host = jtrim(raw);
    while let Some(h) = host.strip_suffix('.') {
        host = h;
    }
    jtrim(host).to_lowercase()
}

/// The servers a `latest.log` names: ISO-8859-1 lines, `[CHAT]` skipped, first-seen order, at most 64 MB.
pub fn extract_servers(latest_log: &Path) -> Vec<String> {
    let mut servers: Vec<String> = vec![];
    let Ok(meta) = fs::metadata(latest_log) else { return servers };
    if !meta.is_file() || meta.len() > 64 * 1024 * 1024 {
        return servers;
    }
    let Ok(bytes) = fs::read(latest_log) else { return servers };
    let text: String = bytes.iter().map(|&b| b as char).collect();
    // readAllLines: \n, \r and \r\n all end a line.
    for line in text.split('\n').flat_map(|l| l.split('\r')) {
        if line.contains("[CHAT]") {
            continue;
        }
        let Some(idx) = line.find("Connecting to ") else { continue };
        let rest = jtrim(&line[idx + "Connecting to ".len()..]);
        let host = match rest.find(',') {
            Some(c) if c > 0 => normalize_host(&rest[..c]),
            _ => normalize_host(rest),
        };
        if !host.is_empty() && !servers.contains(&host) {
            servers.push(host);
        }
    }
    servers
}

/// At start-up: every start marker whose game is gone is filed as a
/// session, ending at its `latest.log`'s last write (servers scraped from it), or zero-length when there is no later
/// log - never lost. A marker whose pid is still alive and started around the session is left for the next start;
/// a marker that will not parse is dropped (it would otherwise be retried forever).
pub fn reconcile_pending(data: &str) {
    reconcile_pending_with(data, &process_still_running)
}

fn reconcile_pending_with(data: &str, running: &dyn Fn(u32, i64) -> bool) {
    if data.trim().is_empty() {
        return;
    }
    let Ok(entries) = fs::read_dir(Path::new(data).join("stats")) else { return };
    for marker in entries.flatten().map(|e| e.path()) {
        let name = marker.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if name.starts_with(PENDING_PREFIX) && name.ends_with(".tsv") && marker.is_file() {
            reconcile_marker(data, &marker, running);
        }
    }
}

/// A start marker in `folder`'s data folder says a game runs in an instance `same` accepts, and that game is alive.
pub fn marked_running(folder: &Path, same: &dyn Fn(&str) -> bool) -> bool {
    let Some(entries) = folder.ancestors().nth(2).and_then(|data| fs::read_dir(data.join("stats")).ok()) else { return false };
    entries.flatten().filter(|e| e.file_name().to_string_lossy().starts_with(PENDING_PREFIX)).any(|e| {
        let text = fs::read_to_string(e.path()).unwrap_or_default();
        let parts: Vec<&str> = text.lines().next().unwrap_or("").split('\t').collect();
        let (Some(Ok(start)), Some(Ok(pid)), Some(instance)) = (parts.first().map(|s| s.trim().parse()), parts.get(1).map(|s| s.trim().parse()), parts.get(4)) else { return false };
        same(instance.trim()) && process_still_running(pid, start)
    })
}

fn reconcile_marker(data: &str, marker: &Path, running: &dyn Fn(u32, i64) -> bool) {
    let parsed = (|| -> Option<(i64, u32, Vec<String>)> {
        let text = fs::read_to_string(marker).ok()?;
        let first = text.split('\n').next().unwrap_or("").trim_end_matches('\r');
        let parts: Vec<String> = first.split('\t').map(str::to_string).collect();
        if parts.len() < 4 {
            return Some((0, 0, parts)); // dropped below
        }
        Some((jtrim(&parts[0]).parse().ok()?, jtrim(&parts[1]).parse().ok()?, parts))
    })();
    let Some((start, pid, parts)) = parsed.filter(|(_, _, p)| p.len() >= 4) else {
        let _ = fs::remove_file(marker);
        return;
    };
    if running(pid, start) {
        return; // the game may still be up; try again next start
    }
    let mut end = start;
    let mut servers = Vec::new();
    if parts.len() >= 5 && !jtrim(&parts[4]).is_empty() {
        let log = Path::new(&parts[4]).join("logs").join("latest.log");
        let modified = fs::metadata(&log).ok().filter(|m| m.is_file()).and_then(|m| m.modified().ok());
        if let Some(t) = modified {
            let log_end = t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
            if log_end >= start {
                end = log_end;
                servers = extract_servers(&log);
            }
        }
    }
    let account = parts.get(5).map(|a| jtrim(a).to_string()).unwrap_or_default();
    let _ = fs::remove_file(marker);
    append(data, start, end, &parts[2], &parts[3], &servers, &account);
}

/// Alive AND started no more than a minute before the session (pid reuse guard). Can't
/// tell = running, so a possibly-live session is never filed.
#[cfg(windows)]
fn process_still_running(pid: u32, session_start: i64) -> bool {
    use windows::Win32::Foundation::{CloseHandle, FILETIME, WAIT_TIMEOUT};
    use windows::Win32::System::Threading::{GetProcessTimes, OpenProcess, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE};
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, pid) else { return false };
        let alive = WaitForSingleObject(h, 0) == WAIT_TIMEOUT;
        let (mut created, mut a, mut b, mut c) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let times = GetProcessTimes(h, &mut created, &mut a, &mut b, &mut c);
        let _ = CloseHandle(h);
        if !alive {
            return false;
        }
        if times.is_err() {
            return true;
        }
        let ticks = ((created.dwHighDateTime as u64) << 32) | created.dwLowDateTime as u64;
        let started_ms = (ticks as i64 - 116_444_736_000_000_000) / 10_000;
        started_ms >= session_start - 60_000
    }
}

#[cfg(not(windows))]
fn process_still_running(pid: u32, session_start: i64) -> bool {
    if !crate::unixproc::alive(pid) {
        return false;
    }
    crate::unixproc::started_ms(pid).map_or(true, |started| started >= session_start - 60_000)
}

/// Append one row to `playtime.tsv`. Best effort.
fn append(data: &str, start: i64, end: i64, profile: &str, version: &str, servers: &[String], account: &str) {
    let dir = Path::new(data).join("stats");
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let line = format!(
        "{start}\t{end}\t{}\t{}\t{}\t{}{SEP}",
        sanitize(profile),
        sanitize(version),
        sanitize(&servers.join(",")),
        sanitize(account)
    );
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(dir.join(FILE_NAME)) {
        let _ = f.write_all(line.as_bytes());
    }
}

/// One running game, filed under whoever is playing it now.
pub struct Session {
    data: String,
    pid: u32,
    profile: String,
    version: String,
    instance: String,
    segment_start: i64,
    account: String,
    marker: Option<PathBuf>,
}

impl Session {
    pub fn open(data: &str, start: i64, pid: u32, profile: &str, version: &str, instance: &str, account: &str) -> Session {
        let mut s = Session {
            data: data.to_string(),
            pid,
            profile: profile.to_string(),
            version: version.to_string(),
            instance: instance.to_string(),
            segment_start: start,
            account: account.to_string(),
            marker: None,
        };
        s.marker = s.begin();
        s
    }

    /// The start marker, or None when it could not be written.
    fn begin(&self) -> Option<PathBuf> {
        if self.data.is_empty() {
            return None;
        }
        let dir = Path::new(&self.data).join("stats");
        fs::create_dir_all(&dir).ok()?;
        let marker = dir.join(format!("{PENDING_PREFIX}{}-{}.tsv", self.segment_start, self.pid));
        let line = format!(
            "{}\t{}\t{}\t{}\t{}\t{}{SEP}",
            self.segment_start,
            self.pid,
            sanitize(&self.profile),
            sanitize(&self.version),
            sanitize(&self.instance),
            sanitize(&self.account)
        );
        fs::write(&marker, line).ok()?;
        Some(marker)
    }

    pub fn account(&self) -> &str {
        &self.account
    }

    /// An in-game account switch: true when the session was cut.
    pub fn switch_account(&mut self, new_account: &str, now: i64) -> bool {
        let Some(wanted) = normalize_uuid(new_account) else { return false };
        if Some(wanted) == normalize_uuid(&self.account) {
            return false;
        }
        let cut = now.max(self.segment_start);
        self.finish(cut);
        self.segment_start = cut;
        self.account = jtrim(new_account).to_string();
        self.marker = self.begin();
        true
    }

    /// End the session: marker deleted first, then the row.
    pub fn finish(&mut self, end: i64) {
        let servers = if self.instance.is_empty() { vec![] } else { extract_servers(&Path::new(&self.instance).join("logs").join("latest.log")) };
        if let Some(m) = self.marker.take() {
            let _ = fs::remove_file(m);
        }
        if !self.data.is_empty() {
            append(&self.data, self.segment_start, end, &self.profile, &self.version, &servers, &self.account);
        }
    }
}

/// The uuid switched to in game, from a marker no older than the
/// session. Only the uuid is read.
pub fn switched_account(instance: &str, session_start: i64) -> Option<String> {
    if instance.is_empty() {
        return None;
    }
    let file = Path::new(instance).join("sourclient").join("active-account.json");
    let meta = fs::metadata(&file).ok().filter(|m| m.is_file())?;
    let modified = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64;
    if modified < session_start {
        return None;
    }
    let v: Value = serde_json::from_str(&fs::read_to_string(&file).ok()?).ok()?;
    normalize_uuid(v["uuid"].as_str()?)
}

/// The spelling the launcher's own account list uses (so the Playtime page's filter matches).
fn stored_spelling(switched: &str, accounts: &[String]) -> String {
    accounts.iter().find(|k| k.replace('-', "").eq_ignore_ascii_case(switched)).cloned().unwrap_or_else(|| switched.to_string())
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// The watch loop. `wait_exit(ms)` is true once the game is gone; `on_switch` hears each cut. Returns the
/// account the last stretch was filed under.
pub fn run(ask: &Value, mut wait_exit: impl FnMut(u32) -> bool, mut now: impl FnMut() -> i64, mut on_switch: impl FnMut(&str)) -> String {
    let started = ask["startedAt"].as_i64().unwrap_or_else(&mut now);
    let accounts: Vec<String> = ask["accounts"].as_array().into_iter().flatten().filter_map(|a| a.as_str().map(str::to_string)).collect();
    let instance = ask["instance"].as_str().unwrap_or("").to_string();
    let mut session = Session::open(
        ask["dataDir"].as_str().unwrap_or(""),
        started,
        ask["pid"].as_u64().unwrap_or(0) as u32,
        ask["profile"].as_str().unwrap_or(""),
        ask["version"].as_str().unwrap_or(""),
        &instance,
        ask["account"].as_str().unwrap_or(""),
    );
    while !wait_exit(1000) {
        if let Some(switched) = switched_account(&instance, started) {
            let stored = stored_spelling(&switched, &accounts);
            if session.switch_account(&stored, now()) {
                on_switch(session.account());
            }
        }
    }
    session.finish(now());
    session.account().to_string()
}

/// Waits up to `ms` for `pid` to end. A pid that cannot be opened counts as gone.
#[cfg(windows)]
pub struct Pid(Option<windows::Win32::Foundation::HANDLE>);

#[cfg(windows)]
impl Pid {
    pub fn open(pid: u32) -> Pid {
        use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};
        Pid(unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }.ok())
    }
    pub fn wait(&self, ms: u32) -> bool {
        use windows::Win32::Foundation::WAIT_TIMEOUT;
        use windows::Win32::System::Threading::WaitForSingleObject;
        match self.0 {
            Some(h) => (unsafe { WaitForSingleObject(h, ms) }) != WAIT_TIMEOUT,
            None => true,
        }
    }
}

#[cfg(windows)]
impl Drop for Pid {
    fn drop(&mut self) {
        if let Some(h) = self.0.take() {
            let _ = unsafe { windows::Win32::Foundation::CloseHandle(h) };
        }
    }
}

#[cfg(not(windows))]
pub struct Pid(u32);

#[cfg(not(windows))]
impl Pid {
    pub fn open(pid: u32) -> Pid {
        Pid(pid)
    }
    pub fn wait(&self, ms: u32) -> bool {
        crate::unixproc::wait(self.0, ms)
    }
}

/// The ask: refuse what cannot be watched (the game then runs without a playtime watch); else [`watch`]
/// watches on its own thread, and its `push(action, fields)` reaches the caller.
pub fn check(ask: &Value) -> Result<(), String> {
    if ask["pid"].as_u64().unwrap_or(0) == 0 {
        return Err("no pid".into());
    }
    if ask["dataDir"].as_str().unwrap_or("").is_empty() {
        return Err("no data directory".into());
    }
    Ok(())
}

pub fn watch(ask: &Value, push: impl Fn(&str, Value)) {
    let pid = ask["pid"].as_u64().unwrap_or(0) as u32;
    let handle = Pid::open(pid);
    crate::slog!("[watch] game pid {pid}: watching ({:?})", ask["profile"].as_str().unwrap_or(""));
    let account = run(ask, |ms| handle.wait(ms), now_ms, |a| {
        crate::slog!("[watch] game pid {pid}: in-game account switch, session cut");
        push("helper.game.account", json!({ "pid": pid, "accountId": a }));
    });
    crate::slog!("[watch] game pid {pid}: ended, session written");
    push("helper.game.watched", json!({ "pid": pid, "accountId": account }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_markers_are_filed_like_reconcile_pending() {
        let data = std::env::temp_dir().join(format!("sour-reconcile-{}", std::process::id()));
        let stats = data.join("stats");
        let inst = data.join("inst");
        fs::create_dir_all(inst.join("logs")).unwrap();
        fs::create_dir_all(&stats).unwrap();
        fs::write(inst.join("logs/latest.log"), "[12:00:00] [Client thread/INFO]: Connecting to mc.hypixel.net, 25565\n").unwrap();
        let start = 1_000i64;
        fs::write(stats.join("pending-1000-7.tsv"), format!("{start}\t7\tg\t1.8.9\t{}\tacc1\r\n", inst.display())).unwrap();
        fs::write(stats.join("pending-5-8.tsv"), "5\t8\tlive\t1.8.9\t\t\r\n").unwrap();
        fs::write(stats.join("pending-bad.tsv"), "nonsense").unwrap();
        let d = data.to_string_lossy().into_owned();
        reconcile_pending_with(&d, &|pid, _| pid == 8);
        let rows = fs::read_to_string(stats.join(FILE_NAME)).unwrap();
        let cols: Vec<&str> = rows.trim_end().split('\t').collect();
        assert_eq!(cols[0], "1000");
        assert!(cols[1].parse::<i64>().unwrap() > start, "ends at the log's last write");
        assert_eq!((cols[2], cols[3], cols[5]), ("g", "1.8.9", "acc1"));
        assert!(!cols[4].is_empty(), "servers scraped: {}", cols[4]);
        assert!(!stats.join("pending-1000-7.tsv").exists() && !stats.join("pending-bad.tsv").exists());
        assert!(stats.join("pending-5-8.tsv").exists(), "a live game's marker stays");
        let _ = fs::remove_dir_all(&data);
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sour-watch-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn hosts_and_servers_read_like_java() {
        assert_eq!(normalize_host("  MC.Hypixel.NET.. "), "mc.hypixel.net");
        let d = temp("servers");
        let log = d.join("latest.log");
        // \xA7 = a colour code, invalid UTF-8 on its own; a chat echo is skipped; \r\n and \n both end lines.
        let mut bytes = b"[12:00:00] [Client thread/INFO]: Connecting to mc.hypixel.net., 25565\r\n".to_vec();
        bytes.extend_from_slice(b"[12:01:00] [CHAT] \xA7aConnecting to evil.example, 1\n");
        bytes.extend_from_slice(b"[12:02:00] Connecting to MC.HYPIXEL.NET, 25565\n[12:03:00] Connecting to play.example.org\n");
        fs::write(&log, bytes).unwrap();
        assert_eq!(extract_servers(&log), vec!["mc.hypixel.net".to_string(), "play.example.org".to_string()]);
        assert!(extract_servers(&d.join("missing.log")).is_empty());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_session_writes_the_marker_then_javas_row_and_an_in_game_switch_cuts_it() {
        let d = temp("session");
        let data = d.join("data");
        let inst = d.join("inst");
        fs::create_dir_all(inst.join("logs")).unwrap();
        fs::create_dir_all(inst.join("sourclient")).unwrap();
        fs::write(inst.join("logs/latest.log"), "Connecting to mc.hypixel.net, 25565\n").unwrap();
        let old = "11111111-2222-3333-4444-555555555555";
        let new = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";
        let ask = json!({ "pid": 4242, "dataDir": data.to_str().unwrap(), "startedAt": 1000, "profile": "My\tProfile",
            "version": "1.8.9", "instance": inst.to_str().unwrap(), "account": old, "accounts": [old, new] });
        let mut ticks = 0;
        let mut clock = 1000;
        let mut cuts = vec![];
        let account = run(
            &ask,
            |_| {
                ticks += 1;
                let marker = data.join("stats/pending-1000-4242.tsv");
                if ticks == 1 {
                    // The marker is there while the game runs: one line, with the instance path and account.
                    let line = fs::read_to_string(&marker).unwrap();
                    assert_eq!(line, format!("1000\t4242\tMy Profile\t1.8.9\t{}\t{old}{SEP}", inst.display()));
                    // The player switches in game (the file is written as the launcher writes it: no dashes).
                    fs::write(inst.join("sourclient/active-account.json"), r#"{"uuid":"AAAAAAAABBBBCCCCDDDDEEEEEEEEEEEE","token":"x"}"#).unwrap();
                }
                ticks >= 3
            },
            || {
                clock += 500;
                clock
            },
            |a| cuts.push(a.to_string()),
        );
        assert_eq!(account, new, "stored in the launcher's own spelling");
        assert_eq!(cuts, vec![new.to_string()], "cut once: the same file again is the same account");
        let rows = fs::read_to_string(data.join("stats/playtime.tsv")).unwrap();
        // The clock is read on each look at the switch file: 1500 = the cut, 2000 = the second look, 2500 = the end.
        assert_eq!(rows, format!("1000\t1500\tMy Profile\t1.8.9\tmc.hypixel.net\t{old}{SEP}1500\t2500\tMy Profile\t1.8.9\tmc.hypixel.net\t{new}{SEP}"));
        let left: Vec<_> = fs::read_dir(data.join("stats")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        assert_eq!(left, vec!["playtime.tsv".to_string()], "every marker removed");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn an_old_switch_marker_and_a_bad_uuid_change_nothing() {
        let d = temp("stale");
        fs::create_dir_all(d.join("sourclient")).unwrap();
        fs::write(d.join("sourclient/active-account.json"), r#"{"uuid":"aaaaaaaabbbbccccddddeeeeeeeeeeee"}"#).unwrap();
        let later = now_ms() + 60_000;
        assert_eq!(switched_account(d.to_str().unwrap(), later), None, "older than the session");
        assert_eq!(switched_account(d.to_str().unwrap(), 0).as_deref(), Some("aaaaaaaabbbbccccddddeeeeeeeeeeee"));
        fs::write(d.join("sourclient/active-account.json"), r#"{"uuid":"not-a-uuid"}"#).unwrap();
        assert_eq!(switched_account(d.to_str().unwrap(), 0), None);
        let mut s = Session::open("", 5, 1, "p", "v", "", "aaaaaaaabbbbccccddddeeeeeeeeeeee");
        assert!(!s.switch_account("AAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE", 9), "same account, dashes and case aside");
        assert!(!s.switch_account("", 9));
        let _ = fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    #[test]
    fn a_pid_that_is_gone_ends_the_wait() {
        let mut child = std::process::Command::new("cmd").args(["/c", "exit 3"]).spawn().unwrap();
        let pid = Pid::open(child.id());
        let _ = child.wait();
        assert!(pid.wait(2000));
        assert!(Pid::open(0).wait(10), "unopenable = gone");
        let me = Pid::open(std::process::id());
        assert!(!me.wait(10), "a live one times out");
    }
}
