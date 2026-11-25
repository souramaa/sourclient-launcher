//! The title bar's Report button: `report.categories` and `report.submit`, sent to the backend. The page shows
//! every message as it is.

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

/// What a report may be filed under.
pub const CATEGORIES: [(&str, &str); 1] = [("cape", "Custom cape content")];

pub async fn handle(app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    if !crate::accounts::enabled() {
        return None;
    }
    Some(Ok(match action {
        "report.categories" => {
            let rows: Vec<Value> = CATEGORIES.iter().map(|(id, label)| json!({ "id": id, "label": label })).collect();
            json!({ "ok": true, "categories": rows }).to_string()
        }
        "report.submit" => match submit(app, request).await {
            Ok(message) => json!({ "ok": true, "message": message }).to_string(),
            Err(message) => json!({ "ok": false, "error": message }).to_string(),
        },
        _ => return None,
    }))
}

async fn submit(app: &AppHandle, request: &Value) -> Result<String, String> {
    let hub = app.state::<crate::state::StateHub>();
    let accounts = hub.get(&["accounts"]).unwrap_or(Value::Null);
    let active = hub.get(&["activeAccountId"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    let account = crate::accounts::active_account(&accounts, &active).cloned().ok_or("Sign in before reporting someone.")?;
    let settings = hub.get(&["settings"]).unwrap_or(Value::Null);
    if crate::exports::backend_base_url(&settings).is_empty() {
        return Err("Reporting needs the Sour backend, which is not configured.".into());
    }
    let target = crate::jjson::java_trim(request["name"].as_str().unwrap_or("")).to_string();
    if !crate::privacy::valid_name(&target) {
        return Err("That is not a valid Minecraft username.".into());
    }
    let cf = crate::curseforge::session(app).await.ok_or("Sign in first \u{2014} a report has to be attributable.")?;
    let body = json!({
        "targetName": target,
        "byName": account["displayName"].as_str().unwrap_or(""),
        "category": request["category"].as_str().unwrap_or(""),
        "notes": request["notes"].as_str().unwrap_or(""),
    })
    .to_string();
    let url = format!("{}/reports", cf.base);
    let header = crate::curseforge::bearer_header(&cf);
    let reply = tauri::async_runtime::spawn_blocking(move || crate::http::Client::new()?.exchange("POST", &url, Some(&header), Some(body.as_bytes())))
        .await
        .map_err(|e| e.to_string())
        .and_then(|r| r);
    match reply {
        Ok((code, text)) => outcome(code, &text, &target),
        Err(e) => {
            crate::slog!("[report] failed: {e}");
            Err("Could not reach the report server.".into())
        }
    }
}

/// The message for the backend's answer (a bare 404 is a missing ROUTE, not a missing player).
pub fn outcome(code: u32, body: &str, target: &str) -> Result<String, String> {
    if code == 200 {
        return Ok(if body.contains("\"duplicate\":true") {
            format!("You have already reported {target} for that. It is on file.")
        } else {
            "Report sent. Thank you.".into()
        });
    }
    crate::slog!("[report] -> {code}");
    Err(match code {
        404 if body.contains("no_such_player") => format!("No Minecraft account called \"{target}\"."),
        404 => "This server cannot take reports yet. Nothing is wrong with the name you typed.".into(),
        429 => "You have sent a lot of reports recently. Try again later.".into(),
        401 | 403 => "Your session is not valid any more. Sign in again and retry.".into(),
        400 if body.contains("cannot_report_self") => "You cannot report yourself.".into(),
        400 if body.contains("bad_category") => "That reason is not one this server accepts.".into(),
        400 if body.contains("bad_target") => "That is not a valid Minecraft username.".into(),
        _ => format!("The report server refused it ({code})."),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outcomes_use_javas_wording() {
        assert_eq!(outcome(200, "{\"ok\":true}", "Bob"), Ok("Report sent. Thank you.".into()));
        assert_eq!(outcome(200, "{\"duplicate\":true}", "Bob"), Ok("You have already reported Bob for that. It is on file.".into()));
        assert_eq!(outcome(404, "{\"error\":\"no_such_player\"}", "Bob"), Err("No Minecraft account called \"Bob\".".into()));
        assert_eq!(outcome(404, "Cannot POST /reports", "Bob"), Err("This server cannot take reports yet. Nothing is wrong with the name you typed.".into()));
        assert_eq!(outcome(400, "{\"error\":\"cannot_report_self\"}", "Bob"), Err("You cannot report yourself.".into()));
        assert_eq!(outcome(403, "", "Bob"), Err("Your session is not valid any more. Sign in again and retry.".into()));
        assert_eq!(outcome(500, "", "Bob"), Err("The report server refused it (500).".into()));
    }
}
