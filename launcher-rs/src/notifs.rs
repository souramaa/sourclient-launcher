//! The notification centre (notifs.get / act / prefs / badge; backend/src/notifications.js).
//!
//! get / act / prefs answer `{ok:true}` at once and push `{type: notifs, items, unread, prefs}`, or
//! `{type: notifs.error, error}`. `notifs.new` arrives through the Friends stream (friends.rs; it rides the SSE
//! connection Friends owns).
//!
//! notifs.badge is the taskbar button's red number: drawn here (a red disc, "9+" past nine) and set as the
//! main window's overlay icon.

use serde_json::{json, Map, Value};
use std::sync::atomic::{AtomicI64, Ordering};
use tauri::{AppHandle, Manager};

const OPS: [&str; 4] = ["read", "unread", "delete", "clear"];
const PREF_KEYS: [&str; 5] = ["creator", "friend_request", "friend", "announcement", "cards"];

static SHOWN: AtomicI64 = AtomicI64::new(-1);

pub async fn handle(app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    if !crate::accounts::enabled() {
        return None;
    }
    let ok = json!({ "ok": true }).to_string();
    let job = match action {
        "notifs.get" => ("GET", "/notifications".to_string(), None),
        "notifs.act" => {
            let op = request["op"].as_str().unwrap_or("");
            if !OPS.contains(&op) {
                return Some(Ok(json!({ "ok": false, "error": "bad_op" }).to_string()));
            }
            ("POST", format!("/notifications/{op}"), Some(act_body(request)))
        }
        "notifs.prefs" => ("PUT", "/notifications/prefs".to_string(), Some(prefs_body(request))),
        "notifs.badge" => {
            badge(app, request["n"].as_i64().unwrap_or(0).clamp(0, 999));
            return Some(Ok(ok));
        }
        _ => return None,
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let (method, path, body) = job;
        let answer = call(&app, method, &path, body).await;
        app.state::<crate::PushQueue>().push(&app, pushed(answer.as_ref()));
    });
    Some(Ok(ok))
}

/// `{ids:[...]}` when the page sent a list (only well-formed ids, at most 200), else `{all:true}`.
pub fn act_body(request: &Value) -> Value {
    match request["ids"].as_array() {
        Some(raw) => {
            let ids: Vec<&str> = raw.iter().filter_map(Value::as_str).filter(|s| valid_id(s)).take(200).collect();
            json!({ "ids": ids })
        }
        None => json!({ "all": true }),
    }
}

/// `[nb]_[0-9a-f]{12}`.
fn valid_id(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 14 && (b[0] == b'n' || b[0] == b'b') && b[1] == b'_' && b[2..].iter().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c))
}

/// Only the five known switches, and only real booleans.
pub fn prefs_body(request: &Value) -> Value {
    let mut out = Map::new();
    for key in PREF_KEYS {
        if let Some(b) = request["prefs"][key].as_bool() {
            out.insert(key.into(), json!(b));
        }
    }
    Value::Object(out)
}

pub fn pushed(answer: Option<&(u32, Value)>) -> Value {
    match answer {
        Some((200, body)) => json!({ "type": "notifs", "items": body["items"], "unread": body["unread"], "prefs": body["prefs"] }),
        other => json!({ "type": "notifs.error", "error": error_of(other) }),
    }
}

/// Offline when we could not ask, the server's `error`, else `http_<status>`.
pub(crate) fn error_of(answer: Option<&(u32, Value)>) -> String {
    match answer {
        None => "offline".into(),
        Some((status, body)) => {
            let e = match &body["error"] {
                Value::Null => String::new(),
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            if e.trim().is_empty() { format!("http_{status}") } else { e }
        }
    }
}

/// A backend call: (status, body or {}). None = no account, no backend, no session, network. A 401
/// drops the cached session so the next call mints a fresh one.
pub(crate) async fn call(app: &AppHandle, method: &str, path: &str, body: Option<Value>) -> Option<(u32, Value)> {
    let hub = app.state::<crate::state::StateHub>();
    let accounts = hub.get(&["accounts"]).unwrap_or(Value::Null);
    let active = hub.get(&["activeAccountId"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    if crate::accounts::active_account(&accounts, &active).is_none() {
        slog!("[notifs] {method} {path}: no active account");
        return None;
    }
    if crate::exports::backend_base_url(&hub.get(&["settings"]).unwrap_or(Value::Null)).is_empty() {
        slog!("[notifs] {method} {path}: no backend configured");
        return None;
    }
    let Some(cf) = crate::curseforge::session(app).await else {
        slog!("[notifs] {method} {path}: no backend session");
        return None;
    };
    let url = format!("{}{path}", cf.base);
    let header = crate::curseforge::bearer_header(&cf);
    let json = body.unwrap_or_else(|| json!({})).to_string();
    let method = method.to_string();
    let (status, text) = tauri::async_runtime::spawn_blocking(move || {
        let client = crate::http::Client::new()?;
        let payload = (method != "GET").then_some(json.as_bytes());
        client.exchange(&method, &url, Some(&header), payload)
    })
    .await
    .ok()?
    .map_err(|e| slog!("[notifs] {path}: {e}"))
    .ok()?;
    if status == 401 {
        let _ = crate::curseforge::session_ask(app, true).await;
    }
    let parsed = serde_json::from_str::<Value>(&text).ok().filter(Value::is_object).unwrap_or_else(|| json!({}));
    Some((status, parsed))
}

fn badge(app: &AppHandle, count: i64) {
    if SHOWN.swap(count, Ordering::SeqCst) == count {
        return;
    }
    let Some(window) = app.get_webview_window("main") else { return };
    let icon = (count > 0).then(|| tauri::image::Image::new_owned(draw(count), SIZE, SIZE));
    // Windows: the taskbar overlay. Linux: the launcher-entry count (Unity/KDE/Dash to Dock read it).
    #[cfg(windows)]
    let set = window.set_overlay_icon(icon);
    #[cfg(not(windows))]
    let set = {
        let _ = icon;
        window.set_badge_count((count > 0).then_some(count))
    };
    if let Err(e) = set {
        crate::slog!("[notifs] badge {count}: {e}");
    }
}

const SIZE: u32 = 32;

/// 5x7 digits plus '+', one row per byte, high bit = left.
const GLYPHS: [(char, [u8; 7]); 11] = [
    ('0', [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E]),
    ('1', [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E]),
    ('2', [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F]),
    ('3', [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E]),
    ('4', [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02]),
    ('5', [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E]),
    ('6', [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E]),
    ('7', [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08]),
    ('8', [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E]),
    ('9', [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C]),
    ('+', [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00]),
];

/// Badge height inside the 32px overlay. Windows stretches the overlay over the corner of the taskbar icon, so a
/// disc filling all 32 px sat on most of the logo; this one takes the bottom-right
/// ~60% and leaves the rest transparent.
const BADGE: u32 = 20;

/// A #E53E3E disc (a pill for "9+") in the bottom-right corner, anti-aliased edge, white
/// bold-ish text, "9+" past nine. RGBA.
pub fn draw(count: i64) -> Vec<u8> {
    let text = if count > 9 { "9+".to_string() } else { count.to_string() };
    let scale: u32 = 2;
    let mut px = vec![0u8; (SIZE * SIZE * 4) as usize];
    // Each glyph is 5 wide plus 1 gap; drawn one pixel thicker horizontally for weight.
    let width = text.len() as u32 * 6 * scale - scale + 1;
    let bw = (width + 6).max(BADGE).min(SIZE);
    let (bx, by) = (SIZE - bw, SIZE - BADGE);
    // a capsule: distance to the segment between the two end-cap centres, radius BADGE/2
    let r = BADGE as f32 / 2.0;
    let (cy, x0, x1) = (by as f32 + r, bx as f32 + r, (bx + bw) as f32 - r);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let d = ((fx - fx.clamp(x0, x1)).powi(2) + (fy - cy).powi(2)).sqrt();
            let a = (r - d + 0.5).clamp(0.0, 1.0);
            let i = ((y * SIZE + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&[0xE5, 0x3E, 0x3E, (a * 255.0) as u8]);
        }
    }
    let (mut ox, oy) = (bx + (bw - width) / 2, by + (BADGE - 7 * scale) / 2);
    for ch in text.chars() {
        let rows = GLYPHS.iter().find(|(g, _)| *g == ch).map(|(_, r)| *r).unwrap_or([0; 7]);
        for (ry, row) in rows.iter().enumerate() {
            for rx in 0..5u32 {
                if row & (0x10 >> rx) == 0 {
                    continue;
                }
                for dy in 0..scale {
                    for dx in 0..=scale {
                        let (x, y) = (ox + rx * scale + dx, oy + ry as u32 * scale + dy);
                        if x < SIZE && y < SIZE {
                            let i = ((y * SIZE + x) * 4) as usize;
                            px[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
                        }
                    }
                }
            }
        }
        ox += 6 * scale;
    }
    px
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn act_keeps_only_real_ids_and_no_list_means_all() {
        let b = act_body(&json!({ "op": "read", "ids": ["n_0123456789ab", "bad", "b_ffffffffffff", 5] }));
        assert_eq!(b, json!({ "ids": ["n_0123456789ab", "b_ffffffffffff"] }));
        assert_eq!(act_body(&json!({ "op": "clear" })), json!({ "all": true }));
        assert_eq!(act_body(&json!({ "ids": [] })), json!({ "ids": [] }));
    }

    #[test]
    fn prefs_send_only_known_booleans() {
        let b = prefs_body(&json!({ "prefs": { "friend": false, "cards": true, "evil": true, "creator": "yes" } }));
        assert_eq!(b, json!({ "friend": false, "cards": true }));
    }

    #[test]
    fn answers_become_javas_pushes() {
        let ok = (200, json!({ "items": [], "unread": 0, "prefs": { "cards": true } }));
        assert_eq!(pushed(Some(&ok)), json!({ "type": "notifs", "items": [], "unread": 0, "prefs": { "cards": true } }));
        assert_eq!(pushed(None), json!({ "type": "notifs.error", "error": "offline" }));
        assert_eq!(pushed(Some(&(500, json!({})))), json!({ "type": "notifs.error", "error": "http_500" }));
        assert_eq!(pushed(Some(&(400, json!({ "error": "nope" })))), json!({ "type": "notifs.error", "error": "nope" }));
    }

    #[test]
    fn the_badge_is_a_red_disc_with_white_text() {
        for n in [1, 7, 42] {
            let px = draw(n);
            assert_eq!(px.len(), 32 * 32 * 4);
            let at = |x: usize, y: usize| &px[(y * 32 + x) * 4..(y * 32 + x) * 4 + 4];
            assert_eq!(at(0, 0)[3], 0, "corner outside the disc");
            assert_eq!(at(4, 4)[3], 0, "top-left of the overlay stays clear so the logo shows");
            assert_eq!(at(31, 13)[3], 0, "top of the badge is below row 12");
            assert_eq!(at(22, 13), [0xE5, 0x3E, 0x3E, 255]);
            assert!(px.chunks(4).filter(|p| p == &[255, 255, 255, 255]).count() > 20, "text drawn for {n}");
        }
    }
}
