//! The account menu (roster, switch, remove) and the account card.
//!
//! Writes go to state.json at once (StateHub: `activeAccountId`, or the narrow `removeAccount` op, which
//! forgets one id and never a whole list). A switch then renews that account's session (session.rs).
//!
//! Views are built from the launcher's own state and heads (heads.rs), plus per-account facts: what the
//! backend said (developer / premium / canUpgrade, and whether it has answered at all) and the session line.
//!
//! Adding an account (sign-in) lives in signflow.rs.

use crate::state::StateHub;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

/// AccountActions' `error(...)` for an id that is not (or no longer) in the roster.
pub const GONE: &str = "That account is no longer signed in.";

pub fn enabled() -> bool {
    std::env::var("SOUR_RUST_ACCOUNTS").map(|v| v == "1").unwrap_or(false)
}

pub async fn handle(app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    if !enabled() {
        return None;
    }
    let id = request["id"].as_str().unwrap_or("").to_string();
    Some(match action {
        "account.list" => Ok(roster(app).await.to_string()),
        "account.switch" => switch(app, &id).await,
        "account.remove" => remove(app, &id).await,
        _ => return None,
    })
}

/// Is this id in the roster? (`AccountActions.byId`: a blank id never is.)
pub fn signed_in(accounts: Option<&Value>, id: &str) -> bool {
    !id.is_empty() && accounts.and_then(Value::as_array).is_some_and(|list| list.iter().any(|a| a["id"].as_str() == Some(id)))
}

async fn switch(app: &AppHandle, id: &str) -> Result<String, String> {
    let hub = app.state::<StateHub>();
    if !signed_in(hub.get(&["accounts"]).as_ref(), id) {
        return Ok(gone());
    }
    let patch = hub.set(&["activeAccountId"], json!(id)).map_err(|e| format!("500: could not save: {e}"))?;
    let _ = patch;
    crate::cloak::follow_account(app).await;
    let stored = hub.get(&["accounts"]).and_then(|v| v.as_array().and_then(|l| l.iter().find(|a| a["id"].as_str() == Some(id)).cloned()));
    if let Some(stored) = stored {
        crate::launchsession::refresh_in_background(app, &stored);
    }
    Ok(view(app).await.to_string())
}

async fn remove(app: &AppHandle, id: &str) -> Result<String, String> {
    let hub = app.state::<StateHub>();
    if !signed_in(hub.get(&["accounts"]).as_ref(), id) {
        return Ok(gone());
    }
    match hub.remove_account(id).map_err(|e| format!("500: could not save: {e}"))? {
        Some(_) => {}
        None => return Ok(gone()), // removed between the check and the write
    }
    slog!("[accounts] removed account {id}");
    Ok(view(app).await.to_string())
}

/// A switch's or removal's answer: the roster plus the card.
async fn view(app: &AppHandle) -> Value {
    let mut answer = roster(app).await;
    answer["account"] = card(app).await;
    answer
}

/// Game prepare step "roster": `sourclient/accounts.json`, the in-game account switcher's list - every
/// signed-in, non-Local account with its token, cached tier and expiry. Written to a .tmp then moved over.
/// Fail-open: an error writes nothing and is only logged.
pub fn export_roster(app: &AppHandle, instance: &std::path::Path) {
    let facts = tauri::async_runtime::block_on(facts(app));
    let (accounts, active) = accounts_and_active(app);
    let ms = app.state::<StateHub>().get(&["settings", "microsoftClientId"]).unwrap_or(Value::Null);
    // Each token is sealed for the game (gamekey.rs): the launcher's own copy unlocked, then locked again under the
    // key only the game it starts is given. The file itself never holds a usable token.
    let body = roster_json(&accounts, &active, &ms, &facts, &|stored| crate::gamekey::seal(&crate::dpapi::reveal(stored)));
    let dir = instance.join("sourclient");
    let tmp = dir.join("accounts.json.tmp");
    let done = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&tmp, body)).and_then(|()| std::fs::rename(&tmp, dir.join("accounts.json")));
    if let Err(e) = done {
        slog!("[accounts] roster not written: {e}");
    }
}

/// The roster's bytes (key order is fixed). `tier` is "" while the backend has not answered, else
/// developer > gold > free.
pub fn roster_json(accounts: &Value, active_id: &str, ms_client_id: &Value, facts: &Value, reveal: &dyn Fn(&str) -> String) -> String {
    use crate::jjson::J;
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    let blank = |s: &str| s.chars().all(char::is_whitespace);
    let list = accounts.as_array().cloned().unwrap_or_default();
    let active = list.iter().filter(|a| !active_id.is_empty() && text(&a["id"]) == active_id).last().map(|a| text(&a["uuid"])).unwrap_or_default();
    let mut rows = Vec::new();
    for a in &list {
        if text(&a["type"]).eq_ignore_ascii_case("Local") {
            continue;
        }
        let (name, uuid, token) = (text(&a["displayName"]), text(&a["uuid"]), reveal(&text(&a["accessToken"])));
        if blank(&uuid) || blank(&token) || blank(&name) {
            continue;
        }
        let f = &facts[text(&a["id"])];
        let tier = if f["known"] != true { "" } else if f["developer"] == true { "developer" } else if f["premium"] == true { "gold" } else { "free" };
        let expires = a["accessTokenExpiresAt"].as_i64().or_else(|| a["accessTokenExpiresAt"].as_f64().map(|d| d as i64)).unwrap_or(0);
        rows.push(J::Map(vec![
            ("name".into(), J::Str(name)),
            ("uuid".into(), J::Str(uuid)),
            ("token".into(), J::Str(token)),
            ("tier".into(), J::Str(tier.into())),
            ("expiresAt".into(), J::Long(expires)),
        ]));
    }
    let ms = match ms_client_id.as_str() {
        Some(s) => J::Str(s.into()),
        None => J::Null,
    };
    crate::jjson::stringify(&J::Map(vec![("active".into(), J::Str(active)), ("msClientId".into(), ms), ("accounts".into(), J::List(rows))]))
}

/// Backend + session facts per account id. Empty when there are none yet: every account then reads as
/// "not answered yet", which is the calm reading (no tier colour, no upsell taken back).
async fn facts(app: &AppHandle) -> Value {
    let answer = crate::meinfo::facts(app).await;
    if answer.is_null() {
        slog!("[accounts] no account facts");
        return json!({});
    }
    answer["facts"].clone()
}

fn accounts_and_active(app: &AppHandle) -> (Value, String) {
    let hub = app.state::<StateHub>();
    let accounts = hub.get(&["accounts"]).filter(Value::is_array).unwrap_or_else(|| json!([]));
    let active = hub.get(&["activeAccountId"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    (accounts, active)
}

/// `account.list`. A head still downloading answers null and the roster is pushed again when it lands.
pub(crate) async fn roster(app: &AppHandle) -> Value {
    let facts = facts(app).await;
    let (accounts, active) = accounts_and_active(app);
    let again = |app: &AppHandle| -> crate::heads::Waiter {
        let app = app.clone();
        Box::new(move || {
            tauri::async_runtime::spawn(async move {
                let mut payload = roster_again(&app).await;
                payload["type"] = json!("account.roster");
                app.state::<crate::PushQueue>().push(&app, payload);
            });
        })
    };
    roster_view(&accounts, &active, &facts, &|uuid| crate::heads::head_or_fetch(app, uuid, Some(again(app))))
}

/// The roster again after a head landed: from the cache only, so a head that is still missing cannot queue
/// yet another push (no loop).
async fn roster_again(app: &AppHandle) -> Value {
    let facts = facts(app).await;
    let (accounts, active) = accounts_and_active(app);
    roster_view(&accounts, &active, &facts, &|uuid| crate::heads::head_or_fetch(app, uuid, None))
}

/// `HomeActions.account()`. Its head landing pushes `{type: account}` again.
pub(crate) async fn card(app: &AppHandle) -> Value {
    let facts = facts(app).await;
    let (accounts, active) = accounts_and_active(app);
    let again = |app: &AppHandle| -> crate::heads::Waiter {
        let app = app.clone();
        Box::new(move || {
            tauri::async_runtime::spawn(async move {
                let known = self::facts(&app).await;
                let (accounts, active) = accounts_and_active(&app);
                let account = card_view(&accounts, &active, &known, &|uuid| crate::heads::head_or_fetch(&app, uuid, None));
                app.state::<crate::PushQueue>().push(&app, json!({ "type": "account", "account": account }));
            });
        })
    };
    card_view(&accounts, &active, &facts, &|uuid| crate::heads::head_or_fetch(app, uuid, Some(again(app))))
}

/// The active account: the one with the active id, else the FIRST account (the roster's `active` flag
/// does not fall back).
pub(crate) fn active_account<'a>(accounts: &'a Value, active: &str) -> Option<&'a Value> {
    let list = accounts.as_array()?;
    list.iter().find(|a| a["id"].as_str() == Some(active)).or_else(|| list.first())
}

fn known(f: &Value) -> bool {
    f["known"].as_bool().unwrap_or(false)
}

fn flag(f: &Value, key: &str) -> bool {
    known(f) && f[key].as_bool().unwrap_or(false)
}

/// `HomeActions.tierOf`: an account the backend has not answered for is free (the calm reading for the
/// signed-in one).
pub fn tier_of(f: &Value) -> &'static str {
    if flag(f, "developer") {
        "developer"
    } else if flag(f, "premium") {
        "gold"
    } else {
        "free"
    }
}

/// "" for an account nobody asked the backend about - the roster's rows, where unknown is
/// the permanent state and reading it as free painted every name the free green.
pub fn tier_known_only(f: &Value) -> &'static str {
    if known(f) {
        tier_of(f)
    } else {
        ""
    }
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

pub fn roster_view(accounts: &Value, active: &str, facts: &Value, head: &dyn Fn(&str) -> Option<String>) -> Value {
    let rows: Vec<Value> = accounts
        .as_array()
        .map(|list| {
            list.iter()
                .filter(|a| a.is_object())
                .map(|a| {
                    let f = &facts[text(&a["id"])];
                    json!({
                        "id": text(&a["id"]),
                        "name": text(&a["displayName"]),
                        "uuid": text(&a["uuid"]),
                        "tier": tier_known_only(f),
                        "active": !active.is_empty() && a["id"].as_str() == Some(active),
                        "head": head(&text(&a["uuid"])),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let current = active_account(accounts, active).map(|a| &facts[text(&a["id"])]);
    json!({
        "ok": true,
        "accounts": rows,
        // Signed out shows the upsell; an unknown plan does NOT (showing it and snatching it back is the
        // flicker a Gold member complained about).
        "showUpsell": current.is_none_or(|f| flag(f, "canUpgrade")),
        "showManage": current.is_some_and(|f| flag(f, "premium")),
    })
}

pub fn card_view(accounts: &Value, active: &str, facts: &Value, head: &dyn Fn(&str) -> Option<String>) -> Value {
    let Some(account) = active_account(accounts, active) else {
        return json!({
            "signedIn": false, "name": "Not signed in", "detail": "Sign in to play", "head": null,
            "developer": false, "tier": "free", "goldRow": true,
        });
    };
    let f = &facts[text(&account["id"])];
    let tier = tier_of(f);
    let resolved = f["resolved"].as_bool().unwrap_or(false);
    let label = match tier {
        "developer" => "Developer",
        "gold" => "Gold",
        _ => "Free",
    };
    let detail = match f["session"].as_str() {
        Some(session) => session.to_string(),
        None if resolved => label.to_string(),
        None => "Logging in\u{2026}".to_string(),
    };
    json!({
        "signedIn": true,
        "name": text(&account["displayName"]),
        "head": head(&text(&account["uuid"])),
        "developer": flag(f, "developer"),
        // Shown unless we KNOW the account already holds Gold (or is lifetime / staff: canUpgrade).
        "goldRow": !known(f) || f["canUpgrade"].as_bool().unwrap_or(false),
        "tier": tier,
        "resolving": !resolved,
        "detail": detail,
    })
}

fn gone() -> String {
    json!({ "ok": false, "error": GONE }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_roster_is_javas_bytes() {
        let accounts = json!([
            {"id": "a", "type": "Microsoft", "displayName": "Sour", "uuid": "u1", "accessToken": "dpapi:1:T1", "accessTokenExpiresAt": 99},
            {"id": "b", "type": "local", "displayName": "Off", "uuid": "u2", "accessToken": "T2"},
            {"id": "c", "type": "Microsoft", "displayName": "Gone", "uuid": "u3", "accessToken": "dpapi:1:"},
            {"id": "d", "type": "Microsoft", "displayName": "Dev", "uuid": "u4", "accessToken": "T4", "accessTokenExpiresAt": 5.0},
            {"id": "e", "type": "Microsoft", "displayName": "Free \"q\"", "uuid": "u5", "accessToken": "T5"}
        ]);
        let facts = json!({"a": {"known": true, "premium": true, "developer": false}, "d": {"known": true, "premium": true, "developer": true},
            "e": {"known": true, "premium": false}});
        let reveal = |t: &str| t.strip_prefix("dpapi:1:").unwrap_or(t).to_string();
        assert_eq!(
            roster_json(&accounts, "d", &json!("cid"), &facts, &reveal),
            r#"{"active":"u4","msClientId":"cid","accounts":[{"name":"Sour","uuid":"u1","token":"T1","tier":"gold","expiresAt":99},{"name":"Dev","uuid":"u4","token":"T4","tier":"developer","expiresAt":5},{"name":"Free \"q\"","uuid":"u5","token":"T5","tier":"free","expiresAt":0}]}"#
        );
        assert_eq!(roster_json(&json!([]), "", &Value::Null, &json!({}), &reveal), r#"{"active":"","msClientId":null,"accounts":[]}"#);
    }

    #[test]
    fn only_a_listed_non_blank_id_is_signed_in() {
        let accounts = json!([{ "id": "a" }, { "id": "b" }]);
        assert!(signed_in(Some(&accounts), "b"));
        assert!(!signed_in(Some(&accounts), "c"));
        assert!(!signed_in(Some(&accounts), ""));
        assert!(!signed_in(None, "a"));
        assert!(!signed_in(Some(&json!({})), "a"));
    }

    fn facts() -> Value {
        json!({
            "dev": { "known": true, "developer": true, "premium": true, "canUpgrade": false, "resolved": true, "session": null },
            "gold": { "known": true, "developer": false, "premium": true, "canUpgrade": false, "resolved": true, "session": "Refreshing session\u{2026}" },
            "free": { "known": true, "developer": false, "premium": false, "canUpgrade": true, "resolved": true, "session": null },
            "new": { "known": false, "resolved": false, "session": null },
        })
    }

    fn accounts() -> Value {
        json!([
            { "id": "dev", "displayName": "D", "uuid": "u1" },
            { "id": "gold", "displayName": "G", "uuid": "" },
            { "id": "free", "displayName": "F", "uuid": "u3" },
            { "id": "new", "displayName": "N", "uuid": "u4" },
        ])
    }

    #[test]
    fn the_roster_reads_unknown_as_no_colour_and_flags_only_the_exact_active_id() {
        let head = |u: &str| (u == "u1").then(|| "data:h".to_string());
        let r = roster_view(&accounts(), "free", &facts(), &head);
        let rows = r["accounts"].as_array().unwrap();
        let tiers: Vec<&str> = rows.iter().map(|x| x["tier"].as_str().unwrap()).collect();
        assert_eq!(tiers, ["developer", "gold", "free", ""]);
        assert_eq!(rows.iter().map(|x| x["active"].as_bool().unwrap()).collect::<Vec<_>>(), [false, false, true, false]);
        assert_eq!((rows[0]["head"].as_str(), rows[1]["head"].is_null()), (Some("data:h"), true));
        assert_eq!((r["showUpsell"].as_bool(), r["showManage"].as_bool()), (Some(true), Some(false)));
        // Gold: no upsell, manage. Unknown plan: neither. A stale active id falls back to the FIRST (dev).
        let g = roster_view(&accounts(), "gold", &facts(), &head);
        assert_eq!((g["showUpsell"].as_bool(), g["showManage"].as_bool()), (Some(false), Some(true)));
        let n = roster_view(&accounts(), "new", &facts(), &head);
        assert_eq!((n["showUpsell"].as_bool(), n["showManage"].as_bool()), (Some(false), Some(false)));
        let stale = roster_view(&accounts(), "gone", &facts(), &head);
        assert!(stale["accounts"].as_array().unwrap().iter().all(|x| x["active"] == false));
        assert_eq!(stale["showManage"], true);
        // Signed out: the upsell shows.
        assert_eq!(roster_view(&json!([]), "", &json!({}), &head)["showUpsell"], true);
    }

    #[test]
    fn the_card_says_the_session_then_the_plan_then_logging_in() {
        let none = |_: &str| None;
        let d = card_view(&accounts(), "dev", &facts(), &none);
        assert_eq!((d["tier"].as_str(), d["detail"].as_str(), d["developer"].as_bool(), d["goldRow"].as_bool()), (Some("developer"), Some("Developer"), Some(true), Some(false)));
        let g = card_view(&accounts(), "gold", &facts(), &none);
        assert_eq!((g["tier"].as_str(), g["detail"].as_str()), (Some("gold"), Some("Refreshing session\u{2026}")));
        let f = card_view(&accounts(), "free", &facts(), &none);
        assert_eq!((f["detail"].as_str(), f["goldRow"].as_bool(), f["resolving"].as_bool()), (Some("Free"), Some(true), Some(false)));
        let n = card_view(&accounts(), "new", &facts(), &none);
        assert_eq!((n["tier"].as_str(), n["detail"].as_str(), n["goldRow"].as_bool(), n["resolving"].as_bool()), (Some("free"), Some("Logging in\u{2026}"), Some(true), Some(true)));
        let out = card_view(&json!([]), "", &json!({}), &none);
        assert_eq!(out, json!({ "signedIn": false, "name": "Not signed in", "detail": "Sign in to play", "head": null, "developer": false, "tier": "free", "goldRow": true }));
        let keys: Vec<String> = d.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, ["signedIn", "name", "head", "developer", "goldRow", "tier", "resolving", "detail"], "Java's key order");
    }

    #[test]
    fn the_gone_answer_is_javas() {
        assert_eq!(gone(), r#"{"ok":false,"error":"That account is no longer signed in."}"#);
    }
}
