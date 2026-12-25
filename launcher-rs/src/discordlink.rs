//! Link Discord. It starts in Discord: `/link
//! <minecraft name>` puts a notification in this account's launcher (`sour:link-<id>`), clicking it opens a popup
//! naming the Discord account, and the code the bot gave that person goes in there. Settings > Account shows the
//! link once there is one.
//!
//! All answer `{ok:true}` at once and push:
//! - `discord.link.status`          -> GET /me/discord -> `{type: discord.link, ok, linked, discordName, discordUser}`
//! - `discord.link.remove`          -> DELETE /me/discord -> the same push
//! - `discord.link.request {id}`    -> GET /me/discord/request/<id> -> `{type: discord.link.request, id, ok, discordName, discordUser, expiresIn}`
//! - `discord.link.confirm {id, code}` -> POST /me/discord/confirm -> `{type: discord.link.confirm, id, ok, linked, discordName, discordUser}`
//! - `discord.link.dismiss {id}`    -> POST /me/discord/dismiss, no push
//!
//! A failure pushes the same type with `ok: false` and `error` (`offline`, the backend's own code, or `http_<n>`),
//! and `left` (tries) after a wrong code.

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

pub async fn handle(app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    if !crate::accounts::enabled() {
        return None;
    }
    let id = request["id"].as_str().unwrap_or("").to_string();
    let (method, path, body, kind) = match action {
        "discord.link.status" => ("GET", "/me/discord".to_string(), None, "discord.link"),
        "discord.link.remove" => ("DELETE", "/me/discord".to_string(), None, "discord.link"),
        "discord.link.request" | "discord.link.confirm" | "discord.link.dismiss" if !valid_id(&id) => {
            return Some(Ok(json!({ "ok": false, "error": "bad_id" }).to_string()));
        }
        "discord.link.request" => ("GET", format!("/me/discord/request/{id}"), None, "discord.link.request"),
        "discord.link.confirm" => {
            let code: String = request["code"].as_str().unwrap_or("").chars().take(32).collect();
            ("POST", "/me/discord/confirm".to_string(), Some(json!({ "id": id, "code": code })), "discord.link.confirm")
        }
        "discord.link.dismiss" => ("POST", "/me/discord/dismiss".to_string(), Some(json!({ "id": id })), ""),
        _ => return None,
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let answer = crate::notifs::call(&app, method, &path, body).await;
        if !kind.is_empty() {
            app.state::<crate::PushQueue>().push(&app, pushed(kind, &id, answer.as_ref()));
        }
    });
    Some(Ok(json!({ "ok": true }).to_string()))
}

/// A request id, `[0-9a-f]{12}`: it goes into a path.
fn valid_id(s: &str) -> bool {
    s.len() == 12 && s.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

/// The push for one backend answer: only the fields the page reads, never the whole body.
pub fn pushed(kind: &str, id: &str, answer: Option<&(u32, Value)>) -> Value {
    let mut out = match answer {
        Some((200, body)) => {
            let mut o = json!({ "type": kind, "ok": true, "discordName": body["discordName"].as_str(), "discordUser": body["discordUser"].as_str() });
            if kind == "discord.link.request" {
                o["expiresIn"] = json!(body["expiresIn"].as_i64().unwrap_or(600));
            } else {
                o["linked"] = json!(body["linked"].as_bool().unwrap_or(false));
            }
            o
        }
        other => {
            let mut o = json!({ "type": kind, "ok": false, "error": crate::notifs::error_of(other) });
            if let Some(left) = other.and_then(|(_, b)| b["left"].as_i64()) {
                o["left"] = json!(left);
            }
            o
        }
    };
    if !id.is_empty() {
        out["id"] = json!(id);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0123456789ab";

    #[test]
    fn status_push_linked_and_not() {
        assert_eq!(pushed("discord.link", "", Some(&(200, json!({ "linked": true, "discordId": "1", "discordName": "Pixelfox", "discordUser": "pixelfox" })))),
                   json!({ "type": "discord.link", "ok": true, "linked": true, "discordName": "Pixelfox", "discordUser": "pixelfox" }));
        assert_eq!(pushed("discord.link", "", Some(&(200, json!({ "linked": false })))),
                   json!({ "type": "discord.link", "ok": true, "linked": false, "discordName": null, "discordUser": null }));
    }

    #[test]
    fn request_and_confirm_carry_their_id() {
        assert_eq!(pushed("discord.link.request", ID, Some(&(200, json!({ "id": ID, "discordName": "Pixelfox", "discordUser": "pixelfox", "expiresIn": 540 })))),
                   json!({ "type": "discord.link.request", "ok": true, "id": ID, "discordName": "Pixelfox", "discordUser": "pixelfox", "expiresIn": 540 }));
        assert_eq!(pushed("discord.link.confirm", ID, Some(&(400, json!({ "error": "wrong_code", "left": 3 })))),
                   json!({ "type": "discord.link.confirm", "ok": false, "id": ID, "error": "wrong_code", "left": 3 }));
        assert_eq!(pushed("discord.link.request", ID, Some(&(404, json!({ "error": "expired" })))),
                   json!({ "type": "discord.link.request", "ok": false, "id": ID, "error": "expired" }));
    }

    #[test]
    fn failures_name_the_reason() {
        assert_eq!(pushed("discord.link", "", None), json!({ "type": "discord.link", "ok": false, "error": "offline" }));
        assert_eq!(pushed("discord.link.confirm", ID, Some(&(502, json!({}))))["error"], json!("http_502"));
    }

    #[test]
    fn only_a_request_id_reaches_the_path() {
        assert!(valid_id(ID));
        for bad in ["", "0123456789a", "0123456789AB", "../../me/abc", "0123456789abc"] {
            assert!(!valid_id(bad), "{bad}");
        }
    }
}
