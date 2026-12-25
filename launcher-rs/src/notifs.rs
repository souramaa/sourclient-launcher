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

/// Badge size inside the 32px overlay. Windows shrinks the overlay to the small-icon size (16 px at 100%) and lays it
/// over the corner of the taskbar icon. A disc filling all 32 px sat on most of the logo;
/// the 20 px one that replaced it came out ~10 px on screen with a 5x7 pixel font squashed to mush. This
/// one is a plain 24 px disc, bottom-right, and its digits are thick strokes so
/// they survive the shrink.
const BADGE: f32 = 24.0;
const RED: [f32; 3] = [229.0, 62.0, 62.0];

/// A digit's strokes as polylines on its centreline, in a box `w` wide and 1 tall, y down. 6 and 9 have a bowl
/// that fills half the height and a curved tail.
fn glyph(ch: char, w: f32) -> Vec<Vec<(f32, f32)>> {
    // y-down arc: angle 0 = right, 90 = top
    let arc = |cx: f32, cy: f32, rx: f32, ry: f32, a0: f32, a1: f32| -> Vec<(f32, f32)> {
        let n = 24;
        (0..=n).map(|i| { let a = (a0 + (a1 - a0) * i as f32 / n as f32).to_radians(); (cx + rx * a.cos(), cy - ry * a.sin()) }).collect()
    };
    let h = w / 2.0;
    let nine = |flip: bool| {
        let mut tail = vec![(w, 0.34), (w, 0.62)];
        tail.extend(arc(h, 0.62, h, 0.38, 0.0, -110.0));
        let v = vec![arc(h, 0.34, h, 0.34, 0.0, 360.0), tail];
        if flip { v.into_iter().map(|l| l.into_iter().map(|(x, y)| (w - x, 1.0 - y)).collect()).collect() } else { v }
    };
    match ch {
        '0' => vec![arc(h, 0.5, h, 0.5, 0.0, 360.0)],
        '1' => vec![vec![(0.13 * w / 0.6, 0.22), (0.36 * w / 0.6, 0.0), (0.36 * w / 0.6, 1.0)]],
        '2' => {
            let mut v = arc(h, 0.28, h, 0.28, 160.0, -30.0);
            v.extend([(0.0, 1.0), (w, 1.0)]);
            vec![v]
        }
        '3' => vec![arc(h, 0.26, w * 0.45, 0.26, 155.0, -90.0), arc(h, 0.73, h, 0.27, 90.0, -155.0)],
        '4' => vec![vec![(w * 0.77, 1.0), (w * 0.77, 0.0), (0.0, 0.7), (w, 0.7)]],
        '5' => {
            let mut v = vec![(w * 0.93, 0.0), (w * 0.13, 0.0), (w * 0.07, 0.47)];
            v.extend(arc(w * 0.48, 0.69, w * 0.52, 0.31, 125.0, -150.0));
            vec![v]
        }
        '6' => nine(true),
        '7' => vec![vec![(0.0, 0.0), (w, 0.0), (w * 0.33, 1.0)]],
        '8' => vec![arc(h, 0.25, w * 0.42, 0.25, 0.0, 360.0), arc(h, 0.73, h, 0.27, 0.0, 360.0)],
        '9' => nine(false),
        '+' => vec![vec![(h, 0.18), (h, 0.82)], vec![(0.0, 0.5), (w, 0.5)]],
        _ => vec![],
    }
}

fn seg_dist(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx * dx + dy * dy;
    let t = if len == 0.0 { 0.0 } else { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len).clamp(0.0, 1.0) };
    ((p.0 - a.0 - t * dx).powi(2) + (p.1 - a.1 - t * dy).powi(2)).sqrt()
}

/// A red disc (a pill for "9+"), bottom-right of a 32x32 RGBA overlay,
/// white stroked digits, "9+" past nine. Every pixel is 4x4 supersampled, so edges and strokes stay smooth when
/// Windows shrinks it.
pub fn draw(count: i64) -> Vec<u8> {
    let text: Vec<char> = if count > 9 { "9+".chars().collect() } else { count.to_string().chars().collect() };
    let size = SIZE as f32;
    // glyph height, stroke width, width/height ratio, gap - tuned by eye at 32/24/16 px
    let (th, sw, wr, gap) = if text.len() > 1 { (11.5f32, 2.3f32, 0.62f32, 1.6f32) } else { (14.0f32, 2.6f32, 0.66f32, 2.4f32) };
    let gw = wr * th;
    let tw = text.len() as f32 * gw + (text.len() as f32 - 1.0) * gap;
    let r = BADGE / 2.0;
    let bw = (tw + sw + 9.0).max(BADGE).min(size); // pill body width
    let (x1, cy) = (size - r, size - r); // right cap centre and the badge's middle row
    let x0 = x1 - (bw - BADGE);
    let mid = (x0 + x1) / 2.0;
    // strokes in pixel space
    let mut strokes: Vec<((f32, f32), (f32, f32))> = Vec::new();
    for (i, ch) in text.iter().enumerate() {
        let left = mid - tw / 2.0 + i as f32 * (gw + gap);
        let top = cy - th / 2.0;
        let k = (th - sw) / th; // keep the stroke's outer edge inside the glyph box
        let map = |(x, y): (f32, f32)| (left + sw / 2.0 + x / wr * (gw - sw), top + sw / 2.0 + y * th * k);
        for line in glyph(*ch, wr) {
            for w in line.windows(2) {
                strokes.push((map(w[0]), map(w[1])));
            }
        }
    }
    let half = sw / 2.0;
    let mut px = vec![0u8; (SIZE * SIZE * 4) as usize];
    const N: u32 = 4;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let mut acc = [0f32; 4]; // premultiplied
            for sy in 0..N {
                for sx in 0..N {
                    let p = (x as f32 + (sx as f32 + 0.5) / N as f32, y as f32 + (sy as f32 + 0.5) / N as f32);
                    let d = ((p.0 - p.0.clamp(x0, x1)).powi(2) + (p.1 - cy).powi(2)).sqrt();
                    let (c, a) = if d > r {
                        continue;
                    } else if strokes.iter().any(|&(a, b)| seg_dist(p, a, b) <= half) {
                        ([255.0; 3], 1.0)
                    } else {
                        (RED, 1.0)
                    };
                    for k in 0..3 {
                        acc[k] += c[k] * a;
                    }
                    acc[3] += a;
                }
            }
            let n = (N * N) as f32;
            let a = acc[3] / n;
            if a > 0.0 {
                let i = ((y * SIZE + x) * 4) as usize;
                for k in 0..3 {
                    px[i + k] = (acc[k] / acc[3]).round().clamp(0.0, 255.0) as u8;
                }
                px[i + 3] = (a * 255.0).round() as u8;
            }
        }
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
            assert_eq!(at(3, 3)[3], 0, "top-left of the overlay stays clear so the logo shows");
            assert_eq!(at(31, 4)[3], 0, "top of the badge is below row 4");
            assert_eq!(at(18, 10), [0xE5, 0x3E, 0x3E, 255], "red body for {n}");
            assert!(px.chunks(4).filter(|p| p == &[255, 255, 255, 255]).count() > 20, "text drawn for {n}");
        }
    }

    /// `BADGE_DUMP=<dir> cargo test notifs -- --ignored` writes badge-N.png for a look by eye.
    #[test]
    #[ignore]
    fn dump_badges() {
        let dir = std::env::var("BADGE_DUMP").expect("BADGE_DUMP");
        for n in [1, 7, 9, 42] {
            let f = std::fs::File::create(format!("{dir}/badge-{n}.png")).unwrap();
            let mut e = png::Encoder::new(f, SIZE, SIZE);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&draw(n)).unwrap();
        }
    }
}
