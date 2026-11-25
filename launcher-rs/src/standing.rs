//! Account standing - the ban, the plan and any notice not yet shown.
//!
//! `standing.get` (`{force}`), `standing.ack` (`{kind}`), and the poller: 4 s after start, then every 10 minutes,
//! pushing `{type: standing}` only when the answer changed. The bearer is the backend session, as curseforge.rs's.

use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

const TTL_MS: i64 = 60_000;

#[derive(Default)]
pub struct Standing {
    cache: Mutex<HashMap<String, (Value, i64)>>,
    last_pushed: Mutex<String>,
}

pub async fn handle(app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    if !crate::accounts::enabled() {
        return None;
    }
    Some(Ok(match action {
        "standing.get" => read(app, request["force"] == true).await.to_string(),
        "standing.ack" => {
            let ok = ack(app, request["kind"].as_str().unwrap_or("")).await;
            json!({ "ok": ok, "standing": read(app, true).await }).to_string()
        }
        _ => return None,
    }))
}

/// The poller, on a fixed delay.
pub fn start_poller(app: &AppHandle) {
    if !crate::accounts::enabled() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(4)).await;
        loop {
            let standing = read(&app, false).await;
            let sig = signature(&standing);
            let changed = {
                let state = app.state::<Standing>();
                let mut last = state.last_pushed.lock().unwrap();
                let changed = *last != sig;
                *last = sig;
                changed
            };
            if changed {
                app.state::<crate::PushQueue>().push(&app, json!({ "type": "standing", "standing": standing }));
            }
            tokio::time::sleep(std::time::Duration::from_secs(600)).await;
        }
    });
}

/// What counts as "changed": who, allowed, and each notice's kind@at. Unreachable is one state.
pub fn signature(s: &Value) -> String {
    if s["reachable"] != true {
        return "unreachable".into();
    }
    let mut out = format!("{}|{}", plain(&s["uuid"]), plain(&s["allowed"]));
    for n in s["notices"].as_array().into_iter().flatten().filter(|n| n.is_object()) {
        out.push_str(&format!("|{}@{}", plain(&n["kind"]), plain(&n["at"])));
    }
    out
}

fn plain(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// The backend's body plus `reachable` and `signedIn`.
async fn read(app: &AppHandle, force: bool) -> Value {
    let hub = app.state::<crate::state::StateHub>();
    let accounts = hub.get(&["accounts"]).unwrap_or(Value::Null);
    let active = hub.get(&["activeAccountId"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    let Some(list) = accounts.as_array().filter(|l| !l.is_empty()) else {
        return json!({ "reachable": false, "signedIn": false });
    };
    let account = list.iter().find(|a| a["id"].as_str() == Some(active.as_str())).unwrap_or(&list[0]);
    let body = match crate::heads::normalize(account["uuid"].as_str().unwrap_or("")) {
        Some(uuid) => fetch(app, &uuid, force).await,
        None => None,
    };
    view(body)
}

pub fn view(body: Option<Value>) -> Value {
    let Some(Value::Object(body)) = body else {
        return json!({ "reachable": false, "signedIn": true });
    };
    let mut out: Map<String, Value> = body;
    out.insert("reachable".into(), json!(true));
    out.insert("signedIn".into(), json!(true));
    Value::Object(out)
}

/// The backend's standing: cached 60 s per uuid unless forced; any failure (offline, no session, not 200, no
/// `allowed`) is None and is not cached.
async fn fetch(app: &AppHandle, uuid: &str, force: bool) -> Option<Value> {
    let now = now_ms();
    if !force {
        if let Some((v, at)) = app.state::<Standing>().cache.lock().unwrap().get(uuid) {
            if now - at < TTL_MS {
                return Some(v.clone());
            }
        }
    }
    let cf = crate::curseforge::session(app).await?;
    let body = tauri::async_runtime::spawn_blocking(move || {
        let client = crate::http::Client::new().ok()?;
        match client.once_text(&format!("{}/me/standing", cf.base), Some(&crate::curseforge::bearer_header(&cf))) {
            Ok(Ok(text)) => serde_json::from_str::<Value>(&text).ok(),
            _ => None,
        }
    })
    .await
    .ok()
    .flatten()
    .filter(|b| b.get("allowed").is_some())?;
    app.state::<Standing>().cache.lock().unwrap().insert(uuid.to_string(), (body.clone(), now));
    Some(body)
}

/// POST `{kind}` (quotes stripped), true only on a 200 - then the cache
/// for every account is dropped so the next read is the server's.
async fn ack(app: &AppHandle, kind: &str) -> bool {
    if kind.trim().is_empty() {
        return false;
    }
    let Some(cf) = crate::curseforge::session(app).await else { return false };
    let body = json!({ "kind": kind.replace('"', "") }).to_string();
    let ok = tauri::async_runtime::spawn_blocking(move || {
        let Ok(client) = crate::http::Client::new() else { return false };
        matches!(client.once_post_text(&format!("{}/me/standing/ack", cf.base), &crate::curseforge::bearer_header(&cf), &body), Ok(Ok(_)))
    })
    .await
    .unwrap_or(false);
    if ok {
        app.state::<Standing>().cache.lock().unwrap().clear();
    }
    ok
}

/// The next read goes to the backend (a launch or the identity refresh may have changed the plan).
pub fn forget(app: &AppHandle) {
    app.state::<Standing>().cache.lock().unwrap().clear();
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_view_adds_reachable_and_signed_in_after_the_body() {
        let v = view(Some(json!({ "uuid": "u", "allowed": true, "notices": [] })));
        let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["uuid", "allowed", "notices", "reachable", "signedIn"]);
        assert_eq!(view(None), json!({ "reachable": false, "signedIn": true }));
    }

    #[test]
    fn the_signature_changes_only_with_who_allowed_and_the_notices() {
        let a = view(Some(json!({ "uuid": "u", "allowed": true, "plan": "free", "notices": [{ "kind": "warn", "at": 5 }] })));
        let b = view(Some(json!({ "uuid": "u", "allowed": true, "plan": "gold", "notices": [{ "kind": "warn", "at": 5 }] })));
        assert_eq!(signature(&a), "u|true|warn@5");
        assert_eq!(signature(&a), signature(&b), "the plan alone is not a change");
        assert_ne!(signature(&a), signature(&view(Some(json!({ "uuid": "u", "allowed": false, "notices": [] })))));
        assert_eq!(signature(&view(None)), "unreachable");
    }
}
