//! The backend login handshake (its network half).
//!
//! `auth/begin` -> Mojang `session/minecraft/join` (only with a valid access token) -> `auth/complete`.
//! The join is the call that matters: Mojang can suspend an account for "excessive or malicious traffic",
//! and pollers repeating a failing handshake with no backoff look exactly like that. So two rules live
//! here, in ONE place for every caller:
//!
//! - **Backoff, checked before any network call** - 30 s doubling to a 30 minute cap, cleared on success.
//!   A failing backend costs zero requests to Mojang, not one per poll. A failure that never reached Mojang
//!   (the line dropped at `auth/begin`, or no valid Minecraft token yet, so no join) has its own count starting
//!   at 5 s, so a first handshake that ran before the Microsoft token refreshed does not hold Gold back for 30 s.
//! - **One handshake per account in flight.** A backoff alone cannot stop concurrent pollers: each passes the
//!   check before the first failure lands. A caller that arrives while one is running waits for it and shares
//!   its result.
//!
//! The token cache and the ban map are bsession.rs. The answer carries the lines for `backend.log`. No token,
//! access token or session token is ever in a line.

use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::{Condvar, Mutex};

const BACKOFF_BASE_MS: i64 = 30_000;
const BACKOFF_MAX_MS: i64 = 30 * 60_000;
/// The first wait after a failure that sent nothing to Mojang. Same doubling, same cap.
pub const QUIET_BASE_MS: i64 = 5_000;
pub const MOJANG_JOIN_URL: &str = "https://sessionserver.mojang.com/session/minecraft/join";

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// A session token and its lifetime in seconds.
    Ok { token: String, expires_in: i64 },
    /// Inside the backoff window: nothing was sent.
    Backoff,
    /// Refused or unreachable. `clear_ban`: every failure except a 403 clears a stale ban.
    Failed { clear_ban: bool },
    /// 403 `banned`: an answer, not a login failure.
    Banned { reason: String, until: Option<i64> },
}

#[derive(Default)]
struct Inner {
    /// uuid -> (retry at ms, consecutive failures)
    backoff: HashMap<String, (i64, u32)>,
    /// uuid -> consecutive failures that made no Mojang call
    quiet: HashMap<String, u32>,
    in_flight: HashSet<String>,
    last: HashMap<String, Outcome>,
}

#[derive(Default)]
pub struct Handshakes {
    inner: Mutex<Inner>,
    done: Condvar,
}

pub struct Request<'a> {
    pub base: &'a str,
    pub uuid: &'a str,
    pub name: &'a str,
    /// Empty when the account has no valid Minecraft token (then no Mojang join).
    pub access_token: &'a str,
}

/// The three calls. `post(url, json)` returns (status, body); an Err is a thrown request.
pub type Post<'a> = &'a dyn Fn(&str, &str) -> Result<(u32, String), String>;

fn quote(s: &str) -> String {
    Value::from(s).to_string()
}

impl Handshakes {
    /// One handshake for `req.uuid`, or a share of the one already running for it.
    pub fn run(&self, req: &Request, now: &dyn Fn() -> i64, post: Post, join_url: &str, log: &mut Vec<String>) -> Outcome {
        let uuid = req.uuid.to_string();
        {
            let mut inner = self.inner.lock().unwrap();
            if inner.in_flight.contains(&uuid) {
                // Wait for it: a second caller must not start a second handshake (or a second join).
                while inner.in_flight.contains(&uuid) {
                    inner = self.done.wait(inner).unwrap();
                }
                return inner.last.get(&uuid).cloned().unwrap_or(Outcome::Backoff);
            }
            // BEFORE any network call. The whole point is that a failing backend costs zero requests.
            if let Some(&(retry_at, _)) = inner.backoff.get(&uuid) {
                if now() < retry_at {
                    return Outcome::Backoff;
                }
            }
            inner.in_flight.insert(uuid.clone());
        }
        let mut joined = false;
        let (outcome, why) = handshake(req, post, join_url, log, &mut joined);
        let mut inner = self.inner.lock().unwrap();
        match &outcome {
            Outcome::Ok { .. } => {
                // Cleared on success, so a backend that comes back is picked up on the next poll.
                inner.backoff.remove(&uuid);
                inner.quiet.remove(&uuid);
            }
            _ if !joined => {
                // The Mojang count is kept as it is, so a later failure after a join waits as long as it would have.
                let failures = inner.backoff.get(&uuid).map(|b| b.1).unwrap_or(0);
                let quiet = inner.quiet.get(&uuid).copied().unwrap_or(0) + 1;
                inner.quiet.insert(uuid.clone(), quiet);
                let wait = BACKOFF_MAX_MS.min(QUIET_BASE_MS << (quiet - 1).min(16));
                inner.backoff.insert(uuid.clone(), (now() + wait, failures));
                log.push(format!("backend handshake failed ({why}) before any Mojang call; attempt {quiet}, not retrying for {}s.", wait / 1000));
            }
            _ => {
                let failures = inner.backoff.get(&uuid).map(|b| b.1 + 1).unwrap_or(1);
                let wait = BACKOFF_MAX_MS.min(BACKOFF_BASE_MS << (failures - 1).min(16));
                inner.backoff.insert(uuid.clone(), (now() + wait, failures));
                log.push(format!(
                    "backend handshake failed ({why}); attempt {failures}, not retrying for {}s. This backoff exists so a failing backend cannot turn the pollers into a Mojang rate-limit breach.",
                    wait / 1000
                ));
            }
        }
        inner.in_flight.remove(&uuid);
        inner.last.insert(uuid, outcome.clone());
        self.done.notify_all();
        outcome
    }
}

/// The calls themselves. Returns the outcome and the backoff reason; `joined` is set once the Mojang join has
/// been sent.
fn handshake(req: &Request, post: Post, join_url: &str, log: &mut Vec<String>, joined: &mut bool) -> (Outcome, String) {
    let failed = |why: String| (Outcome::Failed { clear_ban: true }, why);
    let begin_body = format!(r#"{{"uuid":{},"name":{}}}"#, quote(req.uuid), quote(req.name));
    let (status, body) = match post(&format!("{}/auth/begin", req.base), &begin_body) {
        Ok(r) => r,
        Err(e) => {
            log.push(format!("backend login failed: {e}"));
            return failed(e);
        }
    };
    if status != 200 {
        log.push(format!("auth/begin -> {status} {body}"));
        return failed(format!("auth/begin {status}"));
    }
    let challenge = serde_json::from_str::<Value>(&body).ok().and_then(|v| v["challenge"].as_str().map(str::to_string)).unwrap_or_default();
    if challenge.trim().is_empty() {
        log.push("auth/begin returned no challenge".into());
        return failed("auth/begin gave no challenge".into());
    }

    // Prove account ownership to Mojang (same handshake as joining any MC server).
    if !req.access_token.trim().is_empty() {
        let join_body = format!(r#"{{"accessToken":{},"selectedProfile":{},"serverId":{}}}"#, quote(req.access_token), quote(req.uuid), quote(&challenge));
        *joined = true;
        match post(join_url, &join_body) {
            Ok((204, _)) => {}
            Ok((s, _)) => log.push(format!("mojang joinServer -> {s} (continuing; dev-auth backends accept anyway)")),
            Err(e) => {
                log.push(format!("backend login failed: {e}"));
                return failed(e);
            }
        }
    } else {
        log.push("no valid MC access token; attempting dev-auth login".into());
    }

    // + the launcher version and, from an official build, its build proof (checkin.rs - the backend tells our builds apart).
    let complete_body = format!(r#"{{"uuid":{},"name":{},"challenge":{}{}}}"#, quote(req.uuid), quote(req.name), quote(&challenge), crate::checkin::auth_fields(&challenge));
    let (status, body) = match post(&format!("{}/auth/complete", req.base), &complete_body) {
        Ok(r) => r,
        Err(e) => {
            log.push(format!("backend login failed: {e}"));
            return failed(e);
        }
    };
    if status != 200 {
        log.push(format!("auth/complete -> {status} {body}"));
        let why = format!("auth/complete {status}");
        if status == 403 {
            let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
            if v["error"].as_str() == Some("banned") {
                return (Outcome::Banned { reason: v["reason"].as_str().unwrap_or("").to_string(), until: v["until"].as_f64().map(|n| n as i64) }, why);
            }
            return (Outcome::Failed { clear_ban: false }, why);
        }
        return failed(why);
    }
    let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    let token = v["token"].as_str().unwrap_or("").to_string();
    if token.trim().is_empty() {
        log.push("auth/complete returned no token".into());
        return failed("auth/complete gave no token".into());
    }
    let expires_in = v["expiresIn"].as_f64().map(|n| n as i64).unwrap_or(3600);
    log.push(format!("backend session established for {} ({})", req.name, req.uuid));
    (Outcome::Ok { token, expires_in }, String::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    fn req<'a>(token: &'a str) -> Request<'a> {
        Request { base: "http://b", uuid: "u1", name: "Tester", access_token: token }
    }

    /// Scripted posts: path -> status/body, recording every call.
    fn script(answers: Vec<(&'static str, u32, &'static str)>) -> (impl Fn(&str, &str) -> Result<(u32, String), String>, Arc<Mutex<Vec<(String, String)>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        let post = move |url: &str, body: &str| {
            log.lock().unwrap().push((url.to_string(), body.to_string()));
            for (suffix, s, b) in &answers {
                if url.ends_with(suffix) {
                    return Ok((*s, b.to_string()));
                }
            }
            Err("no route".to_string())
        };
        (post, seen)
    }

    #[test]
    fn the_happy_handshake_joins_mojang_once_and_clears_the_backoff() {
        let (post, seen) = script(vec![
            ("/auth/begin", 200, r#"{"challenge":"CH"}"#),
            ("/join", 204, ""),
            ("/auth/complete", 200, r#"{"token":"SESSION","expiresIn":120}"#),
        ]);
        let h = Handshakes::default();
        let mut log = vec![];
        let got = h.run(&req("MCTOK"), &|| 0, &post, "http://m/join", &mut log);
        assert_eq!(got, Outcome::Ok { token: "SESSION".into(), expires_in: 120 });
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 3);
        assert_eq!(seen[0].1, r#"{"uuid":"u1","name":"Tester"}"#);
        assert_eq!(seen[1].1, r#"{"accessToken":"MCTOK","selectedProfile":"u1","serverId":"CH"}"#);
        assert_eq!(seen[2].1, format!(r#"{{"uuid":"u1","name":"Tester","challenge":"CH"{}}}"#, crate::checkin::auth_fields("CH")));
        assert_eq!(log, vec!["backend session established for Tester (u1)".to_string()]);
        assert!(log.iter().all(|l| !l.contains("MCTOK") && !l.contains("SESSION")), "no token in a log line");
    }

    #[test]
    fn a_failure_backs_off_before_any_request_and_doubles() {
        let (post, seen) = script(vec![("/auth/begin", 200, r#"{"challenge":"CH"}"#), ("/auth/complete", 401, r#"{"error":"not_verified"}"#)]);
        let h = Handshakes::default();
        let clock = RefCell::new(1_000_000i64);
        let now = || *clock.borrow();
        let mut log = vec![];
        assert_eq!(h.run(&req(""), &now, &post, "j", &mut log), Outcome::Failed { clear_ban: true });
        assert!(log.iter().any(|l| l.contains("auth/complete 401) before any Mojang call; attempt 1, not retrying for 5s")), "{log:?}");
        let calls = seen.lock().unwrap().len();
        assert_eq!(calls, 2, "no Mojang join without a valid token");
        *clock.borrow_mut() += 4_000;
        assert_eq!(h.run(&req(""), &now, &post, "j", &mut log), Outcome::Backoff);
        assert_eq!(seen.lock().unwrap().len(), calls, "the backoff costs zero requests");
        *clock.borrow_mut() += 2_000;
        let mut log2 = vec![];
        h.run(&req(""), &now, &post, "j", &mut log2);
        assert!(log2.iter().any(|l| l.contains("attempt 2, not retrying for 10s")), "{log2:?}");
    }

    #[test]
    fn a_failure_after_the_mojang_join_keeps_the_30s_ladder() {
        let (post, seen) = script(vec![("/auth/begin", 200, r#"{"challenge":"CH"}"#), ("/join", 204, ""), ("/auth/complete", 401, r#"{"error":"not_verified"}"#)]);
        let h = Handshakes::default();
        let clock = RefCell::new(1_000_000i64);
        let now = || *clock.borrow();
        let mut log = vec![];
        h.run(&req("MCTOK"), &now, &post, "http://m/join", &mut log);
        assert!(log.iter().any(|l| l.contains("auth/complete 401); attempt 1, not retrying for 30s")), "{log:?}");
        assert_eq!(seen.lock().unwrap().len(), 3);
        *clock.borrow_mut() += 29_000;
        assert_eq!(h.run(&req("MCTOK"), &now, &post, "http://m/join", &mut vec![]), Outcome::Backoff);
        assert_eq!(seen.lock().unwrap().len(), 3, "no join inside the window");
        // Quiet failures in between (the line drops at auth/begin) never shorten the next Mojang wait.
        *clock.borrow_mut() += 2_000;
        let (dead, _) = script(vec![]);
        h.run(&req("MCTOK"), &now, &dead, "http://m/join", &mut vec![]);
        *clock.borrow_mut() += 6_000;
        let mut log2 = vec![];
        h.run(&req("MCTOK"), &now, &post, "http://m/join", &mut log2);
        assert!(log2.iter().any(|l| l.contains("attempt 2, not retrying for 60s")), "{log2:?}");
    }

    #[test]
    fn banned_is_an_answer_and_a_plain_403_keeps_the_ban() {
        let (post, _) = script(vec![("/auth/begin", 200, r#"{"challenge":"CH"}"#), ("/auth/complete", 403, r#"{"error":"banned","reason":"cheating","until":1700000000000}"#)]);
        let got = Handshakes::default().run(&req(""), &|| 0, &post, "j", &mut vec![]);
        assert_eq!(got, Outcome::Banned { reason: "cheating".into(), until: Some(1_700_000_000_000) });
        let (post, _) = script(vec![("/auth/begin", 200, r#"{"challenge":"CH"}"#), ("/auth/complete", 403, r#"{"error":"nope"}"#)]);
        assert_eq!(Handshakes::default().run(&req(""), &|| 0, &post, "j", &mut vec![]), Outcome::Failed { clear_ban: false });
        let (post, _) = script(vec![]);
        let mut log = vec![];
        assert_eq!(Handshakes::default().run(&req(""), &|| 0, &post, "j", &mut log), Outcome::Failed { clear_ban: true });
        assert_eq!(log[0], "backend login failed: no route");
    }

    #[test]
    fn five_pollers_at_once_make_one_handshake() {
        let h = Arc::new(Handshakes::default());
        let begins = Arc::new(AtomicUsize::new(0));
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let mut threads = vec![];
        for _ in 0..5 {
            let (h, begins, gate) = (h.clone(), begins.clone(), gate.clone());
            threads.push(std::thread::spawn(move || {
                let post = |url: &str, _: &str| {
                    if url.ends_with("/auth/begin") {
                        begins.fetch_add(1, Ordering::SeqCst);
                        // Hold the first handshake open until every poller has arrived.
                        let (lock, cv) = &*gate;
                        let mut open = lock.lock().unwrap();
                        while !*open {
                            open = cv.wait(open).unwrap();
                        }
                        return Ok((200, r#"{"challenge":"CH"}"#.to_string()));
                    }
                    Ok((200, r#"{"token":"T","expiresIn":60}"#.to_string()))
                };
                h.run(&req(""), &|| 0, &post, "j", &mut vec![])
            }));
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
        {
            let (lock, cv) = &*gate;
            *lock.lock().unwrap() = true;
            cv.notify_all();
        }
        let results: Vec<Outcome> = threads.into_iter().map(|t| t.join().unwrap()).collect();
        assert_eq!(begins.load(Ordering::SeqCst), 1, "one handshake on the wire");
        assert!(results.iter().all(|r| *r == Outcome::Ok { token: "T".into(), expires_in: 60 }), "{results:?}");
    }
}
