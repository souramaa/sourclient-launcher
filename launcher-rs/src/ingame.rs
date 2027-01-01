//! What the launcher does for a game WHILE it runs. One thread per game, one task at a time: `entitlements.json`
//! is written tmp+rename and two writers racing would hand the game's file watch a torn read.
//!
//! | task                      | first / every |
//! |---------------------------|---------------|
//! | in-game account switch    | 1 s / 1 s     |
//! | accessory wear / fit      | 3 s / 2 s     |
//! | logo mark                 | 5 s / 10 s    |
//! | entitlements + catalogue  | 20 s / 20 s   |
//! | build limits              | 30 s / 30 s   |
//! | cape republish            | 2 s / 2 s     |
//! | heartbeat                 | 5 min / 5 min |
//!
//! The cape republish means a cloak picked in game gets past "Checking your image" without waiting for the next
//! launch. The in-game "Add account" request (a Microsoft sign-in) is picked up every 2 s and handed to
//! signflow.rs. A stale Microsoft session is refreshed through launchsession.rs's `freshen`.
//! Every line goes to backend.log. No token is ever logged.

use crate::bsession::{backend_log, normalize_uuid, valid_name};
use crate::handshake::{Outcome, Request};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager};

pub fn enabled() -> bool {
    std::env::var("SOUR_RUST_POLLERS").as_deref() == Ok("1")
}

/// uuid -> the mark last published. Process-wide, so it outlives one game.
static PUBLISHED_MARK: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

/// `COSMETIC_ID_RE`: `^[a-z0-9_]{1,64}$`.
pub fn cosmetic_id(s: &str) -> bool {
    (1..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// Who a poll is for: the uuid, the name, and the Microsoft token the handshake needs.
#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub uuid: String,
    pub name: String,
    /// The launcher's id; None for an account added in game this session.
    pub id: Option<String>,
    /// For an in-game account only: its token from the marker (the launcher has none for it).
    pub marker_token: Option<String>,
}

/// The in-game switch marker's account when it names someone other than the launch account -
/// one the launcher knows, else a transient one built from the marker (name, uuid, token) - otherwise the launch
/// account. Any oddity = the launch account.
pub fn effective(marker: Option<&str>, accounts: &Value, launch: &Player) -> Player {
    let Some(raw) = marker else { return launch.clone() };
    let Ok(fields) = serde_json::from_str::<Value>(raw) else { return launch.clone() };
    let Some(uuid) = normalize_uuid(&text(&fields["uuid"])) else { return launch.clone() };
    if uuid == launch.uuid {
        return launch.clone();
    }
    if let Some(known) = accounts.as_array().into_iter().flatten().find(|a| normalize_uuid(&text(&a["uuid"])).as_deref() == Some(uuid.as_str())) {
        return Player { uuid, name: text(&known["displayName"]), id: Some(text(&known["id"])), marker_token: None };
    }
    // The game seals the token it writes (gamekey.rs); an older game's plaintext passes through.
    let (name, token) = (text(&fields["name"]), crate::gamekey::open(&text(&fields["token"])));
    if name.trim().is_empty() || token.trim().is_empty() || !valid_name(&name) {
        return launch.clone();
    }
    Player { uuid, name, id: None, marker_token: Some(token) }
}

/// The accessory poll's body for one slot: (path, json) of each POST it makes, in order.
pub fn accessory_posts(kind: &str, change: &Value) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    if !cosmetic_id(kind) {
        return out;
    }
    if let Some(item) = change.get("item") {
        let item = jtext(item).trim().to_string();
        if item.is_empty() || cosmetic_id(&item) {
            let value = if item.is_empty() { "null".to_string() } else { format!("\"{item}\"") };
            out.push(("equip", format!("{{\"type\":\"{kind}\",\"itemId\":{value}}}")));
        }
    }
    if let Some(fit) = change.get("fit") {
        let fit = jtext(fit).trim().to_string();
        let body = if fit == "reset" {
            Some("null".to_string())
        } else {
            let v: Vec<&str> = fit.split(',').collect();
            if v.len() < 4 {
                None
            } else {
                let mut n = [0f64; 5];
                let mut ok = true;
                for (i, part) in v.iter().take(5).enumerate() {
                    match part.trim().parse::<f64>() {
                        Ok(x) => n[i] = x,
                        Err(_) => ok = false,
                    }
                }
                ok.then(|| format!("{{\"s\":{:.3},\"x\":{:.3},\"y\":{:.3},\"z\":{:.3},\"w\":{}}}", n[0], n[1], n[2], n[3], if n[4] > 0.5 { 1 } else { 0 }))
            }
        };
        if let Some(body) = body {
            out.push(("fit", format!("{{\"type\":\"{kind}\",\"fit\":{body}}}")));
        }
    }
    out
}

/// A string as itself, anything else by its JSON text, null as "".
fn jtext(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// When each account last picked its mark in the launcher: a request the game left before that is old news, and
/// would otherwise put the previous mark back at the next start.
fn mark_picks(data_dir: &Path) -> PathBuf {
    data_dir.join("mark-picks.json")
}

pub fn picked_mark_here(data_dir: &Path, uuid: &str) {
    let file = mark_picks(data_dir);
    let mut all = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(Value::is_object).unwrap_or_else(|| serde_json::json!({}));
    let key = normalize_uuid(uuid).unwrap_or_else(|| uuid.to_string());
    all[key.as_str()] = serde_json::json!(chrono::Utc::now().timestamp_millis());
    if let Err(e) = write_if_changed(&file, &all.to_string()) {
        crate::slog!("[marks] {}: {e}", file.display());
    }
    // The same mark picked in game afterwards is a change again.
    PUBLISHED_MARK.lock().unwrap().get_or_insert_with(HashMap::new).retain(|k, _| normalize_uuid(k).unwrap_or_else(|| k.clone()) != key);
}

fn older_than_launcher_pick(data_dir: &Path, uuid: &str, request: &str) -> bool {
    let read = |t: String| serde_json::from_str::<Value>(&t).ok();
    let picked = std::fs::read_to_string(mark_picks(data_dir)).ok().and_then(read).and_then(|v| v[normalize_uuid(uuid).unwrap_or_else(|| uuid.to_string())].as_i64()).unwrap_or(0);
    picked > 0 && read(request.to_string()).and_then(|v| v["updatedAt"].as_i64()).unwrap_or(0) <= picked
}

/// `pollNameColor`'s reading of `name-color.json`: Some(colorId, "" = the standing mark) or None (torn, bad id).
pub fn mark_request(raw: &str) -> Option<String> {
    let fields: Value = serde_json::from_str(raw).ok()?;
    let raw = fields.get("colorId")?;
    let id = jtext(raw).trim().to_lowercase();
    (id.is_empty() || cosmetic_id(&id)).then_some(id)
}

/// The heartbeat's body: the launcher's own total (account-filtered) and the first session start, each omitted
/// when there is nothing to say.
/// `device` names the PC's session log, so the backend can add PCs together (playtime::device_id).
pub fn heartbeat_body(minutes: i64, total: Option<i64>, first_session: Option<i64>, device: Option<&str>) -> String {
    let first = first_session.filter(|f| *f > 0).map(|f| format!(",\"firstSessionAt\":{f}")).unwrap_or_default();
    match total {
        Some(total) => {
            let device = device.map(|d| format!(",\"device\":\"{d}\"")).unwrap_or_default();
            format!("{{\"minutes\":{minutes},\"totalMinutes\":{total}{first}{device}}}")
        }
        None => format!("{{\"minutes\":{minutes}{first}}}"),
    }
}

/// Does `backend-session.json` already say this uuid and (opened) token?
fn same_session(now: Option<&str>, uuid: &str, token: &str, open: impl Fn(&str) -> String) -> bool {
    let Some(fields) = now.and_then(|raw| serde_json::from_str::<Value>(raw).ok()) else { return false };
    text(&fields["uuid"]) == uuid && !token.is_empty() && open(&text(&fields["token"])) == token
}

/// Write `body` to `target` through `<name>.tmp` + rename, skipping an unchanged file (the game's file watch).
fn write_if_changed(target: &Path, body: &str) -> std::io::Result<bool> {
    if std::fs::read_to_string(target).map(|now| now == body).unwrap_or(false) {
        return Ok(false);
    }
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = target.with_file_name(format!("{}.tmp", target.file_name().and_then(|n| n.to_str()).unwrap_or("file")));
    std::fs::write(&tmp, body)?;
    std::fs::rename(&tmp, target)?;
    Ok(true)
}

struct Poller {
    app: AppHandle,
    instance: PathBuf,
    data_dir: String,
    launch: Player,
    /// mtime:size of the switch marker; None until the first sample (a baseline, never a switch).
    marker_stamp: Option<String>,
    /// `cloak_stamp` of what was last offered; None until the first sample (the launch publish covered it).
    cape_stamp: Option<String>,
    /// ETag of the catalog.json this poller last wrote. Sent as If-None-Match so an unchanged catalogue is a 304
    /// with no body: the 20 s entitlements poll used to download the whole 2.5 MB catalogue every time
    /// (WinHTTP asks for no gzip, so that was ~450 MB an hour of play).
    catalog_etag: Option<String>,
    log: Vec<String>,
}

impl Poller {
    fn sourclient(&self, file: &str) -> PathBuf {
        self.instance.join("sourclient").join(file)
    }

    fn base(&self) -> String {
        crate::cloak::base_url(&self.app)
    }

    fn flush(&mut self) {
        if !self.log.is_empty() {
            backend_log(&self.data_dir, &std::mem::take(&mut self.log));
        }
    }

    fn player(&self) -> Player {
        let marker = std::fs::read_to_string(self.sourclient("active-account.json")).ok();
        let accounts = self.app.state::<crate::state::StateHub>().get(&["accounts"]).unwrap_or(Value::Null);
        effective(marker.as_deref(), &accounts, &self.launch)
    }

    /// A bearer for `who` (a stale session refreshed first), or None (already logged).
    fn bearer(&mut self, base: &str, who: &Player) -> Option<String> {
        let (name, access) = match &who.marker_token {
            Some(token) => (who.name.clone(), token.clone()),
            None => {
                let accounts = self.app.state::<crate::state::StateHub>().get(&["accounts"]).unwrap_or(Value::Null);
                let known = accounts.as_array().into_iter().flatten().find(|a| normalize_uuid(&text(&a["uuid"])).as_deref() == Some(who.uuid.as_str())).cloned();
                match known {
                    Some(acc) if crate::session::is_stale(&acc, now_ms()) => crate::launchsession::freshen(&self.app, &acc),
                    Some(acc) => {
                        let token = if crate::session::has_valid_access_token(&acc, now_ms()) { crate::dpapi::reveal(&text(&acc["accessToken"])) } else { String::new() };
                        (text(&acc["displayName"]), token)
                    }
                    None => (who.name.clone(), String::new()),
                }
            }
        };
        if !valid_name(&name) {
            return None;
        }
        let req = Request { base, uuid: &who.uuid, name: &name, access_token: &access };
        let mut lines = Vec::new();
        let outcome = crate::bsession::session_for(&self.app, &req, false, &mut lines);
        self.log.extend(lines);
        match outcome {
            Outcome::Ok { token, .. } => Some(token),
            _ => None,
        }
    }

    fn client(&mut self) -> Option<crate::http::Client> {
        match crate::http::Client::new() {
            Ok(c) => Some(c),
            Err(e) => {
                self.log.push(format!("backend call failed: {e}"));
                None
            }
        }
    }

    fn post(&mut self, url: &str, body: &str, token: &str) -> Result<(u32, String), String> {
        let client = self.client().ok_or("no HTTP client")?;
        let header = format!("Content-Type: application/json\r\nAuthorization: Bearer {token}");
        client.exchange("POST", url, Some(&header), Some(body.as_bytes()))
    }

    /// Mirror GET /entitlements/<uuid> into the instance; the launcher's own caches are told either way.
    fn sync_entitlements(&mut self, base: &str, token: &str, uuid: &str, prefetch: bool) {
        let Some(client) = self.client() else { return };
        let header = format!("Authorization: Bearer {token}");
        let body = match client.exchange("GET", &format!("{base}/entitlements/{uuid}"), Some(&header), None) {
            Ok((200, body)) => body,
            Ok((status, _)) => {
                self.log.push(format!("entitlements fetch -> {status} (keeping existing file)"));
                return self.tell_java(uuid, None, prefetch);
            }
            Err(e) => {
                self.log.push(format!("entitlements sync failed: {e}"));
                return self.tell_java(uuid, None, prefetch);
            }
        };
        self.tell_java(uuid, Some(&body), prefetch);
        let target = self.sourclient("entitlements.json");
        match write_if_changed(&target, &body) {
            Ok(true) => self.log.push(format!("entitlements synced -> {}", target.display())),
            Ok(false) => {}
            Err(e) => self.log.push(format!("entitlements sync failed: {e}")),
        }
    }

    fn tell_java(&mut self, uuid: &str, body: Option<&str>, prefetch: bool) {
        if let Some(body) = body {
            crate::meinfo::remember_entitlements(&self.app, uuid, body);
        }
        if body.is_none() && !prefetch {
            return;
        }
        // Role standing is meinfo's (above); the owned store-art prefetch is here.
        if prefetch {
            let (app, uuid) = (self.app.clone(), uuid.to_string());
            tauri::async_runtime::spawn(async move { crate::cloak::prefetch_owned_store_art(&app, &uuid).await });
        }
    }

    /// The game's backend bearer for the stats proxy.
    /// The token is sealed (gamekey.rs), and a fresh nonce makes every seal differ, so "unchanged" is judged on the
    /// OPENED token - otherwise the game's file watch would re-read it on every poll.
    fn export_game_session(&mut self, token: &str, uuid: &str) {
        let target = self.sourclient("backend-session.json");
        if same_session(std::fs::read_to_string(&target).ok().as_deref(), uuid, token, crate::gamekey::open) {
            return;
        }
        let body = format!("{{\"uuid\":\"{uuid}\",\"token\":\"{}\"}}", crate::gamekey::seal(token));
        if let Err(e) = write_if_changed(&target, &body) {
            self.log.push(format!("game session export failed: {e}"));
        }
    }

    /// The public catalogue beside the entitlements.
    fn sync_catalog(&mut self, base: &str) {
        let Some(client) = self.client() else { return };
        let target = self.sourclient("catalog.json");
        // Only a catalogue that is still on disk may be answered with 304. The tag is kept beside it
        // (catalog.etag), so a new game starts with it too and an unchanged catalogue is never downloaded again.
        let tag_file = self.sourclient("catalog.etag");
        // Test looks: this game starts from a full download and leaves no tag, so the normal ones are back once the file is gone.
        let test = crate::cloak::test_models(&crate::install::home());
        if self.catalog_etag.is_none() && test.is_none() {
            self.catalog_etag = std::fs::read_to_string(&tag_file).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
        }
        let etag = self.catalog_etag.clone().filter(|_| target.is_file());
        let header = etag.as_ref().map(|e| format!("If-None-Match: {e}"));
        match client.exchange_full("GET", &format!("{base}/cosmetics/catalog"), header.as_deref(), None, crate::http::ReqOpts::default()) {
            Ok((304, _, _)) => {}
            Ok((200, headers, body)) => {
                let body = crate::cloak::with_test_models(String::from_utf8_lossy(&body).into_owned(), test.as_ref());
                match write_if_changed(&target, &body) {
                    Ok(true) => self.log.push(format!("catalog synced -> {}", target.display())),
                    Ok(false) => {}
                    Err(e) => {
                        self.log.push(format!("catalog sync failed: {e}"));
                        return;
                    }
                }
                self.catalog_etag = headers.into_iter().find(|(k, _)| k.eq_ignore_ascii_case("etag")).map(|(_, v)| v.trim().to_string()).filter(|v| !v.is_empty());
                match &self.catalog_etag {
                    Some(tag) if test.is_none() => {
                        let _ = write_if_changed(&tag_file, tag);
                    }
                    _ => {
                        let _ = std::fs::remove_file(&tag_file);
                    }
                }
            }
            Ok((status, _, _)) => self.log.push(format!("catalog fetch -> {status} (keeping existing file)")),
            Err(e) => self.log.push(format!("catalog sync failed: {e}")),
        }
    }

    /// Tell the backend this account launched (a creator-code trial may start now).
    fn report_launched(&mut self, base: &str, token: &str) {
        match self.post(&format!("{base}/creators/launched"), "", token) {
            Ok((200, body)) if body.contains("\"started\":true") => self.log.push("creator code: 3 days of Sour Gold started on this launch".into()),
            Ok((200 | 404, _)) => {}
            Ok((status, _)) => self.log.push(format!("/creators/launched -> {status}")),
            Err(e) => self.log.push(format!("/creators/launched failed: {e}")),
        }
    }

    fn entitlements_poll(&mut self) {
        let base = self.base();
        if base.is_empty() {
            return;
        }
        let who = self.player();
        if !valid_name(&who.name) {
            return;
        }
        let session = self.bearer(&base, &who);
        if let Some(token) = &session {
            self.sync_entitlements(&base, token, &who.uuid, true);
            self.export_game_session(token, &who.uuid);
        } else {
            self.tell_java(&who.uuid, None, true);
        }
        self.sync_catalog(&base);
        crate::slog!("[ingame] entitlements poll for {} ({})", who.uuid, if session.is_some() { "session" } else { "no session" });
    }

    fn account_switch_poll(&mut self) {
        let marker = self.sourclient("active-account.json");
        let stamp = match std::fs::metadata(&marker) {
            Ok(m) if m.is_file() => {
                let mtime = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis()).unwrap_or(0);
                format!("{mtime}:{}", m.len())
            }
            Ok(_) => String::new(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(_) => return, // mid-rename
        };
        let first = self.marker_stamp.is_none();
        if self.marker_stamp.as_deref() == Some(stamp.as_str()) {
            return;
        }
        self.marker_stamp = Some(stamp.clone());
        if first || stamp.is_empty() {
            return;
        }
        self.adopt_switch();
        self.entitlements_poll();
    }

    /// An in-game switch to an account the launcher knows becomes its selection.
    fn adopt_switch(&mut self) {
        let Ok(raw) = std::fs::read_to_string(self.sourclient("active-account.json")) else { return };
        let Some(uuid) = serde_json::from_str::<Value>(&raw).ok().and_then(|f| normalize_uuid(&text(&f["uuid"]))) else { return };
        let hub = self.app.state::<crate::state::StateHub>();
        let accounts = hub.get(&["accounts"]).unwrap_or(Value::Null);
        let active = hub.get(&["activeAccountId"]).map(|v| text(&v)).unwrap_or_default();
        let Some(known) = accounts.as_array().into_iter().flatten().find(|a| normalize_uuid(&text(&a["uuid"])).as_deref() == Some(uuid.as_str())) else { return };
        let current = accounts.as_array().into_iter().flatten().find(|a| text(&a["id"]) == active).map(|a| text(&a["uuid"])).unwrap_or_default();
        if normalize_uuid(&current).as_deref() == Some(uuid.as_str()) {
            return;
        }
        let id = text(&known["id"]);
        if tauri::async_runtime::block_on(crate::actions::set(&self.app, &["activeAccountId"], json!(id))).is_ok() {
            self.log.push(format!(
                "[accounts] in-game switch adopted as the launcher selection: {} ({uuid}). Next launch opens on this account.",
                text(&known["displayName"])
            ));
        }
    }

    fn accessory_poll(&mut self) {
        let base = self.base();
        let request = self.sourclient("accessory-request.json");
        if base.is_empty() || !request.is_file() {
            return;
        }
        let Some(fields) = std::fs::read_to_string(&request).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return };
        let seq = fields.get("seq").cloned();
        if seq.is_none() || seq == Some(Value::Null) || fields.get("slots").is_none() {
            return; // torn; the game rewrites it whole on its next click
        }
        let who = self.player();
        if !valid_name(&who.name) {
            return;
        }
        let Some(token) = self.bearer(&base, &who) else { return };
        for (kind, change) in fields["slots"].as_object().into_iter().flatten() {
            for (path, body) in accessory_posts(kind, change) {
                match self.post(&format!("{base}/entitlements/{}/{path}", who.uuid), &body, &token) {
                    Ok((200, _)) => {}
                    Ok((status, _)) => self.log.push(format!("in-game {path} {kind} -> {status}")),
                    Err(e) => {
                        self.log.push(format!("in-game accessory change failed: {e}"));
                        return;
                    }
                }
            }
        }
        // Only the request we served: a newer click keeps its file for the next tick.
        let now = std::fs::read_to_string(&request).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
        if now.map(|n| jtext(&n["seq"]) == jtext(seq.as_ref().unwrap_or(&Value::Null))).unwrap_or(false) {
            let _ = std::fs::remove_file(&request);
        }
        self.sync_entitlements(&base, &token, &who.uuid, false);
    }

    fn mark_poll(&mut self) {
        let base = self.base();
        let request = self.sourclient("name-color.json");
        if base.is_empty() || !request.is_file() {
            return;
        }
        let Ok(raw) = std::fs::read_to_string(&request) else { return };
        let Some(color) = mark_request(&raw) else { return };
        let who = self.player();
        if older_than_launcher_pick(Path::new(&self.data_dir), &who.uuid, &raw) {
            return;
        }
        let published = PUBLISHED_MARK.lock().unwrap().get_or_insert_with(HashMap::new).get(&who.uuid).cloned();
        if published.as_deref() == Some(color.as_str()) || !valid_name(&who.name) {
            return;
        }
        let Some(token) = self.bearer(&base, &who) else { return };
        let body = format!("{{\"colorId\":{}}}", if color.is_empty() { "null".to_string() } else { format!("\"{color}\"") });
        match self.post(&format!("{base}/entitlements/{}/name-color", who.uuid), &body, &token) {
            Ok((200, _)) => {
                PUBLISHED_MARK.lock().unwrap().get_or_insert_with(HashMap::new).insert(who.uuid.clone(), color.clone());
                self.log.push(format!("logo mark published: {}", if color.is_empty() { "(standing)" } else { &color }));
                self.sync_entitlements(&base, &token, &who.uuid, false);
            }
            // No guard on a refusal: a 403 not_unlocked is worth a retry per tick in case the grant lands.
            Ok((status, reply)) => self.log.push(format!("name colour publish -> {status} {reply}")),
            Err(e) => self.log.push(format!("logo mark publish failed: {e}")),
        }
    }

    /// The durable pick plus mtime:size of the processed cloak files - stats only, every 2 s.
    fn cloak_stamp(&self) -> String {
        let processed = crate::cloakfiles::processed_dir(Path::new(&self.data_dir));
        let mut out = match std::fs::read(processed.join("selection.properties")) {
            Ok(bytes) => {
                let props = crate::exports::properties_load(&bytes);
                let get = |key: &str, fallback: &str| props.0.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()).unwrap_or_else(|| fallback.to_string());
                format!("{}|{}|{}", get("enabled", "?"), get("updatedAt", "?"), get("storedPath", ""))
            }
            Err(_) => "?|?|".to_string(),
        };
        for file in ["current-cloak.png", "current-cloak.gif"] {
            let stat = std::fs::metadata(processed.join(file)).ok().map(|m| {
                let ms = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis()).unwrap_or(0);
                format!("{ms}:{}", m.len())
            });
            out.push('|');
            out.push_str(stat.as_deref().unwrap_or("-"));
        }
        out
    }

    /// A cloak picked or re-framed in game is adopted and offered to the backend within ~2 s, so the
    /// game's "Checking your image" gets its answer as soon as the screening does.
    fn cape_poll(&mut self) {
        let base = self.base();
        if base.is_empty() {
            return;
        }
        let stamp = self.cloak_stamp();
        let first = self.cape_stamp.is_none();
        if self.cape_stamp.as_deref() == Some(stamp.as_str()) {
            return;
        }
        self.cape_stamp = Some(stamp);
        if first {
            return; // baseline: the launch sync publishes what was on disk at launch
        }
        let who = self.player();
        let owner = crate::cloakfiles::owner(Path::new(&self.data_dir));
        if !valid_name(&who.name) || (!owner.is_empty() && owner != who.uuid) {
            return; // mid-switch: the files still belong to the account that left
        }
        crate::cloak::adopt_in_game_pick_blocking(&self.app);
        let Some(token) = self.bearer(&base, &who) else { return };
        self.log.push("cloak changed in-game; republishing".to_string());
        self.flush();
        let outcome = crate::capepub::publish(&self.app, &base, &token, &who.uuid, &mut || {});
        crate::slog!("[capepub] in-game republish for {}: {outcome:?}", who.uuid);
    }

    /// Pending build limits: forwarded as the game wrote them; deleted only on a definite answer.
    fn build_limits_poll(&mut self) {
        let file = self.sourclient("buildlimits-pending.json");
        let Ok(body) = std::fs::read_to_string(&file) else { return };
        let body = body.trim().to_string();
        let base = self.base();
        if body.is_empty() || !body.starts_with('{') || base.is_empty() {
            return;
        }
        // Sent as the launch account, not the in-game one.
        let who = self.launch.clone();
        let Some(token) = self.bearer(&base, &who) else { return };
        match self.post(&format!("{base}/buildlimits"), &body, &token) {
            Ok((200 | 400, _)) => {
                let _ = std::fs::remove_file(&file);
            }
            Ok(_) => {}
            Err(e) => self.log.push(format!("build limit report failed: {e}")),
        }
    }

    /// The heartbeat (5 minutes): to whoever is playing now, with that account's own total.
    fn heartbeat(&mut self) {
        let base = self.base();
        if base.is_empty() {
            return;
        }
        let who = self.player();
        let Some(token) = self.bearer(&base, &who) else { return };
        let sessions: Vec<crate::playtime::Session> = crate::playtime::read_all(&self.data_dir).into_iter().filter(|s| s.belongs_to(&who.uuid)).collect();
        let total: i64 = sessions.iter().map(|s| s.duration()).sum::<i64>() / 60_000;
        let first = sessions.iter().map(|s| s.start).filter(|s| *s > 0).min();
        let device = crate::playtime::device_id(&self.data_dir);
        let body = heartbeat_body(5, Some(total), first, device.as_deref());
        match self.post(&format!("{base}/profile/{}/heartbeat", who.uuid), &body, &token) {
            Ok((200, _)) => {}
            Ok((status, _)) => self.log.push(format!("heartbeat -> {status}")),
            Err(e) => self.log.push(format!("heartbeat failed: {e}")),
        }
    }
}

/// Run the pollers for one game until `alive` says it is gone. `launch_uuid`/`launch_name` = the account it
/// was launched with.
/// The launch's backend sync, in the background. The in-game switch marker
/// from the last session is dropped first (the launch account is authoritative until a switch in THIS session).
pub fn launch_sync(app: &AppHandle, instance: PathBuf, account: &Value) {
    let _ = std::fs::remove_file(instance.join("sourclient").join("active-account.json"));
    let base = crate::cloak::base_url(app);
    let data_dir = app.state::<crate::state::StateHub>().get(&["settings", "dataDirectory"]).map(|v| text(&v)).unwrap_or_default();
    let name = text(&account["displayName"]);
    let Some(uuid) = normalize_uuid(&text(&account["uuid"])).filter(|_| !base.is_empty()) else {
        if !base.is_empty() {
            backend_log(&data_dir, &[format!("skipping backend sync: account has no usable uuid/name ({name})")]);
        }
        return;
    };
    if !valid_name(&name) {
        backend_log(&data_dir, &[format!("skipping backend sync: account has no usable uuid/name ({name})")]);
        return;
    }
    let launch = Player { uuid: uuid.clone(), name, id: Some(text(&account["id"])), marker_token: None };
    let app = app.clone();
    let account = account.clone();
    let spawned = std::thread::Builder::new().name("sour-backend-sync".into()).spawn(move || {
        let mut p = Poller { app: app.clone(), instance, data_dir, launch: launch.clone(), marker_stamp: None, cape_stamp: None, catalog_etag: None, log: Vec::new() };
        let Some(token) = p.bearer(&base, &launch) else {
            p.flush();
            return;
        };
        p.report_launched(&base, &token);
        p.flush();
        let _ = crate::meinfo::fetch(&app, &account);
        p.sync_entitlements(&base, &token, &uuid, true);
        p.sync_catalog(&base);
        p.export_game_session(&token, &uuid);
        p.flush();
        crate::capepub::at_launch(&app, &base, &token, &uuid);
        crate::slog!("[ingame] launch backend sync done for {uuid}");
    });
    if let Err(e) = spawned {
        crate::slog!("[ingame] could not start the launch backend sync: {e}");
    }
}

pub fn start(app: &AppHandle, pid: u32, instance: PathBuf, launch_id: String, alive: impl Fn() -> bool + Send + 'static) {
    let hub = app.state::<crate::state::StateHub>();
    let accounts = hub.get(&["accounts"]).unwrap_or(Value::Null);
    let Some(account) = accounts.as_array().into_iter().flatten().find(|a| text(&a["id"]) == launch_id).cloned() else {
        crate::slog!("[ingame] game {pid}: launch account {launch_id} not found; no in-game sync");
        return;
    };
    let Some(uuid) = normalize_uuid(&text(&account["uuid"])) else { return };
    let launch = Player { uuid, name: text(&account["displayName"]), id: Some(launch_id), marker_token: None };
    let data_dir = hub.get(&["settings", "dataDirectory"]).map(|v| text(&v)).unwrap_or_default();
    let app = app.clone();
    let spawned = std::thread::Builder::new().name(format!("sour-ingame-{pid}")).spawn(move || {
        let mut p = Poller { app, instance, data_dir, launch, marker_stamp: None, cape_stamp: None, catalog_etag: None, log: Vec::new() };
        crate::slog!("[ingame] game {pid}: in-game sync running");
        let mut t: u64 = 0;
        loop {
            std::thread::sleep(Duration::from_secs(1));
            t += 1;
            if !alive() {
                break;
            }
            p.account_switch_poll();
            if t >= 3 && (t - 3) % 2 == 0 {
                p.accessory_poll();
            }
            // The 2 s in-game account-request poll.
            if t % 2 == 0 && crate::signflow::enabled() {
                if let Some(said) = crate::signflow::apply_game_request(&p.app, &p.instance) {
                    p.log.push(format!("in-game account request: {said}"));
                }
            }
            if t >= 5 && (t - 5) % 10 == 0 {
                p.mark_poll();
            }
            if t % 2 == 1 {
                p.cape_poll();
            }
            if t % 20 == 0 {
                p.entitlements_poll();
            }
            if t % 30 == 0 {
                p.build_limits_poll();
            }
            if t % 300 == 0 {
                p.heartbeat();
            }
            p.flush();
        }
        p.flush();
        crate::slog!("[ingame] game {pid}: in-game sync stopped");
    });
    if let Err(e) = spawned {
        crate::slog!("[ingame] could not start the in-game sync: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_session_unchanged_is_judged_on_the_opened_token() {
        let open = |s: &str| s.strip_prefix("S:").unwrap_or(s).to_string();
        let now = r#"{"uuid":"u1","token":"S:tok"}"#;
        assert!(same_session(Some(now), "u1", "tok", open));
        assert!(!same_session(Some(now), "u1", "other", open));
        assert!(!same_session(Some(now), "u2", "tok", open));
        assert!(!same_session(None, "u1", "tok", open));
        assert!(!same_session(Some(r#"{"uuid":"u1","token":""}"#), "u1", "", open), "a blank never counts as written");
    }

    fn launch() -> Player {
        Player { uuid: "a".repeat(32), name: "Launch".into(), id: Some("L".into()), marker_token: None }
    }

    #[test]
    fn the_marker_decides_who_is_playing() {
        let accounts = json!([{ "id": "K", "uuid": "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb", "displayName": "Known" }]);
        assert_eq!(effective(None, &accounts, &launch()), launch());
        assert_eq!(effective(Some("{torn"), &accounts, &launch()), launch());
        let same = format!("{{\"uuid\":\"{}\"}}", "a".repeat(32));
        assert_eq!(effective(Some(&same), &accounts, &launch()), launch());
        let known = effective(Some(r#"{"uuid":"BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB"}"#), &accounts, &launch());
        assert_eq!((known.name.as_str(), known.id.as_deref()), ("Known", Some("K")));
        let fresh = effective(Some(&format!(r#"{{"uuid":"{}","name":"Alt_1","token":"t"}}"#, "c".repeat(32))), &accounts, &launch());
        assert_eq!((fresh.name.as_str(), fresh.marker_token.as_deref(), fresh.id), ("Alt_1", Some("t"), None));
        // No token or a name the backend refuses: the launch account.
        assert_eq!(effective(Some(&format!(r#"{{"uuid":"{}","name":"Alt 1","token":"t"}}"#, "c".repeat(32))), &accounts, &launch()), launch());
    }

    #[test]
    fn accessory_bodies_match_java() {
        let posts = accessory_posts("hat", &json!({ "item": "hat_cap", "fit": "1,0.5,0,-0.25,1" }));
        assert_eq!(posts[0], ("equip", r#"{"type":"hat","itemId":"hat_cap"}"#.to_string()));
        assert_eq!(posts[1], ("fit", r#"{"type":"hat","fit":{"s":1.000,"x":0.500,"y":0.000,"z":-0.250,"w":1}}"#.to_string()));
        assert_eq!(accessory_posts("hat", &json!({ "item": "", "fit": "reset" })), vec![
            ("equip", r#"{"type":"hat","itemId":null}"#.to_string()),
            ("fit", r#"{"type":"hat","fit":null}"#.to_string()),
        ]);
        assert!(accessory_posts("Bad-Type", &json!({ "item": "x" })).is_empty());
        assert!(accessory_posts("hat", &json!({ "fit": "1,2" })).is_empty(), "under four numbers is skipped");
        assert!(accessory_posts("hat", &json!({ "item": "BAD ID" })).is_empty());
    }

    #[test]
    fn a_launcher_pick_beats_an_older_game_request() {
        let dir = std::env::temp_dir().join(format!("sour-marks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let at = |ms: i64| format!(r#"{{"colorId":"green","updatedAt":{ms}}}"#);
        let now = chrono::Utc::now().timestamp_millis();
        assert!(!older_than_launcher_pick(&dir, "u", &at(5)), "never picked here");
        PUBLISHED_MARK.lock().unwrap().get_or_insert_with(HashMap::new).insert("u-marks".into(), "green".into());
        picked_mark_here(&dir, "u-marks");
        assert!(PUBLISHED_MARK.lock().unwrap().as_ref().unwrap().get("u-marks").is_none());
        assert!(older_than_launcher_pick(&dir, "u-marks", &at(now - 1000)) && !older_than_launcher_pick(&dir, "u-marks", &at(now + 60_000)));
        assert!(!older_than_launcher_pick(&dir, "someone-else", &at(5)));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn mark_requests_and_heartbeats_match_java() {
        assert_eq!(mark_request(r#"{"colorId":"Gold_Mark"}"#).as_deref(), Some("gold_mark"));
        assert_eq!(mark_request(r#"{"colorId":null}"#).as_deref(), Some(""));
        assert_eq!(mark_request(r#"{"other":1}"#), None);
        assert_eq!(mark_request(r#"{"colorId":"no way"}"#), None);
        assert_eq!(heartbeat_body(5, Some(120), Some(1700), None), r#"{"minutes":5,"totalMinutes":120,"firstSessionAt":1700}"#);
        assert_eq!(heartbeat_body(5, None, None, None), r#"{"minutes":5}"#);
        let id = "0123456789abcdef0123456789abcdef";
        assert_eq!(
            heartbeat_body(5, Some(120), Some(1700), Some(id)),
            format!(r#"{{"minutes":5,"totalMinutes":120,"firstSessionAt":1700,"device":"{id}"}}"#)
        );
        // no total, no device: the id names a total and means nothing on its own
        assert_eq!(heartbeat_body(5, None, None, Some(id)), r#"{"minutes":5}"#);
    }
}
