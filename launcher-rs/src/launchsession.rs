//! The launch's session step (the Play button's `session` job): renew a dead Microsoft token, pick up a renamed
//! account, and ask the backend for a ban, with fail-OPEN rules.
//!
//! - The refresh goes through session.rs's budget and in-flight flag.
//! - An allow-list refusal stamps `microsoftAllowlistBlockedAt`, so the sign-in that follows skips our registration.
//! - A failed refresh refuses the launch, except on a dev build with "unverified launch" on.
//! - The ban check forgets the last answer FIRST (bsession.rs `fresh`), so a ban that cannot be re-confirmed is
//!   never enforced - an offline player is not locked out of a game they own.

use crate::msauth::{Chain, MsaConfig};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// The stored account with its tokens readable.
fn revealed(stored: &Value) -> Value {
    let mut account = stored.clone();
    for key in ["accessToken", "refreshToken"] {
        account[key] = json!(crate::dpapi::reveal(&text(&stored[key])));
    }
    account
}

fn settings(app: &AppHandle) -> Value {
    app.state::<crate::state::StateHub>().get(&["settings"]).unwrap_or(Value::Null)
}

fn data_dir(app: &AppHandle) -> String {
    text(&settings(app)["dataDirectory"])
}

/// The session step for the active account. Err = the launch stops with this message.
pub fn run(app: &AppHandle, line: &dyn Fn(&str)) -> Result<(), String> {
    let hub = app.state::<crate::state::StateHub>();
    let accounts = hub.get(&["accounts"]).unwrap_or(Value::Null);
    let active = hub.get(&["activeAccountId"]).map(|v| text(&v)).unwrap_or_default();
    let Some(stored) = crate::accounts::active_account(&accounts, &active).cloned() else {
        return Err("Sign in with a Microsoft account before launching.".into());
    };
    let mut account = revealed(&stored);
    let now = now_ms();
    if unreadable(&stored, &account) {
        // On a Mac the Keychain can refuse the key (ad-hoc signed app): both tokens open as "", and the game would
        // start with an empty session - "your session is invalid, restart your game", which no restart fixes.
        return Err("Your saved sign-in could not be unlocked on this computer. Remove the account and sign in again.".into());
    }

    if !crate::session::has_valid_access_token(&account, now) && !text(&account["refreshToken"]).trim().is_empty() {
        line("Refreshing Microsoft session\u{2026}");
        match refresh(app, &account, now) {
            Refreshed::Fresh(fresh) => account = fresh,
            Refreshed::Unchanged => {}
            Refreshed::Allowlist => {
                let app2 = app.clone();
                let _ = tauri::async_runtime::block_on(crate::actions::set(&app2, &["settings", "microsoftAllowlistBlockedAt"], json!(now_ms())));
                return Err("Microsoft has not approved this build's sign-in, so your session could not be renewed. Remove the account and sign in again.".into());
            }
            Refreshed::Failed => {
                if !dev_launch_active(app) {
                    return Err("Your Microsoft session has expired and could not be renewed. Sign in again.".into());
                }
                line("Unverified launch (dev): Microsoft session could not be renewed \u{2014} singleplayer and LAN only, online servers will refuse this session.");
            }
        }
    }

    sync_profile_name(app, &mut account);

    line("Checking your standing\u{2026}");
    if let Some((reason, until)) = ban_check(app, &account) {
        let mut message = match until {
            None => "This account is permanently banned from SourClient.".to_string(),
            Some(at) => format!("This account is banned from SourClient until {}.", local_time(at)),
        };
        if !reason.trim().is_empty() {
            message.push_str(&format!("\n\nReason: {reason}"));
        }
        return Err(message);
    }
    // A launch is worth a round trip: the standing dialog after this screen reads today's answer.
    crate::standing::forget(app);
    Ok(())
}

/// Both tokens were stored but neither opened (a lost or refused key): nothing to launch or refresh with.
fn unreadable(stored: &Value, revealed: &Value) -> bool {
    let had = |k: &str| !text(&stored[k]).trim().is_empty();
    let has = |k: &str| !text(&revealed[k]).trim().is_empty();
    had("accessToken") && !has("accessToken") && (!had("refreshToken") || !has("refreshToken"))
}

#[cfg(test)]
mod unreadable_tests {
    use super::*;

    #[test]
    fn a_sealed_token_that_opens_empty_refuses_the_launch() {
        let stored = json!({"accessToken": "sclk:1:k:AAAA", "refreshToken": "sclk:1:k:BBBB"});
        assert!(unreadable(&stored, &json!({"accessToken": "", "refreshToken": ""})));
        // a readable refresh token is enough: the launch renews the session
        assert!(!unreadable(&stored, &json!({"accessToken": "", "refreshToken": "r"})));
        assert!(!unreadable(&stored, &json!({"accessToken": "a", "refreshToken": ""})));
        // never signed in (nothing stored) is not this case
        assert!(!unreadable(&json!({"accessToken": ""}), &json!({"accessToken": ""})));
    }
}

enum Refreshed {
    Fresh(Value),
    Unchanged,
    Allowlist,
    Failed,
}

/// The session.refresh answer, run here: budget + in-flight flag, then saved (session.rs `persist`).
fn refresh(app: &AppHandle, account: &Value, now: i64) -> Refreshed {
    if !app.state::<crate::session::Sessions>().claim(account) {
        return Refreshed::Unchanged; // another refresh of this account is on the wire
    }
    refresh_claimed(app, account, now)
}

/// [`refresh`] once the in-flight flag is held (session.rs `run` clears it, whatever happens).
fn refresh_claimed(app: &AppHandle, account: &Value, now: i64) -> Refreshed {
    let s = settings(app);
    let client_id = {
        let raw = text(&s["microsoftClientId"]);
        if raw.trim().is_empty() { "2efcaaf1-afd6-4272-83ff-37a8f18811c0".to_string() } else { raw.trim().to_string() }
    };
    let cfg = MsaConfig {
        client_id,
        authority: text(&s["microsoftAuthority"]),
        scopes: crate::msauth::normalized_scopes(&text(&s["microsoftScopes"])),
        redirect_uri: String::new(),
    };
    let sessions = app.state::<crate::session::Sessions>();
    let Ok(client) = crate::http::Client::new() else {
        sessions.release(account);
        return Refreshed::Failed;
    };
    let ends = crate::msauth::Endpoints::live();
    let chain = Chain { client: &client, ends: &ends, steps: None };
    let new_id = crate::profiles::new_uuid();
    let outcome = sessions.run(account, now, &|l| slog!("{l}"), &|a| crate::session::refresh_minecraft_access(&chain, &cfg, a, &new_id, now));
    slog!("[launch] session refresh for {}: {}", text(&account["id"]), match &outcome {
        crate::session::Refresh::Adopted(_) => "renewed",
        crate::session::Refresh::Unchanged => "unchanged",
        crate::session::Refresh::Failed => "failed",
        crate::session::Refresh::AllowlistBlocked => "allow-list",
    });
    match outcome {
        crate::session::Refresh::Adopted(fresh) => {
            crate::session::persist(app, &fresh);
            Refreshed::Fresh(fresh)
        }
        crate::session::Refresh::Unchanged => Refreshed::Unchanged,
        crate::session::Refresh::AllowlistBlocked => Refreshed::Allowlist,
        crate::session::Refresh::Failed => Refreshed::Failed,
    }
}

/// A stale, refreshable account is marked in flight HERE, so the card built right after already says "Refreshing session…",
/// then renewed on a worker; when it lands the card is pushed again if that account is still the one on screen.
pub fn refresh_in_background(app: &AppHandle, stored: &Value) {
    let account = revealed(stored);
    if !app.state::<crate::session::Sessions>().begin(&account, now_ms()) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let id = text(&account["id"]);
        let _ = refresh_claimed(&app, &account, now_ms());
        let active = app.state::<crate::state::StateHub>().get(&["activeAccountId"]).and_then(|v| v.as_str().map(str::to_string));
        if active.as_deref() == Some(id.as_str()) {
            tauri::async_runtime::spawn(async move {
                let card = crate::accounts::card(&app).await;
                app.state::<crate::PushQueue>().push(&app, json!({ "type": "account", "account": card }));
            });
        }
    });
}

/// A stored account renewed first when stale (budget + in-flight flag), then
/// the account with its tokens readable - the fresh one when the refresh landed, else the one we had.
pub fn refresh_now(app: &AppHandle, stored: &Value) -> Value {
    let account = revealed(stored);
    if !app.state::<crate::session::Sessions>().begin(&account, now_ms()) {
        return account;
    }
    match refresh_claimed(app, &account, now_ms()) {
        Refreshed::Fresh(fresh) => fresh,
        _ => account,
    }
}

/// For a poller: a stale account refreshed (once a minute at most), then (name, live token or "").
pub fn freshen(app: &AppHandle, stored: &Value) -> (String, String) {
    static FLOOR: std::sync::Mutex<Option<std::collections::HashMap<String, i64>>> = std::sync::Mutex::new(None);
    let mut account = revealed(stored);
    let now = now_ms();
    if crate::session::is_stale(&account, now) {
        let key = text(&account["id"]);
        let due = {
            let mut floor = FLOOR.lock().unwrap();
            let map = floor.get_or_insert_with(Default::default);
            let due = map.get(&key).is_none_or(|until| now >= *until);
            if due {
                map.insert(key, now + 60_000);
            }
            due
        };
        if due {
            let line = match refresh(app, &account, now) {
                Refreshed::Fresh(fresh) => {
                    account = fresh;
                    format!("refreshed the Microsoft session for {} before a backend call", text(&account["displayName"]))
                }
                _ => format!("Microsoft session refresh did not produce a live token for {}; not trying again for 60s", text(&account["displayName"])),
            };
            crate::bsession::backend_log(&data_dir(app), &[line]);
        }
    }
    let token = if crate::session::has_valid_access_token(&account, now_ms()) { text(&account["accessToken"]) } else { String::new() };
    (text(&account["displayName"]), token)
}

/// Unverified dev launch: the switch on, and this exe inside the repo.
fn dev_launch_active(app: &AppHandle) -> bool {
    settings(app)["devUnverifiedLaunch"].as_bool().unwrap_or(false) && crate::devbuild::is_dev_build()
}

/// At the launch gap: one profile read, the stored name updated on a rename.
fn sync_profile_name(app: &AppHandle, account: &mut Value) {
    let now = now_ms();
    if !crate::session::refreshable(account) || !crate::session::has_valid_access_token(account, now) || text(&account["id"]).is_empty() {
        return;
    }
    let sessions = app.state::<crate::session::Sessions>();
    if !sessions.may_check_name(account, now, crate::session::NAME_CHECK_LAUNCH_GAP_MS) {
        return;
    }
    let Some(current) = current_profile_name(&text(&account["accessToken"])) else {
        sessions.name_unreadable(account);
        return;
    };
    let old = text(&account["displayName"]);
    if current == old {
        return;
    }
    account["displayName"] = json!(current);
    let hub = app.state::<crate::state::StateHub>();
    let accounts = hub.get(&["accounts"]).and_then(|v| v.as_array().cloned()).unwrap_or_default();
    if let Some(i) = accounts.iter().position(|a| text(&a["id"]) == text(&account["id"])) {
        let path = vec!["accounts".to_string(), i.to_string(), "displayName".to_string()];
        let _ = tauri::async_runtime::block_on(crate::actions::set_many(app, vec![(path, json!(current))]));
    }
    crate::bsession::launcher_log(&data_dir(app), "launcher.log", &[format!(
        "[SourSession] Minecraft name changed: {old} -> {current} (stored name updated; the token was still valid and is unchanged).")]);
}

/// The account's current Minecraft profile name: None when it could not be read.
fn current_profile_name(token: &str) -> Option<String> {
    if token.trim().is_empty() {
        return None;
    }
    let client = crate::http::Client::new().ok()?;
    let header = format!("Authorization: Bearer {token}\r\nAccept: application/json");
    match client.exchange("GET", "https://api.minecraftservices.com/minecraft/profile", Some(&header), None) {
        Ok((200, body)) => serde_json::from_str::<Value>(&body).ok().and_then(|v| v["name"].as_str().map(String::from)).filter(|n| !n.trim().is_empty()),
        _ => None,
    }
}

/// A FRESH handshake (cache and last ban dropped first); the ban it recorded, if any.
fn ban_check(app: &AppHandle, account: &Value) -> Option<(String, Option<i64>)> {
    let uuid = crate::bsession::normalize_uuid(&text(&account["uuid"]))?;
    crate::standing::forget(app);
    let base = crate::cloak::base_url(app);
    let name = text(&account["displayName"]);
    if !base.is_empty() && crate::bsession::valid_name(&name) {
        let access = if crate::session::has_valid_access_token(account, now_ms()) { text(&account["accessToken"]) } else { String::new() };
        let req = crate::handshake::Request { base: &base, uuid: &uuid, name: &name, access_token: &access };
        let mut log = Vec::new();
        let _ = crate::bsession::session_for(app, &req, true, &mut log);
        crate::bsession::backend_log(&data_dir(app), &log);
    } else {
        crate::bsession::forget_token(app, &uuid);
        app.state::<crate::bsession::Tokens>().clear_ban(&uuid);
    }
    app.state::<crate::bsession::Tokens>().ban(&uuid)
}

/// "d MMM yyyy, HH:mm" in the PC's zone.
fn local_time(at_ms: i64) -> String {
    use chrono::TimeZone;
    match chrono::Local.timestamp_millis_opt(at_ms).single() {
        Some(t) => t.format("%-d %b %Y, %H:%M").to_string(),
        None => at_ms.to_string(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_ban_date_reads_like_java() {
        let s = super::local_time(1_700_000_000_000);
        assert!(s.contains("Nov 2023,") || s.contains("Nov 2023, "), "{s}");
        assert!(!s.starts_with('0'));
    }
}
