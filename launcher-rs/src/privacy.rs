//! The public-profile consent screen (privacy.status / get / save, and the backend's privacy settings) - what
//! sourclient.com/players may show. `privacy.answered` is in actions.rs.
//!
//! get and save answer `{ok:true}` at once and push `{type: privacy, call, ok, <five keys>}` when the backend
//! answers. A failure is `ok:false` with NO keys - never defaults, which a consent screen would invite somebody
//! to "confirm" over their real settings.

use serde_json::{json, Map, Value};
use tauri::{AppHandle, Manager};

/// The privacy keys, in order. `hidden` is an opt-OUT, the four `show*` opt-INs.
pub const KEYS: [&str; 5] = ["hidden", "showPlaytime", "showCosmetics", "showPlan", "showJoined"];

pub async fn handle(app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    if !crate::accounts::enabled() {
        return None;
    }
    let ok = json!({ "ok": true }).to_string();
    Some(Ok(match action {
        "privacy.status" => {
            let hub = app.state::<crate::state::StateHub>();
            let settings = hub.get(&["settings"]).unwrap_or(Value::Null);
            let seen = settings["publicProfileConsentSeen"].as_bool().unwrap_or(false);
            json!({ "ok": true, "ask": !seen && !crate::exports::backend_base_url(&settings).is_empty() }).to_string()
        }
        "privacy.get" => {
            run(app, "privacy.get", None);
            ok
        }
        "privacy.save" => {
            run(app, "privacy.save", Some(wanted(request)));
            ok
        }
        _ => return None,
    }))
}

/// The keys the page sent as real booleans, in KEYS order (anything else is left out).
pub fn wanted(request: &Value) -> Vec<(&'static str, bool)> {
    KEYS.iter().filter_map(|k| request[*k].as_bool().map(|b| (*k, b))).collect()
}

/// `{"settings":{...}}`, the body the backend expects.
pub fn put_body(wanted: &[(&str, bool)]) -> String {
    let inner: Vec<String> = wanted.iter().map(|(k, v)| format!("\"{k}\":{v}")).collect();
    format!("{{\"settings\":{{{}}}}}", inner.join(","))
}

/// All five keys, each a boolean, with `hidden` defaulting false and the rest true.
pub fn read_settings(body: &Value) -> Map<String, Value> {
    let raw = &body["settings"];
    KEYS.iter()
        .map(|k| {
            let fallback = *k != "hidden";
            let v = match &raw[*k] {
                Value::Bool(b) => *b,
                Value::Null => fallback,
                Value::String(s) if crate::jjson::java_trim(s).is_empty() => fallback,
                Value::String(s) => s.eq_ignore_ascii_case("true"),
                _ => false,
            };
            (k.to_string(), json!(v))
        })
        .collect()
}

pub fn pushed(call: &str, settings: Option<Map<String, Value>>) -> Value {
    let mut out = json!({ "type": "privacy", "call": call, "ok": settings.is_some() });
    if let Some(s) = settings {
        out.as_object_mut().unwrap().extend(s);
    }
    out
}

/// `^[A-Za-z0-9_]{1,16}$` on the display name (the backend rejects anything else).
pub fn valid_name(name: &str) -> bool {
    (1..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn run(app: &AppHandle, call: &'static str, save: Option<Vec<(&'static str, bool)>>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let settings = call_backend(&app, save).await;
        if settings.is_none() {
            crate::slog!("[privacy] {call} failed");
        }
        app.state::<crate::PushQueue>().push(&app, pushed(call, settings));
    });
}

/// PUT /profile/<uuid>/terms. Best-effort: the local gate is already
/// saved, and the next accept (or the website) records it if this one cannot.
pub async fn record_terms(app: &AppHandle, version: &str) {
    let recorded = async {
        let hub = app.state::<crate::state::StateHub>();
        let accounts = hub.get(&["accounts"]).unwrap_or(Value::Null);
        let active = hub.get(&["activeAccountId"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
        let account = crate::accounts::active_account(&accounts, &active)?.clone();
        let uuid = crate::heads::normalize(account["uuid"].as_str().unwrap_or(""))?;
        if !valid_name(account["displayName"].as_str().unwrap_or("")) {
            return None;
        }
        let cf = crate::curseforge::session(app).await?;
        let url = format!("{}/profile/{uuid}/terms", cf.base);
        let header = crate::curseforge::bearer_header(&cf);
        let body = json!({ "version": version }).to_string();
        let (status, _) = tauri::async_runtime::spawn_blocking(move || crate::http::Client::new()?.exchange("PUT", &url, Some(&header), Some(body.as_bytes()))).await.ok()?.ok()?;
        Some(status)
    }
    .await;
    match recorded {
        Some(200) => crate::slog!("[terms] {version} accepted, recorded on the backend"),
        Some(status) => crate::slog!("[terms] /profile/terms PUT -> {status}"),
        None => crate::slog!("[terms] {version} accepted locally; not recorded (no account, backend or session)"),
    }
}

async fn call_backend(app: &AppHandle, save: Option<Vec<(&'static str, bool)>>) -> Option<Map<String, Value>> {
    let hub = app.state::<crate::state::StateHub>();
    let accounts = hub.get(&["accounts"]).unwrap_or(Value::Null);
    let active = hub.get(&["activeAccountId"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    let account = crate::accounts::active_account(&accounts, &active)?.clone();
    let uuid = crate::heads::normalize(account["uuid"].as_str().unwrap_or(""))?;
    if !valid_name(account["displayName"].as_str().unwrap_or("")) {
        return None;
    }
    let cf = crate::curseforge::session(app).await?;
    let url = format!("{}/profile/{uuid}/settings", cf.base);
    let header = crate::curseforge::bearer_header(&cf);
    tauri::async_runtime::spawn_blocking(move || {
        let client = crate::http::Client::new().ok()?;
        let (status, text) = match &save {
            None => client.exchange("GET", &url, Some(&header), None),
            Some(w) => client.exchange("PUT", &url, Some(&header), Some(put_body(w).as_bytes())),
        }
        .ok()?;
        if status != 200 {
            crate::slog!("[privacy] /profile/settings -> {status}");
            return None;
        }
        Some(read_settings(&serde_json::from_str::<Value>(&text).ok()?))
    })
    .await
    .ok()
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_put_body_keeps_key_order_and_skips_non_booleans() {
        let w = wanted(&json!({ "showPlan": false, "hidden": true, "showJoined": "yes" }));
        assert_eq!(put_body(&w), r#"{"settings":{"hidden":true,"showPlan":false}}"#);
        assert_eq!(put_body(&[]), r#"{"settings":{}}"#);
    }

    #[test]
    fn missing_settings_read_as_the_backend_defaults() {
        let s = read_settings(&json!({ "settings": { "showPlan": false, "showJoined": "TRUE" } }));
        assert_eq!(Value::Object(s), json!({ "hidden": false, "showPlaytime": true, "showCosmetics": true, "showPlan": false, "showJoined": true }));
    }

    #[test]
    fn a_failure_pushes_no_settings() {
        assert_eq!(pushed("privacy.get", None), json!({ "type": "privacy", "call": "privacy.get", "ok": false }));
        let keys: Vec<String> = pushed("privacy.save", Some(read_settings(&json!({})))).as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, ["type", "call", "ok", "hidden", "showPlaytime", "showCosmetics", "showPlan", "showJoined"]);
    }

    #[test]
    fn names_follow_the_backend_rule() {
        assert!(valid_name("Nova_run1"));
        assert!(!valid_name(""));
        assert!(!valid_name("a-b"));
        assert!(!valid_name("abcdefghijklmnopq"));
    }
}
