//! Keeping a signed-in account's Minecraft token alive.
//!
//! The rules, not the wiring: which account needs a refresh, the HARD per-account budget of six automatic
//! refreshes an hour (account suspensions have come from refresh loops - a failed handshake repeated, and a
//! SUCCESSFUL refresh repeated every 20 s - and this cap is the one guard no caller can write around), one
//! refresh in flight per account, the allow-list block that only a new sign-in fixes, and the line the
//! account card shows. Every function takes `now_ms`, so the budget is tested on a fake clock.
//!
//! Interactive sign-in is deliberately outside the budget: the device-code poll is a person's click,
//! bounded by them and by Microsoft's `expires_in`.

// Not every function here has a caller outside the tests.
#![allow(dead_code)]

use crate::msauth::{AuthError, Chain, MsaConfig, LEGACY_CLIENT_ID};
use serde_json::Value;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Mutex;

/// Refresh anything expiring within ten minutes - the Mojang handshake and two
/// backend calls come straight after, and a token that dies halfway through reads as a broken backend.
pub const REFRESH_MARGIN_MS: i64 = 10 * 60_000;
pub const REFRESH_BUDGET_PER_HOUR: usize = 6;
const REFRESH_BUDGET_WINDOW_MS: i64 = 60 * 60_000;
pub const NAME_CHECK_LAUNCH_GAP_MS: i64 = 30_000;
pub const NAME_CHECK_BACKGROUND_GAP_MS: i64 = 6 * 60 * 60_000;

/// Local accounts never need a Microsoft token.
pub fn refreshable(account: &Value) -> bool {
    account.is_object() && !text(&account["type"]).eq_ignore_ascii_case("Local")
}

/// A token, with more than a minute left.
pub fn has_valid_access_token(account: &Value, now_ms: i64) -> bool {
    !blank(&text(&account["accessToken"])) && now_ms < expires_at(account) - 60_000
}

/// No token, or inside the ten-minute margin.
pub fn is_stale(account: &Value, now_ms: i64) -> bool {
    refreshable(account) && (blank(&text(&account["accessToken"])) || now_ms >= expires_at(account) - REFRESH_MARGIN_MS)
}

fn expires_at(account: &Value) -> i64 {
    account["accessTokenExpiresAt"].as_i64().or_else(|| account["accessTokenExpiresAt"].as_f64().map(|f| f as i64)).unwrap_or(0)
}

/// What a refresh attempt came to. The caller does the state work: [`Refresh::Adopted`] replaces the
/// account (same id, the active slot keeps pointing at it); [`Refresh::AllowlistBlocked`] also stamps
/// `settings.microsoftAllowlistBlockedAt`, so the next sign-in goes straight to the fallback.
#[derive(Debug, Clone, PartialEq)]
pub enum Refresh {
    /// Nothing needed doing, or another refresh of it is already running, or the budget said no.
    Unchanged,
    Adopted(Value),
    Failed,
    AllowlistBlocked,
}

/// The process-wide session flags. Never persisted: they describe this second.
#[derive(Default)]
pub struct Sessions {
    inner: Mutex<Flags>,
}

#[derive(Default)]
struct Flags {
    in_flight: HashSet<String>,
    failed: HashSet<String>,
    allowlist_blocked: HashSet<String>,
    refresh_times: HashMap<String, VecDeque<i64>>,
    budget_reported: HashSet<String>,
    name_checked_at: HashMap<String, i64>,
    /// The last refresh error per account, for the ask's answer (the launch shows it).
    last_message: HashMap<String, String>,
}

impl Sessions {
    pub fn is_refreshing(&self, account: &Value) -> bool {
        self.inner.lock().unwrap().in_flight.contains(&id_of(account))
    }

    pub fn last_refresh_failed(&self, account: &Value) -> bool {
        self.inner.lock().unwrap().failed.contains(&id_of(account))
    }

    /// Its refresh died on the allow list, which no retry or wait can fix.
    pub fn needs_re_sign_in(&self, account: &Value) -> bool {
        self.inner.lock().unwrap().allowlist_blocked.contains(&id_of(account))
    }

    /// The card's line: None = nothing to report, show the plan. A refresh IN PROGRESS is not a problem; one
    /// that FAILED is worth naming; an allow-list block says the action ("Sign in again"), not the symptom.
    pub fn status_label(&self, account: &Value, now_ms: i64) -> Option<&'static str> {
        if !refreshable(account) {
            return None;
        }
        if self.is_refreshing(account) {
            return Some("Refreshing session\u{2026}");
        }
        if has_valid_access_token(account, now_ms) {
            return None;
        }
        if self.needs_re_sign_in(account) {
            return Some("Sign in again");
        }
        Some(if self.last_refresh_failed(account) { "Session expired" } else { "Refreshing session\u{2026}" })
    }

    /// Take one refresh from the hourly budget. The refusal is returned as a log line once (for backend.log),
    /// not once a poll.
    fn claim_budget(&self, id: &str, now_ms: i64) -> (bool, Option<String>) {
        let mut f = self.inner.lock().unwrap();
        let times = f.refresh_times.entry(id.to_string()).or_default();
        while times.front().is_some_and(|t| now_ms - t > REFRESH_BUDGET_WINDOW_MS) {
            times.pop_front();
        }
        if times.len() >= REFRESH_BUDGET_PER_HOUR {
            let n = times.len();
            let first = f.budget_reported.insert(id.to_string());
            return (
                false,
                first.then(|| {
                    format!(
                        "[SourSession] REFUSING a Microsoft session refresh for account {id}: {n} already in the last hour, the cap is {REFRESH_BUDGET_PER_HOUR}. Something is refreshing in a loop \u{2014} find it. This cap exists because that loop has twice had the account suspended by Minecraft services for excessive API traffic."
                    )
                }),
            );
        }
        times.push_back(now_ms);
        f.budget_reported.remove(id);
        (true, None)
    }

    /// Mark in flight BEFORE any work (so the reply built on the way out already says "Refreshing session…").
    /// False = nothing to do, or someone else is on it.
    pub fn begin(&self, account: &Value, now_ms: i64) -> bool {
        if !refreshable(account) || !is_stale(account, now_ms) {
            return false;
        }
        let id = id_of(account);
        !id.is_empty() && self.inner.lock().unwrap().in_flight.insert(id)
    }

    /// The refresh itself, after [`Sessions::begin`] said yes. `refresh` is
    /// the network call (normally [`refresh_minecraft_access`]); `log` gets the budget refusal line.
    /// Clears the in-flight flag before returning, whatever happened.
    pub fn run(&self, account: &Value, now_ms: i64, log: &dyn Fn(&str), refresh: &dyn Fn(&Value) -> Result<Value, AuthError>) -> Refresh {
        let id = id_of(account);
        let outcome = {
            let (allowed, line) = self.claim_budget(&id, now_ms);
            if let Some(line) = line {
                log(&line);
            }
            if !allowed {
                Refresh::Unchanged // over budget is not a failure: no flag, nothing on the wire
            } else {
                match refresh(account) {
                    Ok(mut fresh) => {
                        fresh["id"] = Value::from(id.clone());
                        let mut f = self.inner.lock().unwrap();
                        f.failed.remove(&id);
                        f.allowlist_blocked.remove(&id);
                        Refresh::Adopted(fresh)
                    }
                    Err(AuthError::Allowlist(m)) => {
                        let mut f = self.inner.lock().unwrap();
                        f.last_message.insert(id.clone(), m);
                        f.failed.insert(id.clone());
                        f.allowlist_blocked.insert(id.clone());
                        Refresh::AllowlistBlocked
                    }
                    Err(AuthError::Other(m)) => {
                        let mut f = self.inner.lock().unwrap();
                        f.failed.insert(id.clone());
                        f.last_message.insert(id.clone(), m);
                        Refresh::Failed
                    }
                }
            }
        };
        self.inner.lock().unwrap().in_flight.remove(&id);
        outcome
    }

    /// Begin + run on this thread. Unchanged when it was not stale or already in flight.
    pub fn refresh_now(&self, account: &Value, now_ms: i64, log: &dyn Fn(&str), refresh: &dyn Fn(&Value) -> Result<Value, AuthError>) -> Refresh {
        if !self.begin(account, now_ms) {
            return Refresh::Unchanged;
        }
        self.run(account, now_ms, log, refresh)
    }

    /// The profile-name check's gate: may this account's name be asked now? Records the ask. A rename keeps a
    /// valid token for up to a day, and the profile endpoint is the one an account was suspended over
    /// when polled - hence one ask per gap. Call [`Sessions::name_unreadable`] when it could not be read.
    pub fn may_check_name(&self, account: &Value, now_ms: i64, min_gap_ms: i64) -> bool {
        if !refreshable(account) || !has_valid_access_token(account, now_ms) {
            return false; // a dead token is the refresh path's job, and a refresh re-reads the name
        }
        let id = id_of(account);
        if id.is_empty() {
            return false;
        }
        let mut f = self.inner.lock().unwrap();
        if f.name_checked_at.get(&id).is_some_and(|last| now_ms - last < min_gap_ms) {
            return false;
        }
        f.name_checked_at.insert(id, now_ms);
        true
    }

    pub fn last_message(&self, account: &Value) -> String {
        self.inner.lock().unwrap().last_message.get(&id_of(account)).cloned().unwrap_or_default()
    }

    /// Could not ask (offline): let the next launch try rather than waiting out the gap.
    pub fn name_unreadable(&self, account: &Value) {
        self.inner.lock().unwrap().name_checked_at.remove(&id_of(account));
    }
}

impl Sessions {
    /// In flight for an ask: the caller already decided this account needs a refresh, so only the
    /// one-at-a-time rule applies here, not staleness.
    pub fn claim(&self, account: &Value) -> bool {
        let id = id_of(account);
        !id.is_empty() && self.inner.lock().unwrap().in_flight.insert(id)
    }

    /// Give a claim back without running (the refresh could not even start).
    pub fn release(&self, account: &Value) {
        self.inner.lock().unwrap().in_flight.remove(&id_of(account));
    }
}

/// Always on: main.rs sets `SOUR_RUST_SESSION=1` at start-up.
pub fn enabled() -> bool {
    std::env::var("SOUR_RUST_SESSION").map(|v| v == "1").unwrap_or(false)
}

/// The answer to a `session.refresh` ask: `{outcome: adopted|unchanged|failed|allowlist, account?,
/// message?}`. The tokens are never written to a log or a command line.
pub fn answer_refresh(sessions: &Sessions, chain: &Chain, ask: &Value, now_ms: i64, new_id: &str, log: &dyn Fn(&str)) -> Value {
    let account = &ask["account"];
    let cfg = MsaConfig {
        client_id: text(&ask["clientId"]),
        authority: text(&ask["authority"]),
        scopes: text(&ask["scopes"]),
        redirect_uri: String::new(),
    };
    if !sessions.claim(account) {
        return serde_json::json!({ "outcome": "unchanged" });
    }
    match sessions.run(account, now_ms, log, &|a| refresh_minecraft_access(chain, &cfg, a, new_id, now_ms)) {
        Refresh::Adopted(fresh) => serde_json::json!({ "outcome": "adopted", "account": fresh }),
        Refresh::Unchanged => serde_json::json!({ "outcome": "unchanged" }),
        Refresh::Failed => serde_json::json!({ "outcome": "failed", "message": sessions.last_message(account) }),
        Refresh::AllowlistBlocked => serde_json::json!({ "outcome": "allowlist", "message": sessions.last_message(account) }),
    }
}

/// [`answer_refresh`] against the real services, for the shell's ask loop.
pub fn handle_ask(app: &tauri::AppHandle, ask: &Value) -> Value {
    use tauri::Manager;
    let client = match crate::http::Client::new() {
        Ok(c) => c,
        Err(e) => return serde_json::json!({ "outcome": "failed", "message": e }),
    };
    let ends = crate::msauth::Endpoints::live();
    let chain = Chain { client: &client, ends: &ends, steps: None };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    let id = text(&ask["account"]["id"]);
    slog!("[session] refreshing account {id}");
    let answer = answer_refresh(&app.state::<Sessions>(), &chain, ask, now, &crate::profiles::new_uuid(), &|line| slog!("{line}"));
    slog!("[session] account {id}: {}", text(&answer["outcome"]));
    if answer["outcome"] == "adopted" {
        persist(app, &answer["account"]);
    }
    answer
}

/// The refreshed account goes to disk at once: a rotated refresh token that only lived in memory in a
/// process that then died is a signed-out player.
pub(crate) fn persist(app: &tauri::AppHandle, fresh: &Value) {
    use tauri::Manager;
    let stored = stored_account(fresh, &crate::dpapi::protect);
    match app.state::<crate::state::StateHub>().upsert_account(stored) {
        Ok(Some(_)) => {}
        Ok(None) => slog!("[session] account {} not saved: gone, or a newer token is stored", text(&fresh["id"])),
        Err(e) => slog!("[session] could not save account {}: {e}", text(&fresh["id"])),
    }
}

/// One account as state.json stores it: the keys in the order existing installs already use, tokens
/// DPAPI-protected.
pub fn stored_account(fresh: &Value, protect: &dyn Fn(&str) -> String) -> Value {
    serde_json::json!({
        "id": text(&fresh["id"]),
        "displayName": text(&fresh["displayName"]),
        "email": text(&fresh["email"]),
        "type": text(&fresh["type"]),
        "remembered": fresh["remembered"].as_bool().unwrap_or(false),
        "note": text(&fresh["note"]),
        "uuid": text(&fresh["uuid"]),
        "xuid": text(&fresh["xuid"]),
        "accessToken": protect(&text(&fresh["accessToken"])),
        "refreshToken": protect(&text(&fresh["refreshToken"])),
        "accessTokenExpiresAt": expires_at(fresh),
        "minecraftOwned": fresh["minecraftOwned"].as_bool().unwrap_or(false),
        "authFlow": text(&fresh["authFlow"]),
    })
}

/// Routed on the ACCOUNT's flow, never the settings - a refresh token is bound to
/// the client id and endpoint that issued it, and reading the configured one stranded accounts before.
pub fn refresh_minecraft_access(chain: &Chain, cfg: &MsaConfig, account: &Value, new_id: &str, now_ms: i64) -> Result<Value, AuthError> {
    if text(&account["type"]).eq_ignore_ascii_case("Local") {
        return Ok(account.clone());
    }
    let refresh_token = text(&account["refreshToken"]);
    if !blank(&refresh_token) {
        let legacy = text(&account["authFlow"]).eq_ignore_ascii_case("legacy");
        let pair = if legacy { chain.refresh_legacy(&refresh_token)? } else { chain.refresh_msa(cfg, &refresh_token)? };
        let mut fresh = chain.build_account(if legacy { LEGACY_CLIENT_ID } else { &cfg.client_id }, &pair, legacy, new_id, now_ms)?;
        fresh["id"] = account["id"].clone();
        fresh["remembered"] = Value::from(account["remembered"].as_bool().unwrap_or(false));
        fresh["note"] = Value::from(text(&account["note"]));
        if blank(&text(&fresh["email"])) {
            fresh["email"] = Value::from(text(&account["email"]));
        }
        return Ok(fresh);
    }
    if has_valid_access_token(account, now_ms) {
        return Ok(account.clone());
    }
    Err(AuthError::Other("This Microsoft account has no refresh token. Sign in again.".into()))
}

fn id_of(account: &Value) -> String {
    text(&account["id"])
}

fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn blank(s: &str) -> bool {
    s.chars().all(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::Client;
    use crate::msauth::tests::{happy_chain, Mock};
    use serde_json::json;
    use std::cell::RefCell;

    #[test]
    fn the_saved_account_has_javas_keys_in_javas_order_with_protected_tokens() {
        let fresh = json!({ "authFlow": "legacy", "id": "a1", "accessToken": "AT", "refreshToken": "RT",
            "accessTokenExpiresAt": 99, "displayName": "Sour", "minecraftOwned": true, "uuid": "u", "remembered": true });
        let stored = stored_account(&fresh, &|t| if t.is_empty() { String::new() } else { format!("dpapi:1:{t}") });
        let keys: Vec<&str> = stored.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(keys, ["id", "displayName", "email", "type", "remembered", "note", "uuid", "xuid", "accessToken",
            "refreshToken", "accessTokenExpiresAt", "minecraftOwned", "authFlow"]);
        assert_eq!((stored["accessToken"].as_str(), stored["refreshToken"].as_str()), (Some("dpapi:1:AT"), Some("dpapi:1:RT")));
        assert_eq!((stored["accessTokenExpiresAt"].as_i64(), stored["remembered"].as_bool(), stored["email"].as_str()), (Some(99), Some(true), Some("")));
    }

    const HOUR: i64 = 60 * 60_000;

    fn account(expires_at: i64) -> Value {
        json!({"id": "acc1", "type": "Microsoft", "accessToken": "old", "refreshToken": "R", "accessTokenExpiresAt": expires_at,
               "displayName": "Old", "remembered": true, "note": "kept", "email": "a@b.c", "authFlow": "msa"})
    }

    #[test]
    fn stale_means_inside_ten_minutes_and_valid_means_more_than_one() {
        let now = 1_000_000_000;
        assert!(!is_stale(&account(now + 11 * 60_000), now));
        assert!(is_stale(&account(now + 10 * 60_000), now));
        assert!(has_valid_access_token(&account(now + 61_000), now));
        assert!(!has_valid_access_token(&account(now + 60_000), now));
        let mut local = account(0);
        local["type"] = json!("local");
        assert!(!is_stale(&local, now) && !refreshable(&local));
        let mut no_token = account(now + HOUR);
        no_token["accessToken"] = json!(" ");
        assert!(is_stale(&no_token, now));
    }

    #[test]
    fn six_automatic_refreshes_an_hour_and_the_seventh_is_refused_once_quietly() {
        let s = Sessions::default();
        let logs = RefCell::new(Vec::<String>::new());
        let log = |l: &str| logs.borrow_mut().push(l.to_string());
        let calls = RefCell::new(0);
        let ok = |a: &Value| {
            *calls.borrow_mut() += 1;
            let mut f = a.clone();
            f["accessToken"] = json!("new");
            Ok(f)
        };
        let t0 = 10 * HOUR;
        for i in 0..6 {
            assert!(matches!(s.refresh_now(&account(0), t0 + i * 60_000, &log, &ok), Refresh::Adopted(_)), "refresh {i}");
        }
        assert_eq!(s.refresh_now(&account(0), t0 + 7 * 60_000, &log, &ok), Refresh::Unchanged);
        assert_eq!(s.refresh_now(&account(0), t0 + 8 * 60_000, &log, &ok), Refresh::Unchanged);
        assert_eq!(*calls.borrow(), 6, "nothing on the wire past the cap");
        assert_eq!(logs.borrow().len(), 1, "logged once, not once a poll");
        assert!(logs.borrow()[0].contains("6 already in the last hour, the cap is 6"));
        assert!(!s.last_refresh_failed(&account(0)), "over budget is not a failure");
        // The first one leaves the window an hour (and a bit) later.
        assert!(matches!(s.refresh_now(&account(0), t0 + HOUR + 1, &log, &ok), Refresh::Adopted(_)));
        // Another account has its own budget.
        let mut other = account(0);
        other["id"] = json!("acc2");
        assert!(matches!(s.refresh_now(&other, t0 + 9 * 60_000, &log, &ok), Refresh::Adopted(_)));
    }

    #[test]
    fn flags_follow_each_outcome_and_the_card_says_so() {
        let s = Sessions::default();
        let now = 5 * HOUR;
        let dead = account(0);
        let no_log = |_: &str| {};
        assert_eq!(s.status_label(&dead, now), Some("Refreshing session\u{2026}"), "not looked at yet");
        assert_eq!(s.refresh_now(&dead, now, &no_log, &|_| Err(AuthError::Other("offline".into()))), Refresh::Failed);
        assert_eq!(s.status_label(&dead, now), Some("Session expired"));
        assert_eq!(s.refresh_now(&dead, now, &no_log, &|_| Err(AuthError::Allowlist("403".into()))), Refresh::AllowlistBlocked);
        assert_eq!(s.status_label(&dead, now), Some("Sign in again"));
        let Refresh::Adopted(fresh) = s.refresh_now(&dead, now, &no_log, &|a| Ok(a.clone())) else { panic!() };
        assert_eq!(fresh["id"], "acc1");
        assert!(!s.needs_re_sign_in(&dead) && !s.last_refresh_failed(&dead));
        // In flight reads as refreshing; a second begin is refused until it ends.
        assert!(s.begin(&dead, now));
        assert_eq!(s.status_label(&dead, now), Some("Refreshing session\u{2026}"));
        assert!(!s.begin(&dead, now));
        assert_eq!(s.refresh_now(&dead, now, &no_log, &|_| panic!("must not run while in flight")), Refresh::Unchanged);
        s.run(&dead, now, &no_log, &|a| Ok(a.clone()));
        assert!(!s.is_refreshing(&dead));
        assert_eq!(s.status_label(&account(now + HOUR), now), None, "a good token shows the plan");
        assert_eq!(s.refresh_now(&account(now + HOUR), now, &no_log, &|_| panic!("not stale")), Refresh::Unchanged);
    }

    #[test]
    fn a_name_is_asked_once_per_gap_and_again_after_an_unreadable_ask() {
        let s = Sessions::default();
        let now = 3 * HOUR;
        let a = account(now + HOUR);
        assert!(s.may_check_name(&a, now, NAME_CHECK_LAUNCH_GAP_MS));
        assert!(!s.may_check_name(&a, now + 29_000, NAME_CHECK_LAUNCH_GAP_MS));
        assert!(s.may_check_name(&a, now + 30_000, NAME_CHECK_LAUNCH_GAP_MS));
        s.name_unreadable(&a);
        assert!(s.may_check_name(&a, now + 30_001, NAME_CHECK_LAUNCH_GAP_MS));
        assert!(!s.may_check_name(&account(0), now, 0), "a dead token is the refresh path's job");
    }

    #[test]
    fn the_ask_answers_adopted_failed_and_allowlist_with_the_message_java_throws() {
        let mut script = happy_chain();
        script.push(("/msa/oauth2/v2.0/token", vec![(200, r#"{"access_token":"MS","refresh_token":"R3","expires_in":3600}"#.into()), (400, r#"{"error":"invalid_grant","refresh_token":"SECRET"}"#.into())]));
        script[2] = ("/mclogin", vec![(200, r#"{"access_token":"MCTOK"}"#.into()), (403, "{}".into())]);
        let mock = Mock::start(script);
        let ends = mock.ends();
        let client = Client::new().unwrap();
        let chain = Chain { client: &client, ends: &ends, steps: None };
        let s = Sessions::default();
        let ask = json!({ "cmd": "session.refresh", "account": account(0), "clientId": "cid", "authority": format!("{}/msa", mock.base), "scopes": "" });
        let a = answer_refresh(&s, &chain, &ask, HOUR, "new", &|_| {});
        assert_eq!((a["outcome"].as_str(), a["account"]["id"].as_str(), a["account"]["accessToken"].as_str()), (Some("adopted"), Some("acc1"), Some("MCTOK")));
        let a = answer_refresh(&s, &chain, &ask, HOUR, "new", &|_| {});
        assert_eq!(a["outcome"], "failed");
        assert_eq!(a["message"], "token refresh failed with HTTP 400
{\"error\":\"invalid_grant\",\"refresh_token\":\"***\"}");
        // Third: the token endpoint's last answer repeats (400) - so script a fresh mock for the 403.
        let mut script = happy_chain();
        script.push(("/msa/oauth2/v2.0/token", vec![(200, r#"{"access_token":"MS","refresh_token":"R3"}"#.into())]));
        script[2] = ("/mclogin", vec![(403, r#"{"errorMessage":"no"}"#.into())]);
        let mock = Mock::start(script);
        let ends = mock.ends();
        let chain = Chain { client: &client, ends: &ends, steps: None };
        let ask = json!({ "account": account(0), "clientId": "cid", "authority": format!("{}/msa", mock.base) });
        let a = answer_refresh(&s, &chain, &ask, HOUR, "new", &|_| {});
        assert_eq!(a["outcome"], "allowlist");
        assert!(a["message"].as_str().unwrap().starts_with("ALLOWLIST 403 at login_with_xbox."));
        assert!(s.needs_re_sign_in(&account(0)) && !s.is_refreshing(&account(0)));
    }

    #[test]
    fn a_refresh_routes_on_the_accounts_own_flow_and_keeps_its_id_note_and_email() {
        let mut script = happy_chain();
        script.push(("/live/token", vec![(200, r#"{"access_token":"LIVE","refresh_token":"R2","expires_in":3600}"#.into())]));
        script.push(("/msa/oauth2/v2.0/token", vec![(200, r#"{"access_token":"MS","refresh_token":"R3","expires_in":3600}"#.into())]));
        let mock = Mock::start(script);
        let ends = mock.ends();
        let client = Client::new().unwrap();
        let chain = Chain { client: &client, ends: &ends, steps: None };
        let cfg = MsaConfig { client_id: "configured".into(), authority: format!("{}/msa", mock.base), ..Default::default() };
        let mut legacy = account(0);
        legacy["authFlow"] = json!("LEGACY");
        let fresh = refresh_minecraft_access(&chain, &cfg, &legacy, "ignored-new-id", 0).unwrap();
        assert_eq!(mock.seen("/live/token").len(), 1);
        assert!(mock.seen("/msa/oauth2/v2.0/token").is_empty(), "never the configured endpoint for a legacy token");
        assert_eq!((fresh["id"].as_str(), fresh["note"].as_str(), fresh["email"].as_str(), fresh["refreshToken"].as_str(), fresh["authFlow"].as_str()), (Some("acc1"), Some("kept"), Some("a@b.c"), Some("R2"), Some("legacy")));
        let fresh = refresh_minecraft_access(&chain, &cfg, &account(0), "x", 0).unwrap();
        assert_eq!((fresh["refreshToken"].as_str(), fresh["authFlow"].as_str(), fresh["displayName"].as_str()), (Some("R3"), Some("msa"), Some("Tester")));
        let mut no_refresh = account(10 * HOUR);
        no_refresh["refreshToken"] = json!("");
        assert_eq!(refresh_minecraft_access(&chain, &cfg, &no_refresh, "x", 0).unwrap(), no_refresh, "a valid token with no refresh is kept");
        assert_eq!(refresh_minecraft_access(&chain, &cfg, &no_refresh, "x", 10 * HOUR).unwrap_err().message(), "This Microsoft account has no refresh token. Sign in again.");
    }
}
