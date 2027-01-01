//! Creator codes (Settings > Account) and the "keep Sour Gold" nudges: creators.data / redeem / nudged.
//!
//! data and redeem answer `{ok:true}` at once and push: `{type: creators}` (this account's /creators/me and the
//! codes it owns), `{type: creators.redeem}` (the same plus the outcome). `hidden` = the backend could not be
//! asked, and the page then draws no card. nudged records a shown nudge in `settings.creatorTrialNudgesSeen`.

use serde_json::{json, Map, Value};
use tauri::{AppHandle, Manager};

/// `Settings.CREATOR_NUDGE_CAP`.
const NUDGE_CAP: usize = 40;

pub async fn handle(app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    if !crate::accounts::enabled() {
        return None;
    }
    let ok = json!({ "ok": true }).to_string();
    Some(match action {
        "creators.data" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let payload = match account(&app) {
                    Some(a) => read(&app, &a, "creators", None).await,
                    None => payload("creators", None, None, Vec::new()),
                };
                app.state::<crate::PushQueue>().push(&app, payload);
            });
            Ok(ok)
        }
        "creators.redeem" => {
            let code = crate::jjson::java_trim(&text(&request["code"])).to_uppercase();
            if !valid_code(&code) {
                return Some(Ok(json!({ "ok": false, "error": "Creator codes are 2 to 20 letters, numbers or underscores." }).to_string()));
            }
            let app = app.clone();
            tauri::async_runtime::spawn(async move { redeem(&app, code).await });
            Ok(ok)
        }
        "creators.nudged" => nudged(app, request).await,
        _ => return None,
    })
}

/// AccountActions.text: null is "", anything else its string form.
fn text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// creators.js CODE_RE: `^[A-Z0-9_]{2,20}$` (after trim + upper-case).
pub fn valid_code(code: &str) -> bool {
    (2..=20).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

fn account(app: &AppHandle) -> Option<Value> {
    let hub = app.state::<crate::state::StateHub>();
    let accounts = hub.get(&["accounts"]).unwrap_or(Value::Null);
    let active = hub.get(&["activeAccountId"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    crate::accounts::active_account(&accounts, &active).cloned()
}

/// `{type, name, hidden, me?, mine}` (creatorsPayload).
pub fn payload(kind: &str, account: Option<&Value>, me: Option<&Value>, mine: Vec<Value>) -> Value {
    let mut out = Map::new();
    out.insert("type".into(), json!(kind));
    out.insert("name".into(), json!(account.and_then(|a| a["displayName"].as_str()).unwrap_or("")));
    out.insert("hidden".into(), json!(me.is_none()));
    if let Some(me) = me {
        out.insert("me".into(), me.clone());
    }
    out.insert("mine".into(), Value::Array(mine));
    Value::Object(out)
}

/// One backend answer: (status, body or {}). None = could not ask (backend off, no session, network).
async fn call(app: &AppHandle, path: &'static str, body: Option<String>) -> Option<(u32, Value)> {
    let settings = app.state::<crate::state::StateHub>().get(&["settings"]).unwrap_or(Value::Null);
    if crate::exports::backend_base_url(&settings).is_empty() {
        return None;
    }
    let cf = crate::curseforge::session(app).await?;
    let url = format!("{}{path}", cf.base);
    let header = crate::curseforge::bearer_header(&cf);
    let (status, text) = tauri::async_runtime::spawn_blocking(move || {
        let client = crate::http::Client::new()?;
        match &body {
            None => client.exchange("GET", &url, Some(&header), None),
            Some(b) => client.exchange("POST", &url, Some(&header), Some(b.as_bytes())),
        }
    })
    .await
    .ok()?
    .map_err(|e| crate::slog!("[creators] {path} failed: {e}"))
    .ok()?;
    if status != 200 {
        crate::slog!("[creators] {path} -> {status}");
    }
    let parsed = serde_json::from_str::<Value>(&text).ok().filter(Value::is_object).unwrap_or_else(|| json!({}));
    Some((status, parsed))
}

/// The member out of a /creators/program/me answer: None for anyone not in the Creator Program.
pub fn member(answer: Option<(u32, Value)>) -> Option<Value> {
    answer.filter(|(s, _)| *s == 200).map(|(_, mut b)| b["member"].take()).filter(Value::is_object)
}

/// The partner pages shared with this account, out of the same answer. An older backend sends none.
pub fn shared(answer: &Option<(u32, Value)>) -> Vec<Value> {
    answer.as_ref().filter(|(s, _)| *s == 200).and_then(|(_, b)| b["shared"].as_array().cloned()).unwrap_or_default()
}

/// readCreators: /creators/me, then /creators/mine only if me answered 200, as one push. Somebody who owns a code may
/// be in the Creator Program, and `program` is their own page (the Creator tab).
async fn read(app: &AppHandle, account: &Value, kind: &str, extra: Option<Map<String, Value>>) -> Value {
    let me = call(app, "/creators/me", None).await.filter(|(s, _)| *s == 200).map(|(_, b)| b);
    let mine = match &me {
        Some(_) => call(app, "/creators/mine", None).await.filter(|(s, _)| *s == 200).and_then(|(_, b)| b["codes"].as_array().cloned()).unwrap_or_default(),
        None => Vec::new(),
    };
    let own = if me.is_some() { call(app, "/creators/program/me", None).await } else { None };
    let shared = shared(&own);
    let program = if mine.is_empty() { None } else { member(own) };
    let mut out = payload(kind, Some(account), me.as_ref(), mine);
    if let Some(program) = program {
        out["program"] = program;
    }
    if !shared.is_empty() {
        out["shared"] = json!(shared);
    }
    if let Some(me) = &me {
        let list = seen_list(app);
        out["seen"] = seen(account, me, &list);
    }
    if let Some(extra) = extra {
        out.as_object_mut().unwrap().extend(extra);
    }
    out
}

async fn redeem(app: &AppHandle, code: String) {
    let Some(account) = account(app) else {
        let mut p = payload("creators.redeem", None, None, Vec::new());
        p["ok"] = json!(false);
        p["error"] = json!("signed_out");
        app.state::<crate::PushQueue>().push(app, p);
        return;
    };
    let answer = call(app, "/creators/redeem", Some(json!({ "code": code }).to_string())).await;
    let push = read(app, &account, "creators.redeem", Some(outcome(answer.as_ref()))).await;
    app.state::<crate::PushQueue>().push(app, push);
}

/// The redeem outcome merged over the re-read state.
pub fn outcome(answer: Option<&(u32, Value)>) -> Map<String, Value> {
    let mut out = Map::new();
    match answer {
        None => {
            out.insert("ok".into(), json!(false));
            out.insert("error".into(), json!("unreachable"));
        }
        Some((200, body)) => {
            out.insert("ok".into(), json!(true));
            out.insert("code".into(), json!(text(&body["code"])));
            out.insert("creator".into(), json!(text(&body["name"])));
            out.insert("days".into(), json!(int_or(&body["days"], 3)));
        }
        Some((status, body)) => {
            out.insert("ok".into(), json!(false));
            let reason = text(&body["error"]);
            let reason = if !reason.is_empty() { reason } else if *status == 401 { "unauthorized".into() } else { format!("http_{status}") };
            out.insert("error".into(), json!(reason));
            if !body["code"].is_null() {
                out.insert("code".into(), json!(text(&body["code"])));
            }
        }
    }
    out
}

/// Jsons.intValue: a number's int part, a string that parses, else the fallback.
fn int_or(v: &Value, fallback: i64) -> i64 {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(fallback),
        Value::String(s) => s.parse().unwrap_or(fallback),
        _ => fallback,
    }
}

/// AccountActions.longValue: number, or a string that parses as a double, else 0.
fn long_value(v: &Value) -> i64 {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0),
        Value::String(s) => s.trim().parse::<f64>().map(|f| f as i64).unwrap_or(0),
        _ => 0,
    }
}

/// `kind:uuid32:endsAt`, or None without a uuid or an end time.
pub fn nudge_key(kind: &str, account: Option<&Value>, ends_at: i64) -> Option<String> {
    let uuid = account.and_then(|a| a["uuid"].as_str()).unwrap_or("").replace('-', "").to_lowercase();
    (!uuid.is_empty() && ends_at > 0).then(|| format!("{kind}:{uuid}:{ends_at}"))
}

fn seen_list(app: &AppHandle) -> Vec<String> {
    let raw = app.state::<crate::state::StateHub>().get(&["settings", "creatorTrialNudgesSeen"]).unwrap_or(Value::Null);
    raw.as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect()
}

/// `{ended, ending}`; a nudge with no key reads as seen (one we cannot record would repeat).
pub fn seen(account: &Value, me: &Value, list: &[String]) -> Value {
    let ends_at = long_value(&me["trialEndsAt"]);
    let mut out = Map::new();
    for kind in ["ended", "ending"] {
        let shown = nudge_key(kind, Some(account), ends_at).is_none_or(|k| list.contains(&k));
        out.insert(kind.into(), json!(shown));
    }
    Value::Object(out)
}

/// `markCreatorTrialNudgeSeen`: append, oldest dropped past the cap. None when already there.
pub fn marked(list: &[String], key: &str) -> Option<Vec<String>> {
    if key.trim().is_empty() || list.iter().any(|k| k == key) {
        return None;
    }
    let mut out = list.to_vec();
    out.push(key.to_string());
    let excess = out.len().saturating_sub(NUDGE_CAP);
    out.drain(..excess);
    Some(out)
}

async fn nudged(app: &AppHandle, request: &Value) -> Result<String, String> {
    let kind = text(&request["kind"]);
    if kind != "ended" && kind != "ending" {
        return Ok(json!({ "ok": false, "error": "Unknown nudge." }).to_string());
    }
    let key = nudge_key(&kind, account(app).as_ref(), long_value(&request["endsAt"]));
    if let Some(next) = key.and_then(|k| marked(&seen_list(app), &k)) {
        crate::actions::set(app, &["settings", "creatorTrialNudgesSeen"], json!(next)).await?;
    }
    Ok(json!({ "ok": true }).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_checked_before_any_request() {
        assert!(valid_code("SOUR_1"));
        assert!(!valid_code("A"));
        assert!(!valid_code("has space"));
        assert!(!valid_code(&"A".repeat(21)));
    }

    #[test]
    fn the_redeem_outcome_reads_like_javas() {
        assert_eq!(Value::Object(outcome(None)), json!({ "ok": false, "error": "unreachable" }));
        let good = (200, json!({ "code": "SOUR", "name": "Ari" }));
        assert_eq!(Value::Object(outcome(Some(&good))), json!({ "ok": true, "code": "SOUR", "creator": "Ari", "days": 3 }));
        assert_eq!(Value::Object(outcome(Some(&(401, json!({}))))), json!({ "ok": false, "error": "unauthorized" }));
        assert_eq!(Value::Object(outcome(Some(&(400, json!({ "error": "used", "code": "X" }))))), json!({ "ok": false, "error": "used", "code": "X" }));
        assert_eq!(Value::Object(outcome(Some(&(502, json!({}))))), json!({ "ok": false, "error": "http_502" }));
    }

    #[test]
    fn nudges_are_keyed_per_account_and_trial_and_capped() {
        let acc = json!({ "uuid": "2b3C4D5e-6f70-4182-9a3b-4c5d6e7f8091", "displayName": "x" });
        assert_eq!(nudge_key("ended", Some(&acc), 5).as_deref(), Some("ended:2b3c4d5e6f7041829a3b4c5d6e7f8091:5"));
        assert_eq!(nudge_key("ended", Some(&acc), 0), None);
        let list = vec!["ended:2b3c4d5e6f7041829a3b4c5d6e7f8091:5".to_string()];
        assert_eq!(seen(&acc, &json!({ "trialEndsAt": 5 }), &list), json!({ "ended": true, "ending": false }));
        assert_eq!(seen(&acc, &json!({}), &[]), json!({ "ended": true, "ending": true }));
        let full: Vec<String> = (0..40).map(|i| i.to_string()).collect();
        let next = marked(&full, "new").unwrap();
        assert_eq!((next.len(), next[0].as_str(), next[39].as_str()), (40, "1", "new"));
        assert_eq!(marked(&next, "new"), None);
    }

    #[test]
    fn only_a_member_gets_the_creator_page() {
        assert_eq!(member(Some((200, json!({ "member": { "code": "FINN" } })))), Some(json!({ "code": "FINN" })));
        assert_eq!(member(Some((200, json!({ "member": null, "applications": [] })))), None);
        assert_eq!(member(Some((401, json!({ "error": "unauthorized" })))), None);
        assert_eq!(member(None), None);
    }

    #[test]
    fn the_payload_keeps_javas_key_order() {
        let p = payload("creators", Some(&json!({ "displayName": "Sour" })), Some(&json!({ "trial": "active" })), vec![]);
        let keys: Vec<&String> = p.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["type", "name", "hidden", "me", "mine"]);
        assert_eq!(payload("creators", None, None, vec![]), json!({ "type": "creators", "name": "", "hidden": true, "mine": [] }));
    }

    #[test]
    fn shared_pages() {
        let page = json!({ "member": null, "shared": [{ "code": "TEAM" }] });
        assert_eq!(shared(&Some((200, page.clone()))), vec![json!({ "code": "TEAM" })], "somebody who is not a member still gets the page");
        assert!(shared(&Some((401, page))).is_empty() && shared(&Some((200, json!({ "member": null })))).is_empty() && shared(&None).is_empty());
    }
}
