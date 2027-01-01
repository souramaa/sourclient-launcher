//! What the backend says about each signed-in account: the account info cache (`GET /me`: developer flag, plan
//! tier, lifetime), the "attempted" set the rail reads, the role standing from `/entitlements`, the
//! DPAPI-encrypted verified plan that is trusted for 24 hours while the backend cannot be reached, the remembered
//! Gold, the background tier sweep and the 20-second identity refresh.
//!
//! [`facts_answer`] is the per-account summary the pages read.

use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

pub fn enabled() -> bool {
    std::env::var("SOUR_RUST_ME").as_deref() == Ok("1")
}

/// The launcher's version line: tauri.conf.json's, embedded by build.rs.
pub const VERSION: &str = env!("SOUR_LAUNCHER_VERSION");

/// How long a verified plan is trusted while the backend cannot be reached: 24 hours.
const OFFLINE_PLAN_TRUST_MS: i64 = 24 * 60 * 60 * 1000;

#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    pub uuid: String,
    pub name: String,
    pub developer: bool,
    pub plan_tier: String,
    pub premium: bool,
    pub lifetime: bool,
}

impl Info {
    /// Nothing to sell to a plan, a lifetime, or staff.
    pub fn can_upgrade(&self) -> bool {
        !self.premium && !self.lifetime && !self.developer
    }
}

/// Gold, or a legacy plus / lifetime plan.
pub fn is_gold_tier(tier: &str) -> bool {
    let t = tier.trim();
    t.eq_ignore_ascii_case("gold") || t.eq_ignore_ascii_case("plus") || t.eq_ignore_ascii_case("lifetime")
}

#[derive(Default)]
pub struct MeCache {
    info: Mutex<HashMap<String, Info>>,
    attempted: Mutex<HashSet<String>>,
    /// uuid -> "developer" / "beta" / "" (the last `/entitlements` answer).
    standing: Mutex<HashMap<String, String>>,
    /// uuid -> owned catalogue ids (the last `/entitlements` answer).
    owned: Mutex<HashMap<String, Vec<String>>>,
    /// The last plan per uuid, kept while a check is in flight.
    last_premium: Mutex<HashMap<String, bool>>,
    sweeping: AtomicBool,
}

impl MeCache {
    pub fn cached(&self, uuid: &str) -> Option<Info> {
        let key = crate::bsession::normalize_uuid(uuid)?;
        self.info.lock().unwrap().get(&key).cloned()
    }

    pub fn resolved(&self, uuid: &str) -> bool {
        crate::bsession::normalize_uuid(uuid).is_some_and(|k| self.attempted.lock().unwrap().contains(&k))
    }

    /// The entitlements answer, else the owner's /me developer flag.
    pub fn role_standing(&self, uuid: &str) -> String {
        let key = crate::bsession::normalize_uuid(uuid);
        let standing = key.as_ref().and_then(|k| self.standing.lock().unwrap().get(k).cloned());
        if let Some(s) = standing.as_ref().filter(|s| !s.is_empty()) {
            return s.clone();
        }
        if self.cached(uuid).is_some_and(|i| i.developer) {
            return "developer".into();
        }
        standing.unwrap_or_default()
    }

    pub fn owned(&self, uuid: &str) -> Option<Vec<String>> {
        let key = crate::bsession::normalize_uuid(uuid)?;
        self.owned.lock().unwrap().get(&key).cloned()
    }

    fn put(&self, info: Info) {
        self.info.lock().unwrap().insert(info.uuid.clone(), info);
    }
}

/// Role standing and owned items, from a 200 `/entitlements/<uuid>` body. A torn body keeps the last
/// answer (it must not strip a role colourway).
pub fn remember_entitlements(app: &AppHandle, uuid: &str, body: &str) {
    let Some(key) = crate::bsession::normalize_uuid(uuid) else { return };
    let Ok(summary) = crate::jjson::parse(body) else { return };
    if !summary.is_map() {
        return;
    }
    let flag = |k: &str| summary.get(k).and_then(|v| v.bool()).unwrap_or(false);
    let standing = if flag("developer") { "developer" } else if flag("betaTester") { "beta" } else { "" };
    let cache = app.state::<MeCache>();
    cache.standing.lock().unwrap().insert(key.clone(), standing.to_string());
    let owned: Vec<String> = match summary.get("owned") {
        Some(crate::jjson::J::List(items)) => items.iter().filter_map(|i| i.str().map(String::from)).collect(),
        _ => Vec::new(),
    };
    cache.owned.lock().unwrap().insert(key.clone(), owned);
    let versions: Vec<String> = match summary.get("betaVersions") {
        Some(crate::jjson::J::List(items)) => items.iter().filter_map(|i| i.str().map(String::from)).collect(),
        _ => Vec::new(),
    };
    if remember_beta(&key, flag("betaAll"), versions) {
        crate::profiles::push_versions(app);
    }
}

/// uuid (normalized) -> (`betaAll`, `betaVersions`) from the last `/entitlements` answer: which unreleased game
/// versions this account may pick (the backend decides).
/// A plain static so the profile picker, which only has the state, can read it.
static BETA: std::sync::OnceLock<Mutex<HashMap<String, (bool, Vec<String>)>>> = std::sync::OnceLock::new();

/// True when the answer differs from the last one for this account (the picker then needs redrawing).
fn remember_beta(uuid_key: &str, all: bool, versions: Vec<String>) -> bool {
    let entry = (all, versions);
    let old = BETA.get_or_init(Default::default).lock().unwrap().insert(uuid_key.to_string(), entry.clone());
    old.unwrap_or((false, Vec::new())) != entry
}

/// Whether this session has had an `/entitlements` answer for `uuid` yet (so a "no" from [`beta_allows`] is real).
pub fn beta_known(uuid: &str) -> bool {
    crate::bsession::normalize_uuid(uuid).is_some_and(|k| BETA.get().is_some_and(|m| m.lock().unwrap().contains_key(&k)))
}

/// Whether the backend let `uuid` into beta `version`. False until this session's first `/entitlements` answer.
pub fn beta_allows(uuid: &str, version: &str) -> bool {
    let Some(key) = crate::bsession::normalize_uuid(uuid) else { return false };
    BETA.get().and_then(|m| m.lock().unwrap().get(&key).map(|(all, v)| *all || v.iter().any(|x| x == version))).unwrap_or(false)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn data_dir(app: &AppHandle) -> String {
    app.state::<crate::state::StateHub>().get(&["settings", "dataDirectory"]).and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
}

fn log(app: &AppHandle, line: String) {
    crate::bsession::backend_log(&data_dir(app), &[line]);
}

/// A session for this account, `GET /me`, the verified plan saved; the offline plan when
/// the backend cannot be reached at all. Blocking (the handshake and two calls) - never on the UI thread.
/// None = no backend, a name the backend refuses, or no answer.
pub fn fetch(app: &AppHandle, account: &Value) -> Option<Info> {
    let base = crate::cloak::base_url(app);
    if base.is_empty() {
        return None;
    }
    let uuid = crate::bsession::normalize_uuid(account["uuid"].as_str().unwrap_or(""))?;
    let name = account["displayName"].as_str()?;
    if !crate::bsession::valid_name(name) {
        return None;
    }
    let short = &uuid[..8];
    let result = (|| {
        let t0 = std::time::Instant::now();
        let mut token = crate::bsession::bearer_for(app, account, false).map(|(_, t)| t);
        crate::timing::took(&format!("account {short}: backend session {}", if token.is_some() { "ready" } else { "none" }), t0);
        let t0 = std::time::Instant::now();
        let fresh = match token.clone().map(|t| me(app, &base, &t, &uuid)) {
            // A 401: the token is no good (a kept one from before a restart can be). Drop it - memory and disk -
            // and ask once more with a new handshake, so every other caller gets a working one from here on.
            Some(Err(true)) => {
                token = crate::bsession::bearer_for(app, account, true).map(|(_, t)| t);
                token.clone().and_then(|t| me(app, &base, &t, &uuid).ok())
            }
            Some(r) => r.ok(),
            None => None,
        };
        crate::timing::took(&format!("account {short}: /me {}", if fresh.is_some() { "answered" } else { "no answer" }), t0);
        match fresh {
            Some(info) => {
                save_verified(app, &info);
                if let Some(t) = &token {
                    let t0 = std::time::Instant::now();
                    entitlements_once(app, &base, t, &uuid);
                    crate::timing::took(&format!("account {short}: /entitlements"), t0);
                }
                Some(info)
            }
            None => offline(app, &base, &uuid),
        }
    })();
    app.state::<MeCache>().attempted.lock().unwrap().insert(uuid);
    result
}

/// The `/entitlements` answer (beta versions, owned items) once per account per session, from the launcher's own
/// `/me` round instead of only at game launch. Without it the profile picker hid a beta version from a player
/// the backend had let in until they had launched some other game first. Later changes still arrive with
/// the next game launch's sync (`ingame::launch_sync`).
fn entitlements_once(app: &AppHandle, base: &str, token: &str, uuid: &str) {
    let known = crate::bsession::normalize_uuid(uuid).is_some_and(|k| BETA.get().is_some_and(|m| m.lock().unwrap().contains_key(&k)));
    if known {
        return;
    }
    let Ok(client) = crate::http::Client::new() else { return };
    match client.exchange("GET", &format!("{base}/entitlements/{uuid}"), Some(&format!("Authorization: Bearer {token}")), None) {
        Ok((200, body)) => remember_entitlements(app, uuid, &body),
        Ok((status, _)) => crate::bsession::backend_log(&data_dir(app), &[format!("entitlements at start -> {status}")]),
        Err(e) => crate::bsession::backend_log(&data_dir(app), &[format!("entitlements at start failed: {e}")]),
    }
}

/// Err(true) = the backend answered 401 (the token is bad); Err(false) = any other failure.
fn me(app: &AppHandle, base: &str, token: &str, uuid: &str) -> Result<Info, bool> {
    let client = crate::http::Client::new().map_err(|_| false)?;
    let get = |url: &str, header: &str| client.exchange("GET", url, Some(header), None);
    let reply = crate::backend::me(&get, base, token);
    if let Some(lines) = reply["log"].as_array() {
        crate::bsession::backend_log(&data_dir(app), &lines.iter().filter_map(|l| l.as_str().map(String::from)).collect::<Vec<_>>());
    }
    if reply["outcome"] != "ok" {
        return Err(reply["status"].as_u64() == Some(401));
    }
    let tier = reply["tier"].as_str().unwrap_or("").to_string();
    let info = Info {
        uuid: uuid.to_string(),
        name: reply["name"].as_str().unwrap_or("").to_string(),
        developer: reply["developer"].as_bool().unwrap_or(false),
        premium: is_gold_tier(&tier),
        plan_tier: tier,
        lifetime: reply["lifetime"].as_bool().unwrap_or(false),
    };
    app.state::<MeCache>().put(info.clone());
    Ok(info)
}

fn verified_file(data_dir: &str, uuid: &str) -> std::path::PathBuf {
    std::path::Path::new(data_dir).join("cache").join(format!("account-{uuid}.dat"))
}

/// Written only when DPAPI really encrypted it (a plain file anyone could edit is never
/// written, and never trusted).
fn save_verified(app: &AppHandle, info: &Info) {
    let line = verified_line(info, now_ms());
    let stored = crate::dpapi::protect(&line);
    if stored == line {
        return;
    }
    let file = verified_file(&data_dir(app), &info.uuid);
    let written = file.parent().map(std::fs::create_dir_all).unwrap_or(Ok(())).and_then(|()| std::fs::write(&file, stored));
    if let Err(e) = written {
        log(app, format!("could not keep the verified plan for offline use: {e}"));
    }
}

fn verified_line(info: &Info, at: i64) -> String {
    [
        info.uuid.clone(),
        info.premium.to_string(),
        info.lifetime.to_string(),
        info.plan_tier.replace('|', " "),
        info.name.replace('|', " "),
        at.to_string(),
    ]
    .join("|")
}

/// Only when the backend cannot be REACHED, and the plan was verified under 24 h ago. Never the
/// developer flag - staff tools stay online-only.
fn offline(app: &AppHandle, base: &str, uuid: &str) -> Option<Info> {
    let client = crate::http::Client::new().ok()?;
    let head = |url: &str| client.exchange("HEAD", url, None, None).map(|(s, _)| s);
    if !crate::backend::unreachable(&head, base) {
        return None;
    }
    let stored = std::fs::read_to_string(verified_file(&data_dir(app), uuid)).ok()?;
    let stored = crate::jjson::java_trim(&stored).to_string();
    let line = crate::dpapi::reveal(&stored);
    let (info, age) = read_verified(&line, &stored, uuid, now_ms())?;
    app.state::<MeCache>().put(info.clone());
    log(app, format!("/me unreachable: using the plan verified {} min ago (tier={})", age / 60_000,
        if info.plan_tier.trim().is_empty() { "free" } else { info.plan_tier.as_str() }));
    Some(info)
}

fn read_verified(line: &str, stored: &str, uuid: &str, now: i64) -> Option<(Info, i64)> {
    if line.is_empty() || line == stored {
        return None; // not a DPAPI blob from this user on this machine
    }
    let f: Vec<&str> = line.split('|').collect();
    if f.len() != 6 || f[0] != uuid {
        return None;
    }
    let age = now - f[5].parse::<i64>().ok()?;
    if !(-5 * 60_000..=OFFLINE_PLAN_TRUST_MS).contains(&age) {
        return None;
    }
    let info = Info {
        uuid: uuid.to_string(),
        name: f[4].to_string(),
        developer: false,
        plan_tier: f[3].to_string(),
        premium: f[1].eq_ignore_ascii_case("true"),
        lifetime: f[2].eq_ignore_ascii_case("true"),
    };
    Some((info, age))
}

/// The active account's plan; the last answer stands while none is cached.
pub fn gold(app: &AppHandle) -> bool {
    let hub = app.state::<crate::state::StateHub>();
    let accounts = hub.get(&["accounts"]).unwrap_or(Value::Null);
    let active_id = hub.get(&["activeAccountId"]).and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
    let Some(active) = crate::accounts::active_account(&accounts, &active_id) else { return false };
    let uuid = active["uuid"].as_str().unwrap_or("");
    if uuid.is_empty() || active["type"].as_str().is_some_and(|t| t.eq_ignore_ascii_case("Local")) {
        return false;
    }
    let cache = app.state::<MeCache>();
    match cache.cached(uuid) {
        Some(info) => {
            cache.last_premium.lock().unwrap().insert(uuid.to_string(), info.premium);
            info.premium
        }
        None => cache.last_premium.lock().unwrap().get(uuid).copied().unwrap_or(false),
    }
}

/// Gold for the theme: cache-only, no memory - an unanswered account is not Gold.
pub fn theme_gold(app: &AppHandle) -> bool {
    let hub = app.state::<crate::state::StateHub>();
    let accounts = hub.get(&["accounts"]).unwrap_or(Value::Null);
    let active_id = hub.get(&["activeAccountId"]).and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
    let Some(active) = crate::accounts::active_account(&accounts, &active_id) else { return false };
    let uuid = active["uuid"].as_str().unwrap_or("");
    if crate::jjson::java_blank(uuid) || active["type"].as_str().is_some_and(|t| t.eq_ignore_ascii_case("Local")) {
        return false;
    }
    app.state::<MeCache>().cached(uuid).is_some_and(|i| i.premium)
}

/// The account facts: `{ok, facts: {id: {known, developer?, premium?, canUpgrade?, resolved, standing,
/// session}}, gold, version}`. Starts the tier sweep.
pub fn facts_answer(app: &AppHandle) -> Value {
    let hub = app.state::<crate::state::StateHub>();
    let accounts = hub.get(&["accounts"]).and_then(|v| v.as_array().cloned()).unwrap_or_default();
    let cache = app.state::<MeCache>();
    let sessions = app.state::<crate::session::Sessions>();
    let now = now_ms();
    let mut facts = Map::new();
    for account in &accounts {
        let Some(id) = account["id"].as_str() else { continue };
        let uuid = account["uuid"].as_str().unwrap_or("");
        let info = cache.cached(uuid);
        let mut f = Map::new();
        f.insert("known".into(), json!(info.is_some()));
        if let Some(i) = &info {
            f.insert("developer".into(), json!(i.developer));
            f.insert("premium".into(), json!(i.premium));
            f.insert("canUpgrade".into(), json!(i.can_upgrade()));
        }
        // Only a real answer counts: "asked, no reply" used to read as Free until the next refresh.
        f.insert("resolved".into(), json!(info.is_some()));
        f.insert("standing".into(), json!(cache.role_standing(uuid)));
        f.insert("session".into(), sessions.status_label(account, now).map(Value::from).unwrap_or(Value::Null));
        facts.insert(id.to_string(), Value::Object(f));
    }
    sweep(app);
    json!({ "ok": true, "facts": facts, "gold": gold(app), "version": VERSION })
}

/// The facts.
pub async fn facts(app: &AppHandle) -> Value {
    facts_answer(app)
}

/// Every account never asked about, once, then the roster again.
fn sweep(app: &AppHandle) {
    let cache = app.state::<MeCache>();
    let accounts = app.state::<crate::state::StateHub>().get(&["accounts"]).and_then(|v| v.as_array().cloned()).unwrap_or_default();
    let pending: Vec<Value> = accounts
        .into_iter()
        .filter(|a| a["uuid"].as_str().is_some_and(|u| !u.trim().is_empty()))
        .filter(|a| {
            let uuid = a["uuid"].as_str().unwrap_or("");
            cache.cached(uuid).is_none() && !cache.resolved(uuid)
        })
        .collect();
    if pending.is_empty() || cache.sweeping.swap(true, Ordering::SeqCst) {
        return;
    }
    // The ACTIVE account first, and the page told after EACH account rather than after all of them. With four
    // accounts signed in, roster order with one push at the very end kept Gold hidden ~4-5 s
    // after start, most of it spent on accounts nobody was looking at. Still one at a time: several handshakes at
    // once is what drew Mojang's 429.
    let mut pending = pending;
    let active_id = app.state::<crate::state::StateHub>().get(&["activeAccountId"]).and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
    pending.sort_by_key(|a| a["id"].as_str() != Some(active_id.as_str()));
    crate::timing::line(&format!("account check started ({} account(s))", pending.len()));
    let app = app.clone();
    std::thread::Builder::new()
        .name("Sour-AccountTiers".into())
        .spawn(move || {
            let mut again = None;
            for account in &pending {
                if fetch(&app, account).is_some() {
                    push_roster(&app);
                } else if account["id"].as_str() == Some(active_id.as_str()) {
                    again = Some(account);
                }
            }
            app.state::<MeCache>().sweeping.store(false, Ordering::SeqCst);
            // The account on screen is asked again as soon as it can work, instead of at the 20 s refresh: when its
            // expired Minecraft token has been renewed, or once a failed handshake may run again.
            for _ in 0..again.map_or(0, |_| 2) {
                if app.state::<crate::session::Sessions>().is_refreshing(again.unwrap()) {
                    let t0 = std::time::Instant::now();
                    while t0.elapsed().as_secs() < 20 && !stored(&app, &active_id).is_some_and(|a| crate::session::has_valid_access_token(&a, now_ms())) {
                        std::thread::sleep(std::time::Duration::from_millis(200));
                    }
                } else {
                    std::thread::sleep(std::time::Duration::from_millis(crate::handshake::QUIET_BASE_MS as u64 + 500));
                }
                // read again: the account in `pending` still has the old token
                let Some(account) = stored(&app, &active_id) else { break };
                if app.state::<MeCache>().cached(account["uuid"].as_str().unwrap_or("")).is_some() {
                    break;
                }
                if fetch(&app, &account).is_some() {
                    push_roster(&app);
                    break;
                }
            }
        })
        .ok();
}

/// The account with this id as it is saved now.
fn stored(app: &AppHandle, id: &str) -> Option<Value> {
    app.state::<crate::state::StateHub>().get(&["accounts"])?.as_array()?.iter().find(|a| a["id"].as_str() == Some(id)).cloned()
}

fn push_roster(app: &AppHandle) {
    let app2 = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut payload = crate::accounts::roster(&app2).await;
        payload["type"] = json!("accounts");
        app2.state::<crate::PushQueue>().push(&app2, payload);
    });
}

/// Every 20 s, the active account's `/me`; a changed answer drops the standing cache and pushes
/// `identityRefreshed`. Skipped while a game runs (otherwise 180 calls an hour mid-game).
pub fn start_identity_refresh(app: &AppHandle) {
    if !enabled() {
        return;
    }
    let app = app.clone();
    std::thread::Builder::new()
        .name("sour-identity-refresh".into())
        .spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(20));
            if crate::play::enabled() && crate::play::game_alive() {
                continue;
            }
            identity_tick(&app);
        })
        .ok();
}

fn identity_tick(app: &AppHandle) {
    if crate::cloak::base_url(app).is_empty() {
        return;
    }
    let hub = app.state::<crate::state::StateHub>();
    let accounts = hub.get(&["accounts"]).unwrap_or(Value::Null);
    let active_id = hub.get(&["activeAccountId"]).and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
    let Some(active) = crate::accounts::active_account(&accounts, &active_id).cloned() else { return };
    let uuid = active["uuid"].as_str().unwrap_or("").to_string();
    if uuid.is_empty() {
        return;
    }
    let before = app.state::<MeCache>().cached(&uuid);
    let Some(after) = fetch(app, &active) else { return };
    if before.as_ref() == Some(&after) {
        return;
    }
    let was = before.as_ref().map(|b| b.plan_tier.clone()).unwrap_or_else(|| "?".into());
    slog!(
        "[SourWeb] account standing changed: tier {was} -> {}, developer {} -> {} \u{2014} pushing a refresh to the page (no restart needed)",
        after.plan_tier,
        before.as_ref().is_some_and(|b| b.developer),
        after.developer
    );
    crate::standing::forget(app);
    let payload = json!({ "type": "identityRefreshed", "tier": after.plan_tier,
                          "previousTier": before.map(|b| b.plan_tier).unwrap_or_default() });
    app.state::<crate::PushQueue>().push(app, payload);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gold_tiers_and_upgrades_read_as_java() {
        assert!(is_gold_tier(" Gold ") && is_gold_tier("plus") && is_gold_tier("LIFETIME") && !is_gold_tier("free") && !is_gold_tier(""));
        let i = |premium, lifetime, developer| Info { uuid: "u".into(), name: "n".into(), developer, plan_tier: String::new(), premium, lifetime };
        assert!(i(false, false, false).can_upgrade());
        assert!(!i(true, false, false).can_upgrade() && !i(false, true, false).can_upgrade() && !i(false, false, true).can_upgrade());
    }

    #[test]
    fn the_verified_plan_round_trips_and_is_refused_when_old_foreign_or_plain() {
        let info = Info { uuid: "a".repeat(32), name: "Some|One".into(), developer: true, plan_tier: "gold".into(), premium: true, lifetime: false };
        let line = verified_line(&info, 1_000_000);
        assert_eq!(line, format!("{}|true|false|gold|Some One|1000000", "a".repeat(32)));
        let (read, age) = read_verified(&line, "dpapi:1:xx", &"a".repeat(32), 1_000_000 + 60_000).unwrap();
        assert_eq!((read.premium, read.developer, read.name.as_str(), age), (true, false, "Some One", 60_000));
        assert!(read_verified(&line, &line, &"a".repeat(32), 1_000_000).is_none(), "a plain file is never trusted");
        assert!(read_verified(&line, "x", &"b".repeat(32), 1_000_000).is_none());
        assert!(read_verified(&line, "x", &"a".repeat(32), 1_000_000 + OFFLINE_PLAN_TRUST_MS + 1).is_none());
        assert!(read_verified(&line, "x", &"a".repeat(32), 1_000_000 - 6 * 60_000).is_none());
    }

    #[test]
    fn role_standing_falls_back_to_the_developer_flag() {
        let cache = MeCache::default();
        let u = "0123456789abcdef0123456789abcdef";
        assert_eq!(cache.role_standing(u), "");
        cache.put(Info { uuid: u.into(), name: "n".into(), developer: true, plan_tier: String::new(), premium: false, lifetime: false });
        assert_eq!(cache.role_standing(u), "developer");
        cache.standing.lock().unwrap().insert(u.into(), "beta".into());
        assert_eq!(cache.role_standing(u), "beta");
        cache.standing.lock().unwrap().insert(u.into(), "".into());
        assert_eq!(cache.role_standing(&u.to_uppercase()), "developer");
    }
}

#[cfg(test)]
mod beta_tests {
    use super::*;

    #[test]
    fn beta_access_is_per_account_and_all_covers_every_version() {
        let (a, b) = ("0f1e2d3c4b5a69788796a5b4c3d2e1f0", "11111111222233334444555555555555");
        assert!(!beta_allows(a, "26.3"));
        assert!(remember_beta(a, false, vec!["26.3".into()]));
        assert!(!remember_beta(a, false, vec!["26.3".into()]), "same answer twice is not a change");
        assert!(beta_allows("0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0", "26.3") && !beta_allows(a, "27.1"));
        assert!(!beta_allows(b, "26.3"));
        remember_beta(b, true, vec![]);
        assert!(beta_allows(b, "26.3"));
    }
}
