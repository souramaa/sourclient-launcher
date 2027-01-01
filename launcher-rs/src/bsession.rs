//! The backend session-token store and the ban map. Every page that talks to the backend (cloaks, creators,
//! friends, notifications, privacy, report, standing, CurseForge) gets its bearer through [`bearer`].
//!
//! Before this, every Rust page that talks to the backend (admin, cloaks, creators, friends, notifications,
//! privacy, report, standing, CurseForge) asked Java for a bearer (`helper.backendSession`), and Java asked the
//! shell to run the handshake when its cache was empty - two hops for a token the shell then held anyway. Now:
//! - the cache and the ban map are HERE; Java's remaining callers (its pollers, the Play button's ban check) ask
//!   through the existing `backend.session` ask, which reads this cache first, and `backend.forget` drops one;
//! - Rust callers use [`bearer`] directly and never touch Java.
//!
//! Java's rules, unchanged: a token is kept until a minute before it expires (and at least a minute); success
//! clears a recorded ban; a 403 `banned` records one; every other failure clears it; a `fresh` ask (the launch's
//! ban check) drops the ban first, so a ban that cannot be re-confirmed is never enforced.
//! It keeps the working token until the answer is a new one or a ban: Mojang being down for a moment at Play used
//! to leave the account without a session until the backoff ended (31 Dec). The backoff and the one-handshake-per-account rule stay in handshake.rs.
//! No token is ever logged.

use crate::handshake::{Handshakes, Outcome, Request, MOJANG_JOIN_URL};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

#[derive(Default)]
struct Inner {
    /// uuid -> (token, usable until ms)
    tokens: HashMap<String, (String, i64)>,
    /// uuid -> (reason, until ms)
    bans: HashMap<String, (String, Option<i64>)>,
}

#[derive(Default)]
pub struct Tokens {
    inner: Mutex<Inner>,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// `Uuids.normalize`: 32 lowercase hex, dashes dropped, else None.
pub fn normalize_uuid(raw: &str) -> Option<String> {
    let hex = raw.replace('-', "").to_lowercase();
    (hex.len() == 32 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then_some(hex)
}

/// `SourBackendService.NAME_RE`: `^[A-Za-z0-9_]{1,16}$`.
pub fn valid_name(name: &str) -> bool {
    (1..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Cache lifetime: a minute short of the backend's, never under a minute.
pub fn usable_until(now: i64, expires_in_s: i64) -> i64 {
    now + 60_000i64.max(expires_in_s * 1000 - 60_000)
}

impl Tokens {
    /// The cached token, or the outcome of a handshake (shared with any already running for this account).
    pub fn session(&self, req: &Request, fresh: bool, now: &dyn Fn() -> i64, run: &dyn Fn(&Request) -> Outcome) -> Outcome {
        {
            let mut inner = self.inner.lock().unwrap();
            if fresh {
                inner.bans.remove(req.uuid);
            } else if let Some((token, until)) = inner.tokens.get(req.uuid) {
                if now() < *until {
                    return Outcome::Ok { token: token.clone(), expires_in: (until - now()) / 1000 };
                }
            }
        }
        let outcome = run(req);
        let mut inner = self.inner.lock().unwrap();
        match &outcome {
            Outcome::Ok { token, expires_in } => {
                inner.bans.remove(req.uuid);
                inner.tokens.insert(req.uuid.to_string(), (token.clone(), usable_until(now(), *expires_in)));
            }
            Outcome::Banned { reason, until } => {
                inner.tokens.remove(req.uuid);
                inner.bans.insert(req.uuid.to_string(), (reason.clone(), *until));
            }
            Outcome::Failed { clear_ban: true } => {
                inner.bans.remove(req.uuid);
            }
            _ => {}
        }
        outcome
    }

    /// `bannedAccounts.remove`: a ban that is not re-confirmed is not kept.
    pub fn clear_ban(&self, uuid: &str) {
        self.inner.lock().unwrap().bans.remove(uuid);
    }

    pub fn forget(&self, uuid: &str) {
        self.inner.lock().unwrap().tokens.remove(uuid);
    }

    pub fn ban(&self, uuid: &str) -> Option<(String, Option<i64>)> {
        self.inner.lock().unwrap().bans.get(uuid).cloned()
    }

    /// The cached (token, usable until) for `uuid`, if any.
    fn cached(&self, uuid: &str) -> Option<(String, i64)> {
        self.inner.lock().unwrap().tokens.get(uuid).cloned()
    }

    /// A token read back from disk, only where memory holds none.
    fn seed(&self, uuid: &str, token: String, until: i64) {
        self.inner.lock().unwrap().tokens.entry(uuid.to_string()).or_insert((token, until));
    }
}

/*
 * The token survives a launcher restart, so friends and Gold show up quickly at start.
 *
 * In memory only, every start would run the whole handshake - Mojang joinServer plus auth/begin and
 * auth/complete, ~1 s per account and the one thing friends, /me and notifications all wait on. The
 * backend's token is good for 24 h (`tokenTtlHours`), so a restart inside that window reuses it.
 *
 * Kept like the account tokens and the verified plan: DPAPI-encrypted, and NEVER written when DPAPI did not really
 * encrypt it (a plain file is neither written nor trusted). Nothing is lost by trusting it: the backend checks
 * bans on EVERY request (auth.js requireAuth), the launch's ban check is a `fresh` ask that deletes this file
 * when the answer is a ban, a forget (any caller's 401) deletes it, and meinfo's /me drops a refused token and handshakes once.
 */
fn token_file(data_dir: &str, uuid: &str) -> std::path::PathBuf {
    std::path::Path::new(data_dir).join("cache").join(format!("bsession-{uuid}.dat"))
}

fn data_dir_of(app: &AppHandle) -> String {
    app.state::<crate::state::StateHub>().get(&["settings", "dataDirectory"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

fn load_persisted(app: &AppHandle, uuid: &str) {
    let tokens = app.state::<Tokens>();
    if tokens.cached(uuid).is_some() {
        return;
    }
    let dir = data_dir_of(app);
    if dir.trim().is_empty() {
        return;
    }
    let Ok(stored) = std::fs::read_to_string(token_file(&dir, uuid)) else { return };
    let stored = stored.trim();
    if !stored.starts_with(crate::dpapi::MARKER) {
        return; // not encrypted - never trusted
    }
    let line = crate::dpapi::reveal(stored);
    if let Some((token, until)) = read_persisted(&line, uuid, now_ms()) {
        tokens.seed(uuid, token, until);
    }
}

/// `uuid|token|until` -> (token, until) when it is this account's and still usable.
fn read_persisted(line: &str, uuid: &str, now: i64) -> Option<(String, i64)> {
    let mut f = line.splitn(3, '|');
    let (who, token, until) = (f.next()?, f.next()?, f.next()?.parse::<i64>().ok()?);
    (who == uuid && !token.is_empty() && now < until).then(|| (token.to_string(), until))
}

fn persist(app: &AppHandle, uuid: &str, token: &str, until: i64) {
    let dir = data_dir_of(app);
    if dir.trim().is_empty() {
        return;
    }
    let stored = crate::dpapi::protect(&format!("{uuid}|{token}|{until}"));
    if !stored.starts_with(crate::dpapi::MARKER) {
        return;
    }
    let file = token_file(&dir, uuid);
    let _ = file.parent().map(std::fs::create_dir_all).unwrap_or(Ok(())).and_then(|()| std::fs::write(&file, stored));
}

fn unpersist(app: &AppHandle, uuid: &str) {
    let dir = data_dir_of(app);
    if !dir.trim().is_empty() {
        let _ = std::fs::remove_file(token_file(&dir, uuid));
    }
}

/// Drop `uuid`'s token from memory AND disk (a 401, a sign-out).
pub fn forget_token(app: &AppHandle, uuid: &str) {
    app.state::<Tokens>().forget(uuid);
    unpersist(app, uuid);
}

/// `[yyyy-MM-dd HH:mm:ss] [SourBackend] <line>` into `<dataDir>/logs/backend.log`.
pub fn backend_log(data_dir: &str, lines: &[String]) {
    let prefixed: Vec<String> = lines.iter().map(|l| format!("[SourBackend] {l}")).collect();
    launcher_log(data_dir, "backend.log", &prefixed);
}

/// `LauncherLogService.log`: `[yyyy-MM-dd HH:mm:ss] <line>` appended to `<dataDir>/logs/<file>`, rolled at 1.25 MB
/// with four kept.
pub fn launcher_log(data_dir: &str, file_name: &str, lines: &[String]) {
    if data_dir.trim().is_empty() || lines.is_empty() {
        return;
    }
    let dir = std::path::Path::new(data_dir).join("logs");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let file = dir.join(file_name);
    if std::fs::metadata(&file).map(|m| m.len() >= 1_250_000).unwrap_or(false) {
        for i in (1..=4).rev() {
            let from = dir.join(format!("{file_name}.{i}"));
            if from.exists() {
                let _ = std::fs::rename(&from, dir.join(format!("{file_name}.{}", i + 1)));
            }
        }
        let _ = std::fs::rename(&file, dir.join(format!("{file_name}.1")));
    }
    let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    let mut out = String::new();
    for line in lines {
        out.push_str(&format!("[{stamp}] {line}\r\n"));
    }
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&file) {
        let _ = f.write_all(out.as_bytes());
    }
}

/// The network half for one request (handshake.rs, under its backoff and in-flight rule).
fn network(app: &AppHandle, req: &Request, log: &mut Vec<String>) -> Outcome {
    let client = match crate::http::Client::new() {
        Ok(c) => c,
        Err(e) => {
            log.push(format!("backend login failed: {e}"));
            return Outcome::Failed { clear_ban: true };
        }
    };
    let post = |url: &str, body: &str| client.exchange("POST", url, Some("Content-Type: application/json"), Some(body.as_bytes()));
    app.state::<Handshakes>().run(req, &now_ms, &post, MOJANG_JOIN_URL, log)
}

/// One session for `req` through the store: cache, then the handshake. `log` gets the backend.log lines.
pub fn session_for(app: &AppHandle, req: &Request, fresh: bool, log: &mut Vec<String>) -> Outcome {
    let tokens = app.state::<Tokens>();
    load_persisted(app, req.uuid);
    let before = tokens.cached(req.uuid);
    let cell = std::cell::RefCell::new(std::mem::take(log));
    let outcome = tokens.session(req, fresh, &now_ms, &|r| network(app, r, &mut cell.borrow_mut()));
    *log = cell.into_inner();
    if matches!(outcome, Outcome::Banned { .. }) {
        unpersist(app, req.uuid);
    }
    if matches!(outcome, Outcome::Ok { .. }) {
        let after = tokens.cached(req.uuid);
        if after != before {
            if let Some((token, until)) = after {
                persist(app, req.uuid, &token, until);
            }
        }
    }
    outcome
}

/// The active account's backend base URL and a session token, for the shell's own backend calls. None = backend
/// off, not signed in, a name the backend refuses, or no session (backoff, refused, banned). `forget` drops the
/// cached token first (the caller was just answered 401). Blocking: it may run the handshake.
pub fn bearer(app: &AppHandle, forget: bool) -> Option<(String, String)> {
    let hub = app.state::<crate::state::StateHub>();
    let accounts = hub.get(&["accounts"]).unwrap_or(Value::Null);
    let active = hub.get(&["activeAccountId"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    let account = crate::accounts::active_account(&accounts, &active)?.clone();
    bearer_for(app, &account, forget)
}

/// [`bearer`] for any signed-in account (the tier sweep asks about accounts that are not the active one).
pub fn bearer_for(app: &AppHandle, account: &Value, forget: bool) -> Option<(String, String)> {
    let hub = app.state::<crate::state::StateHub>();
    let base = crate::cloak::base_url(app);
    if base.is_empty() {
        return None;
    }
    let uuid = normalize_uuid(account["uuid"].as_str().unwrap_or(""))?;
    let name = account["displayName"].as_str().filter(|n| !n.trim().is_empty()).unwrap_or("Unnamed Account").to_string();
    if !valid_name(&name) {
        return None;
    }
    if forget {
        forget_token(app, &uuid);
    }
    let access = if crate::session::has_valid_access_token(account, now_ms()) {
        crate::dpapi::reveal(account["accessToken"].as_str().unwrap_or(""))
    } else {
        String::new()
    };
    if access.is_empty() && app.state::<crate::session::Sessions>().is_refreshing(account) {
        // Its Minecraft token is being renewed: a handshake without one is refused and starts the backoff, so only a kept session counts.
        load_persisted(app, &uuid);
        return app.state::<Tokens>().cached(&uuid).filter(|(_, until)| now_ms() < *until).map(|(token, _)| (base, token));
    }
    let mut log = Vec::new();
    let req = Request { base: &base, uuid: &uuid, name: &name, access_token: &access };
    let outcome = session_for(app, &req, false, &mut log);
    let data_dir = hub.get(&["settings", "dataDirectory"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    backend_log(&data_dir, &log);
    if !log.is_empty() {
        let why = log.iter().find(|l| l.starts_with("backend handshake failed")).map(|l| format!(": {l}")).unwrap_or_default();
        crate::slog!("[bsession] +{}ms {uuid}: shell bearer, handshake {}{why}", crate::timing::since_ms(), if matches!(outcome, Outcome::Ok { .. }) { "ok" } else { "no session" });
    }
    match outcome {
        Outcome::Ok { token, .. } => Some((base, token)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn req() -> Request<'static> {
        Request { base: "http://b", uuid: "u1", name: "Tester", access_token: "" }
    }

    #[test]
    fn names_and_uuids_follow_java() {
        assert_eq!(normalize_uuid("3c4D5e6F-7081-4293-8B4c-5d6E7f8091a2").as_deref(), Some("3c4d5e6f708142938b4c5d6e7f8091a2"));
        assert_eq!(normalize_uuid("zz"), None);
        assert!(valid_name("Some_Name1"));
        assert!(!valid_name("Unnamed Account"));
        assert!(!valid_name("seventeen_chars__"));
        assert!(!valid_name(""));
    }

    #[test]
    fn a_token_is_cached_until_a_minute_before_it_dies() {
        let t = Tokens::default();
        let calls = Cell::new(0);
        let run = |_: &Request| {
            calls.set(calls.get() + 1);
            Outcome::Ok { token: "T".into(), expires_in: 3600 }
        };
        let now = Cell::new(1_000_000i64);
        let clock = || now.get();
        assert!(matches!(t.session(&req(), false, &clock, &run), Outcome::Ok { .. }));
        assert!(matches!(t.session(&req(), false, &clock, &run), Outcome::Ok { .. }));
        assert_eq!(calls.get(), 1, "second call served from the cache");
        now.set(1_000_000 + 3_540_000);
        t.session(&req(), false, &clock, &run);
        assert_eq!(calls.get(), 2, "expired a minute early");
        assert_eq!(usable_until(0, 30), 60_000, "never under a minute");
    }

    #[test]
    fn bans_are_recorded_cleared_and_dropped_by_a_fresh_ask() {
        let t = Tokens::default();
        let clock = || 0i64;
        let banned = |_: &Request| Outcome::Banned { reason: "x".into(), until: Some(5) };
        t.session(&req(), false, &clock, &banned);
        assert_eq!(t.ban("u1"), Some(("x".into(), Some(5))));
        // A fresh ask that cannot re-confirm (backoff: nothing sent) leaves no ban behind.
        t.session(&req(), true, &clock, &|_: &Request| Outcome::Backoff);
        assert_eq!(t.ban("u1"), None);
        t.session(&req(), false, &clock, &banned);
        t.session(&req(), false, &clock, &|_: &Request| Outcome::Failed { clear_ban: false });
        assert!(t.ban("u1").is_some(), "a 403 that was not 'banned' keeps it");
        t.session(&req(), false, &clock, &|_: &Request| Outcome::Failed { clear_ban: true });
        assert_eq!(t.ban("u1"), None);
    }

    #[test]
    fn a_kept_token_is_only_read_back_for_its_own_account_while_usable() {
        assert_eq!(read_persisted("u1|tok.en|500", "u1", 100), Some(("tok.en".into(), 500)));
        assert_eq!(read_persisted("u1|tok|500", "u2", 100), None, "another account's file");
        assert_eq!(read_persisted("u1|tok|500", "u1", 500), None, "expired");
        assert_eq!(read_persisted("u1||500", "u1", 100), None, "no token");
        assert_eq!(read_persisted("garbage", "u1", 100), None);
        let t = Tokens::default();
        t.seed("u1", "A".into(), 9);
        t.seed("u1", "B".into(), 9);
        assert_eq!(t.cached("u1"), Some(("A".into(), 9)), "a seed never replaces a live token");
    }

    #[test]
    fn a_fresh_ask_that_fails_keeps_the_working_token_and_a_ban_drops_it() {
        let t = Tokens::default();
        let clock = || 0i64;
        let ok = |_: &Request| Outcome::Ok { token: "T".into(), expires_in: 3600 };
        let never = |_: &Request| -> Outcome { panic!("the kept token answers") };
        t.session(&req(), false, &clock, &ok);
        for failure in [Outcome::Failed { clear_ban: true }, Outcome::Backoff] {
            assert_eq!(t.session(&req(), true, &clock, &|_: &Request| failure.clone()), failure, "the ban check still sees the failure");
            assert!(matches!(t.session(&req(), false, &clock, &never), Outcome::Ok { .. }));
        }
        t.session(&req(), true, &clock, &|_: &Request| Outcome::Banned { reason: "x".into(), until: None });
        assert_eq!(t.cached("u1"), None);
    }

    #[test]
    fn a_fresh_ask_and_a_forget_ask_again() {
        let t = Tokens::default();
        let calls = Cell::new(0);
        let run = |_: &Request| {
            calls.set(calls.get() + 1);
            Outcome::Ok { token: "T".into(), expires_in: 3600 }
        };
        let clock = || 0i64;
        t.session(&req(), false, &clock, &run);
        t.session(&req(), true, &clock, &run);
        t.forget("u1");
        t.session(&req(), false, &clock, &run);
        assert_eq!(calls.get(), 3);
    }
}
