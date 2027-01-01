//! Friends and direct messages (the backend's friends service is the other half). One connection per account.
//!
//! The ten page actions answer at once and push their result (`friends.result` / `friends.history` /
//! `friends.sent`), one network call at a time in the order asked (a single worker: two quick messages
//! must not swap). The live stream is a thread of its own reading server-sent events; it pushes `friends`,
//! `friends.presence`, `friends.message`, `friends.read|seen|gseen`, `friends.group`, `friends.groupGone`,
//! `friends.status`, `friends.heads`, `friends.badges`, and `notifs.new` (the notification centre rides it).
//!
//! An account switch retires the open stream and starts the next one at once. The retired thread cannot be
//! interrupted inside WinHTTP, so it ends itself at its next chunk (the backend's keep-alive, 25 s at most)
//! and touches nothing shared after it is retired: `generation` is what tells it.
//!
//! Presence shows the running game; the server comes from that instance's latest.log, read here.

use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::future::Future;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

const BACKOFF_MS: [u64; 5] = [2_000, 5_000, 10_000, 30_000, 60_000];
const PRESENCE_REFRESH_MS: i64 = 60_000;
/// The backend's keep-alive comes every 25 s (backend/server.js); nothing at all for this long is a dead line.
const STALL_MS: i32 = 70_000;
// close = delete a chat with someone who is not a friend
const ACT_OPS: [&str; 7] = ["accept", "decline", "cancel", "remove", "block", "unblock", "close"];

type Job = Pin<Box<dyn Future<Output = ()> + Send>>;

#[derive(Default)]
pub struct Friends {
    snapshot: Mutex<Option<Value>>,
    connected: AtomicBool,
    /// The uuid the open stream belongs to ("" for an account without a usable one); None = no open stream.
    stream_uuid: Mutex<Option<String>>,
    generation: AtomicU64,
    /// uuid -> head data URI already sent to the page.
    sent_heads: Mutex<HashMap<String, String>>,
    /// What was last told to the backend, and when.
    presence: Mutex<(String, i64)>,
    log_tail: Mutex<LogTail>,
    jobs: Mutex<Option<tokio::sync::mpsc::UnboundedSender<Job>>>,
}

pub async fn handle(app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    if !crate::accounts::enabled() {
        return None;
    }
    let ok = json!({ "ok": true }).to_string();
    if action == "friends.get" {
        let state = app.state::<Friends>();
        let snap = state.snapshot.lock().unwrap().clone();
        let out = json!({ "signedIn": account_uuid(app).is_some(), "connected": state.connected.load(Ordering::SeqCst), "snapshot": snap });
        // The stream usually connects before the page listens, so the heads and badges pushed with the first
        // snapshot are lost: send them again now that the page has asked.
        if let Some(snap) = snap {
            let a = app.clone();
            run(app, async move {
                push_heads(&a, &snap);
                push_badges(&a, &snap).await;
            });
        }
        return Some(Ok(out.to_string()));
    }
    if action == "friends.badgesFor" {
        // The page's own accounts (top-bar button + account menu): same marks/colours as friends, pushed the same way.
        let mut uuids: Vec<String> = Vec::new();
        for u in request["uuids"].as_array().into_iter().flatten().filter_map(uuid) {
            if !uuids.contains(&u) && uuids.len() < 50 {
                uuids.push(u);
            }
        }
        if !uuids.is_empty() {
            let a = app.clone();
            run(app, async move { own_badges(&a, &uuids).await });
        }
        return Some(Ok(ok));
    }
    match plan(action, request)? {
        Err(error) => Some(Ok(json!({ "ok": false, "error": error }).to_string())),
        Ok(None) => Some(Ok(ok)),
        Ok(Some(p)) => {
            let a = app.clone();
            run(app, async move {
                let answer = crate::notifs::call(&a, p.method, &p.path, p.body).await;
                // Leaving or deleting a group: drop it from the cached snapshot at once, or the page's next
                // friends.get hands the group straight back.
                if matches!(answer, Some((200, _))) {
                    if let Some(id) = gone_group(&p.path) {
                        if let Some(s) = a.state::<Friends>().snapshot.lock().unwrap().as_mut() {
                            patch_groups(s, "groupGone", &json!({ "id": id }));
                        }
                    }
                    // Opening a chat marks it read: clear its count in the cache too, or the next friends.get (every
                    // presence change asks for one) puts the old unread badge straight back.
                    if let Some(key) = read_key(&p.path) {
                        if let Some(s) = a.state::<Friends>().snapshot.lock().unwrap().as_mut() {
                            set_unread(s, &key, None);
                        }
                    }
                }
                if let Some(v) = pushed(&p.then, answer.as_ref()) {
                    push(&a, v);
                }
            });
            Some(Ok(ok))
        }
    }
}

/// One backend call and what to push when it answers.
#[derive(Debug, PartialEq)]
pub struct Plan {
    pub method: &'static str,
    pub path: String,
    pub body: Option<Value>,
    pub then: Then,
}

#[derive(Debug, PartialEq)]
pub enum Then {
    Request(String),
    Chat(String),
    Act { op: String, uuid: String },
    History { uuid: String, older: bool },
    Sent { uuid: String, nonce: String },
    Silent,
    Report(String),
    Group(String),
    Settings,
}

/// None = not a Friends action. Err = refused before any call. Ok(None) = answered ok
/// with nothing to do.
pub fn plan(action: &str, r: &Value) -> Option<Result<Option<Plan>, &'static str>> {
    let post = |path: String, body: Option<Value>, then: Then| Ok(Some(Plan { method: "POST", path, body, then }));
    Some(match action {
        "friends.request" | "friends.chat" => {
            let name = java_trim(&jstr(&r["name"])).to_string();
            let body = Some(json!({ "name": name }));
            if action == "friends.request" {
                post("/friends/requests".into(), body, Then::Request(name))
            } else {
                post("/friends/chats".into(), body, Then::Chat(name))
            }
        }
        "friends.act" => {
            let op = jstr(&r["op"]);
            match uuid(&r["uuid"]) {
                Some(u) if ACT_OPS.contains(&op.as_str()) => post(format!("/friends/{u}/{op}"), None, Then::Act { op, uuid: u }),
                _ => Err("bad_request"),
            }
        }
        "friends.history" => match chat_key(&r["uuid"]) {
            None => Err("bad_uuid"),
            Some(key) => {
                let query = match &r["before"] {
                    Value::Number(n) => format!("?before={}", n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0)),
                    _ => String::new(),
                };
                let then = Then::History { uuid: key.clone(), older: !query.is_empty() };
                Ok(Some(Plan { method: "GET", path: format!("{}/messages{query}", chat_path(&key)), body: None, then }))
            }
        },
        "friends.send" => match chat_key(&r["uuid"]) {
            None => Err("bad_uuid"),
            Some(key) => {
                let mut body = Map::new();
                body.insert("text".into(), json!(jstr(&r["text"])));
                // A reply: only a message id's shape is passed on; the backend decides what it names.
                let reply = jstr(&r["replyTo"]);
                if reply.len() == 16 && reply.bytes().all(lower_hex) {
                    body.insert("replyTo".into(), json!(reply));
                }
                let then = Then::Sent { uuid: key.clone(), nonce: jstr(&r["nonce"]) };
                post(format!("{}/messages", chat_path(&key)), Some(Value::Object(body)), then)
            }
        },
        "friends.read" => match chat_key(&r["uuid"]) {
            None => Ok(None),
            Some(key) => post(format!("{}/read", chat_path(&key)), None, Then::Silent),
        },
        "friends.report" => match chat_key(&r["uuid"]) {
            None => Err("bad_uuid"),
            Some(key) => {
                let mut body = Map::new();
                body.insert("notes".into(), json!(jstr(&r["notes"])));
                body.insert("reason".into(), json!(jstr(&r["reason"])));
                let also = r["block"] == true;
                if key.starts_with("g:") {
                    // A group report names WHO in it; "also" leaves the group rather than blocking.
                    let Some(member) = uuid(&r["member"]) else { return Some(Err("bad_uuid")) };
                    body.insert("uuid".into(), json!(member));
                    body.insert("leave".into(), json!(also));
                } else {
                    body.insert("block".into(), json!(also));
                }
                post(format!("{}/report", chat_path(&key)), Some(Value::Object(body)), Then::Report(key))
            }
        },
        "friends.group" => {
            let op = jstr(&r["op"]);
            let gid = chat_key(&r["group"]).and_then(|k| k.strip_prefix("g:").map(str::to_string));
            let then = Then::Group(op.clone());
            match (op.as_str(), gid) {
                ("create", _) => {
                    let members: Vec<String> = r["members"].as_array().map(|l| l.iter().filter_map(uuid).collect()).unwrap_or_default();
                    post("/friends/groups".into(), Some(json!({ "members": members, "name": jstr(&r["name"]) })), then)
                }
                ("add" | "remove", Some(gid)) => match uuid(&r["uuid"]) {
                    Some(u) => post(format!("/friends/groups/{gid}/{op}"), Some(json!({ "uuid": u })), then),
                    None => Err("bad_request"),
                },
                ("leave", Some(gid)) => post(format!("/friends/groups/{gid}/leave"), Some(json!({})), then),
                // the creator deletes the whole group for everyone
                ("delete", Some(gid)) => post(format!("/friends/groups/{gid}/delete"), Some(json!({})), then),
                // A body with only "icon" sets (or, empty, removes) the group's picture
                ("icon", Some(gid)) => {
                    Ok(Some(Plan { method: "PUT", path: format!("/friends/groups/{gid}"), body: Some(json!({ "icon": jstr(&r["icon"]) })), then }))
                }
                ("rename", Some(gid)) => {
                    Ok(Some(Plan { method: "PUT", path: format!("/friends/groups/{gid}"), body: Some(json!({ "name": jstr(&r["name"]) })), then }))
                }
                _ => Err("bad_request"),
            }
        }
        "friends.settings" => {
            let mut patch = Map::new();
            for key in ["allowRequests", "showServer", "appearOffline"] {
                if let Some(b) = r["settings"][key].as_bool() {
                    patch.insert(key.into(), json!(b));
                }
            }
            Ok(Some(Plan { method: "PUT", path: "/friends/settings".into(), body: Some(Value::Object(patch)), then: Then::Settings }))
        }
        _ => return None,
    })
}

/// The push a finished call becomes (key order is fixed).
pub fn pushed(then: &Then, answer: Option<&(u32, Value)>) -> Option<Value> {
    let ok = matches!(answer, Some((200, _)));
    let null = Value::Null;
    let body = answer.map(|(_, b)| b).unwrap_or(&null);
    let error = if ok { Value::Null } else { json!(crate::notifs::error_of(answer)) };
    let result = |op: &str| json!({ "type": "friends.result", "op": op, "ok": ok, "error": error });
    Some(match then {
        Then::Silent => return None,
        Then::Request(name) => {
            let mut out = result("request");
            out["name"] = json!(name);
            if ok {
                out["pending"] = json!(jbool(&body["pending"]));
                out["friends"] = json!(jbool(&body["friends"]));
                out["already"] = json!(jstr(&body["already"]));
            }
            out
        }
        Then::Chat(name) => {
            let mut out = result("chat");
            out["name"] = json!(name);
            if ok {
                out["uuid"] = json!(jstr(&body["uuid"]));
            }
            out
        }
        Then::Act { op, uuid } => {
            let mut out = result(op);
            out["uuid"] = json!(uuid);
            out
        }
        Then::History { uuid, older } => {
            let mut out = json!({ "type": "friends.history", "uuid": uuid, "older": older, "ok": ok });
            if ok {
                out["messages"] = body["messages"].clone();
                out["more"] = json!(jbool(&body["more"]));
                out["theirReadAt"] = body["theirReadAt"].clone();
                out["reads"] = body["reads"].clone();
            }
            out
        }
        Then::Sent { uuid, nonce } => {
            let mut out = json!({ "type": "friends.sent", "uuid": uuid, "nonce": nonce, "ok": ok, "error": error });
            if ok {
                out["message"] = body["message"].clone();
            }
            out
        }
        Then::Report(key) => {
            let mut out = result("report");
            out["uuid"] = json!(key);
            if ok {
                out["blocked"] = json!(jbool(&body["blocked"]));
                out["duplicate"] = json!(jbool(&body["duplicate"]));
            }
            out
        }
        Then::Group(op) => {
            let mut out = result("group");
            out["groupOp"] = json!(op);
            if ok {
                out["group"] = body["group"].clone();
            }
            out
        }
        Then::Settings => {
            let mut out = result("settings");
            if ok {
                out["settings"] = body["settings"].clone();
            }
            out
        }
    })
}

// ---- the live stream ------------------------------------------------------------------------------

/// The worker, the stream and the 5 s tick. Called once, after the helper is up.
pub fn start(app: &AppHandle) {
    if !crate::accounts::enabled() {
        return;
    }
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Job>();
    *app.state::<Friends>().jobs.lock().unwrap() = Some(tx);
    tauri::async_runtime::spawn(async move {
        while let Some(job) = rx.recv().await {
            job.await;
        }
    });
    spawn_stream(app, 0);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
            tick(&app).await;
        }
    });
}

fn spawn_stream(app: &AppHandle, generation: u64) {
    let app = app.clone();
    let _ = std::thread::Builder::new().name("sour-friends-stream".into()).spawn(move || stream_loop(app, generation));
}

fn stream_loop(app: AppHandle, generation: u64) {
    let state = app.state::<Friends>();
    let live = || state.generation.load(Ordering::SeqCst) == generation;
    let nap = |ms: u64| std::thread::sleep(std::time::Duration::from_millis(ms));
    let mut failures = 0usize;
    let mut forget = false;
    while live() {
        let Some(uuid) = account_uuid(&app).filter(|_| has_backend(&app)) else {
            set_connected(&app, false);
            nap(5_000);
            continue;
        };
        let Some(cf) = crate::curseforge::session_blocking(&app, forget) else {
            if live() {
                set_connected(&app, false);
            }
            nap(BACKOFF_MS[failures.min(BACKOFF_MS.len() - 1)]);
            failures += 1;
            continue;
        };
        forget = false;
        let url = format!("{}/friends/stream?client=launcher", cf.base);
        let header = crate::curseforge::stream_header(&cf);
        let opened = std::cell::Cell::new(false);
        let mut on_status = |status: u32| {
            if status == 200 && live() {
                opened.set(true);
                *state.stream_uuid.lock().unwrap() = Some(uuid.clone());
                // Re-announce presence on every new connection: the backend forgets it on restart.
                state.presence.lock().unwrap().0.clear();
                set_connected(&app, true);
            }
        };
        let mut sink = Sink { app: &app, generation, sse: Sse::default() };
        let ended = crate::http::Client::new().and_then(|c| c.stream(&url, &header, STALL_MS, &mut on_status, &mut sink));
        if ended == Ok(401) {
            forget = true; // the token ran out: the next round mints a fresh one
        }
        if !live() {
            return;
        }
        *state.stream_uuid.lock().unwrap() = None;
        set_connected(&app, false);
        if opened.get() {
            failures = 0;
        }
        nap(BACKOFF_MS[failures.min(BACKOFF_MS.len() - 1)]);
        failures += 1;
    }
}

struct Sink<'a> {
    app: &'a AppHandle,
    generation: u64,
    sse: Sse,
}

impl Write for Sink<'_> {
    fn write(&mut self, chunk: &[u8]) -> std::io::Result<usize> {
        if self.app.state::<Friends>().generation.load(Ordering::SeqCst) != self.generation {
            return Err(std::io::Error::other("stream retired"));
        }
        for (event, data) in self.sse.feed(chunk) {
            dispatch(self.app, &event, &data);
        }
        Ok(chunk.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Server-sent events (`FriendsActions.parseEvents`): `event:` and `data:` lines, handed on at the blank
/// line that ends each one; several data lines join with \n; ':' comments (the keep-alive) and `retry:` need
/// nothing. Bytes arrive in any split, so a partial line waits for its end.
#[derive(Default)]
pub struct Sse {
    buf: Vec<u8>,
    event: Option<String>,
    data: String,
}

impl Sse {
    pub fn feed(&mut self, chunk: &[u8]) -> Vec<(String, String)> {
        self.buf.extend_from_slice(chunk);
        let mut out = Vec::new();
        while let Some(nl) = self.buf.iter().position(|&b| b == b'\n') {
            let mut raw: Vec<u8> = self.buf.drain(..=nl).collect();
            raw.pop();
            if raw.last() == Some(&b'\r') {
                raw.pop();
            }
            let line = String::from_utf8_lossy(&raw);
            if line.is_empty() {
                let event = self.event.take().unwrap_or_else(|| "message".into());
                if !self.data.is_empty() {
                    out.push((event, std::mem::take(&mut self.data)));
                }
            } else if let Some(rest) = line.strip_prefix("event:") {
                self.event = Some(java_trim(rest).to_string());
            } else if let Some(rest) = line.strip_prefix("data:") {
                if !self.data.is_empty() {
                    self.data.push('\n');
                }
                self.data.push_str(rest.trim_start());
            }
        }
        out
    }
}

fn dispatch(app: &AppHandle, event: &str, data: &str) {
    let Ok(parsed) = serde_json::from_str::<Value>(data) else { return };
    let body = if parsed.is_object() { parsed } else { json!({}) };
    let Some(out) = event_push(event, &body) else { return };
    if event == "snapshot" {
        *app.state::<Friends>().snapshot.lock().unwrap() = Some(body.clone());
    } else if let Some(s) = app.state::<Friends>().snapshot.lock().unwrap().as_mut() {
        patch_groups(s, event, &body);
        patch_unread(s, event, &body);
    }
    push(app, out);
    match event {
        "snapshot" => {
            push_heads(app, &body);
            let a = app.clone();
            run(app, async move { push_badges(&a, &body).await });
        }
        // Someone you only share a group with still gets a face.
        "group" => push_heads(app, &json!({ "groups": [if body["group"].is_null() { json!({}) } else { body["group"].clone() }] })),
        _ => {}
    }
}

/// The group a successful `/friends/groups/<id>/leave|delete` call took away.
fn gone_group(path: &str) -> Option<&str> {
    let rest = path.strip_prefix("/friends/groups/")?;
    let (id, op) = rest.split_once('/')?;
    matches!(op, "leave" | "delete").then_some(id)
}

/// The stream only sends a full snapshot on connect; group changes arrive as `group` (a summary, new or changed)
/// and `groupGone`. Keep the cached snapshot in step, since `friends.get` answers from it.
pub fn patch_groups(snap: &mut Value, event: &str, body: &Value) {
    let Some(list) = snap.get_mut("groups").and_then(Value::as_array_mut) else { return };
    match event {
        "groupGone" => {
            let id = jstr(&body["id"]);
            list.retain(|g| jstr(&g["id"]) != id);
        }
        "group" if body["group"].is_object() => {
            let g = body["group"].clone();
            let id = jstr(&g["id"]);
            match list.iter_mut().find(|x| jstr(&x["id"]) == id) {
                Some(slot) => *slot = g,
                None => list.push(g),
            }
        }
        _ => {}
    }
}

/// The chat a successful `/friends/<uuid>/read` or `/friends/groups/<id>/read` call marked read, as the page's key
/// (a uuid, or "g:<id>").
fn read_key(path: &str) -> Option<String> {
    let rest = path.strip_prefix("/friends/")?.strip_suffix("/read")?;
    match rest.strip_prefix("groups/") {
        Some(id) if !id.is_empty() && !id.contains('/') => Some(format!("g:{id}")),
        Some(_) => None,
        None => (!rest.is_empty() && !rest.contains('/')).then(|| rest.to_string()),
    }
}

fn same_uuid(a: &str, b: &str) -> bool {
    let n = |s: &str| s.replace('-', "").to_ascii_lowercase();
    !a.is_empty() && n(a) == n(b)
}

/// Sets (None = clears) or bumps (Some(1)) one chat's unread count in the cached snapshot: a DM's on its friends /
/// chats rows, a group's ("g:<id>") on the group.
fn set_unread(snap: &mut Value, key: &str, bump: Option<u64>) {
    let mut apply = |row: &mut Value| {
        let n = match bump { Some(d) => row["unread"].as_u64().unwrap_or(0) + d, None => 0 };
        if let Some(o) = row.as_object_mut() { o.insert("unread".into(), json!(n)); }
    };
    match key.strip_prefix("g:") {
        Some(id) => {
            if let Some(list) = snap.get_mut("groups").and_then(Value::as_array_mut) {
                list.iter_mut().filter(|g| jstr(&g["id"]) == id).for_each(&mut apply);
            }
        }
        None => {
            for k in ["friends", "chats"] {
                if let Some(list) = snap.get_mut(k).and_then(Value::as_array_mut) {
                    list.iter_mut().filter(|r| same_uuid(&jstr(&r["uuid"]), key)).for_each(&mut apply);
                }
            }
        }
    }
}

/// The stream's chat events keep the cached unread counts in step: someone else's message counts one up, a read on
/// another client clears it. `friends.get` answers from this cache, so without it every refresh drew the counts
/// from when the stream connected.
pub fn patch_unread(snap: &mut Value, event: &str, body: &Value) {
    let me = jstr(&snap["uuid"]);
    let key = match event {
        "message" | "read" => jstr(&body["with"]),
        "gmessage" | "gread" => format!("g:{}", jstr(&body["group"])),
        _ => return,
    };
    if key.is_empty() || key == "g:" { return; }
    if event.ends_with("read") { set_unread(snap, &key, None); return; }
    let from = jstr(&body["message"]["from"]);
    if from.is_empty() || from == "system" || same_uuid(&from, &me) { return; }
    set_unread(snap, &key, Some(1));
}

/// What one stream event pushes to the page (`FriendsActions.dispatch`). Group chats travel as "g:<id>" so
/// the page keeps one thread model.
pub fn event_push(event: &str, body: &Value) -> Option<Value> {
    let group = || format!("g:{}", jstr(&body["group"]));
    Some(match event {
        "snapshot" => json!({ "type": "friends", "snapshot": body }),
        "notification" => json!({ "type": "notifs.new", "item": body["item"], "unread": body["unread"] }),
        // the thing it asked for was answered (maybe on another device) or ran out
        "notificationGone" => json!({ "type": "notifs.gone", "id": body["id"], "request": body["request"], "reason": body["reason"] }),
        "presence" => json!({ "type": "friends.presence", "uuid": body["uuid"], "presence": body["presence"] }),
        "message" => json!({ "type": "friends.message", "with": body["with"], "message": body["message"] }),
        // read = you read it on another client; seen = THEY read what you sent
        "read" | "seen" => json!({ "type": format!("friends.{event}"), "with": body["with"], "at": body["at"] }),
        "group" => json!({ "type": "friends.group", "group": body["group"] }),
        "groupGone" => json!({ "type": "friends.groupGone", "id": body["id"] }),
        "gmessage" => json!({ "type": "friends.message", "with": group(), "message": body["message"] }),
        "gread" => json!({ "type": "friends.read", "with": group(), "at": body["at"] }),
        "gseen" => json!({ "type": "friends.gseen", "with": group(), "uuid": body["uuid"], "at": body["at"] }),
        _ => return None,
    })
}

fn set_connected(app: &AppHandle, up: bool) {
    let state = app.state::<Friends>();
    if state.connected.swap(up, Ordering::SeqCst) == up {
        return;
    }
    if !up {
        *state.snapshot.lock().unwrap() = None;
    }
    push(app, json!({ "type": "friends.status", "connected": up }));
}

// ---- heads and badges -----------------------------------------------------------------------------

/// Everyone the snapshot names, as (uuid, name): friends, both request lists, blocked, chats and group members.
pub fn head_rows(snap: &Value) -> Vec<(String, String)> {
    let mut lists: Vec<&Value> = ["friends", "incoming", "outgoing", "blocked", "chats"].iter().map(|k| &snap[*k]).collect();
    if let Some(groups) = snap["groups"].as_array() {
        lists.extend(groups.iter().filter(|g| g.is_object()).map(|g| &g["members"]));
    }
    let mut out = Vec::new();
    for list in lists.iter().filter_map(|l| l.as_array()) {
        for row in list.iter().filter(|r| r.is_object()) {
            let name = jstr(&row["name"]);
            if let Some(u) = uuid(&row["uuid"]).filter(|_| !name.chars().all(char::is_whitespace)) {
                out.push((u, name));
            }
        }
    }
    out
}

/// Heads by NAME (that is what the page's McHead looks up): the cached ones in one push now, each fetched
/// one in a push of its own when it lands.
fn push_heads(app: &AppHandle, snap: &Value) {
    let mut ready = Map::new();
    for (uuid, name) in head_rows(snap) {
        let known = app.state::<Friends>().sent_heads.lock().unwrap().get(&uuid).cloned();
        if let Some(uri) = known {
            ready.insert(name, json!(uri));
            continue;
        }
        let (a, u, n) = (app.clone(), uuid.clone(), name.clone());
        let late: crate::heads::Waiter = Box::new(move || {
            if let Some(uri) = crate::heads::head_or_fetch(&a, &u, None) {
                a.state::<Friends>().sent_heads.lock().unwrap().insert(u, uri.clone());
                let mut one = Map::new();
                one.insert(n, json!(uri));
                push(&a, json!({ "type": "friends.heads", "heads": one }));
            }
        });
        if let Some(uri) = crate::heads::head_or_fetch(app, &uuid, Some(late)) {
            app.state::<Friends>().sent_heads.lock().unwrap().insert(uuid, uri.clone());
            ready.insert(name, json!(uri));
        }
    }
    if !ready.is_empty() {
        push(app, json!({ "type": "friends.heads", "heads": ready }));
    }
}

/// Each friend once, in list order.
pub fn friend_uuids(snap: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for row in snap["friends"].as_array().into_iter().flatten().filter(|r| r.is_object()) {
        if let Some(u) = uuid(&row["uuid"]).filter(|u| !out.contains(u)) {
            out.push(u);
        }
    }
    out
}

/// A friend's Sour mark and name colour from the public flags: developer > staff > creator > beta tester take their
/// reserved pair; Gold the colour they picked; anyone else the green mark and no colour. A mark they chose
/// themselves and may wear comes first (SourLogoMarks.markForPlayer).
pub fn badge_of(flags: &Value) -> Value {
    let pair = |mark: &str, color: &str| json!({ "mark": mark, "color": color });
    let (is, picked) = (|k: &str| flags[k] == true, &flags["nameColor"]);
    if picked["explicit"] == true {
        let (dev, staff) = (is("developer"), is("developer") || is("staff"));
        match jstr(&picked["id"]).as_str() {
            "green" => return json!({ "mark": "green", "color": null }),
            "maroon" if dev => return pair("maroon", "#B0303C"),
            "crimson" if staff => return pair("crimson", "#E5484D"),
            "indigo" if staff || is("creator") => return pair("indigo", "#6C63FF"),
            "teal" if staff || is("betaTester") => return pair("teal", "#2AA9A0"),
            "prismatic" if staff || is("gold") => return pair("prismatic", "#C79BFF"),
            _ if (staff || is("gold")) && !jstr(&picked["mark"]).is_empty() && !["maroon", "crimson", "indigo", "teal"].contains(&jstr(&picked["id"]).as_str()) => {
                return pair(&jstr(&picked["mark"]), &jstr(&picked["hex"]));
            }
            _ => {}
        }
    }
    if flags["developer"] == true {
        pair("maroon", "#B0303C")
    } else if flags["staff"] == true {
        pair("crimson", "#E5484D")
    } else if flags["creator"] == true {
        pair("indigo", "#6C63FF")
    } else if flags["betaTester"] == true {
        pair("teal", "#2AA9A0")
    } else if flags["gold"] == true {
        let (mark, hex) = (jstr(&flags["nameColor"]["mark"]), jstr(&flags["nameColor"]["hex"]));
        let blank = |s: &str| s.chars().all(char::is_whitespace);
        pair(if blank(&mark) { "gold" } else { &mark }, if blank(&hex) { "#D1A74B" } else { &hex })
    } else {
        json!({ "mark": "green", "color": null })
    }
}

/// The active account's own mark, after it was changed on the Logo mark page.
pub fn refresh_own_badge(app: &AppHandle, uuid: &str) {
    let (app, uuid) = (app.clone(), uuid.to_string());
    tauri::async_runtime::spawn(async move { push_badges_for(&app, &[uuid]).await });
}

/// `POST /players/query`, fifty at a time; pushed as `friends.badges`: uuid -> {mark, color}. A failed batch
/// pushes nothing at all.
async fn push_badges(app: &AppHandle, snap: &Value) {
    let _ = push_badges_for(app, &friend_uuids(snap)).await;
}

/// The page's own accounts are asked once per roster refresh. On a flaky line that one ask could land while
/// the backend login was still backing off ("no backend session"), nothing was pushed, nothing asked again, and
/// the Beta tester mark stayed off until a restart. So a failed ask is repeated (15 s, 30 s, then every 60 s, about
/// 8 minutes in all); a newer ask from the page takes over and the older loop stops.
async fn own_badges(app: &AppHandle, uuids: &[String]) {
    static ASK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let me = ASK.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    for wait_s in [15u64, 30, 60, 60, 60, 60, 60, 60, 60, 0] {
        if push_badges_for(app, uuids).await || wait_s == 0 {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_secs(wait_s)).await;
        if ASK.load(std::sync::atomic::Ordering::SeqCst) != me {
            return;
        }
    }
}

/// True once every batch was answered (an empty answer is an answer).
async fn push_badges_for(app: &AppHandle, uuids: &[String]) -> bool {
    let mut badges = Map::new();
    for batch in uuids.chunks(50) {
        let Some((200, body)) = crate::notifs::call(app, "POST", "/players/query", Some(json!({ "uuids": batch }))).await else { return false };
        for (who, flags) in body.as_object().into_iter().flatten().filter(|(_, f)| f.is_object()) {
            badges.insert(who.clone(), badge_of(flags));
        }
    }
    if !badges.is_empty() {
        push(app, json!({ "type": "friends.badges", "badges": badges }));
    }
    true
}

// ---- presence + account switches ------------------------------------------------------------------

async fn tick(app: &AppHandle) {
    let state = app.state::<Friends>();
    let active = account_uuid(app);
    let open = state.stream_uuid.lock().unwrap().clone();
    if open.is_some() && open != active {
        // The account changed under an open stream: retire it and connect as the new one.
        let next = state.generation.fetch_add(1, Ordering::SeqCst) + 1;
        *state.stream_uuid.lock().unwrap() = None;
        set_connected(app, false);
        spawn_stream(app, next);
    }
    if state.connected.load(Ordering::SeqCst) && active.is_some() {
        report_presence(app).await;
    }
}

async fn report_presence(app: &AppHandle) {
    let game = match crate::play::live_game(app) {
        Some((version, instance)) => json!({ "ok": true, "inGame": true, "version": version, "instance": instance }),
        None => json!({ "ok": true, "inGame": false }),
    };
    if game["ok"] != true {
        return;
    }
    let in_game = game["inGame"] == true;
    let mut body = Map::new();
    // The backend ignores this while the game holds its own stream: the game knows the server exactly.
    body.insert("client".into(), json!("launcher"));
    body.insert("inGame".into(), json!(in_game));
    if in_game {
        body.insert("version".into(), json!(jstr(&game["version"])));
        let log = game["instance"].as_str().map(|dir| PathBuf::from(dir).join("logs").join("latest.log"));
        let a = app.clone();
        let server = tauri::async_runtime::spawn_blocking(move || a.state::<Friends>().log_tail.lock().unwrap().server(log.as_deref())).await.ok().flatten();
        // Private servers are hidden BEFORE sending: only a known public network goes to the backend.
        body.insert("server".into(), json!(public_server(&server.unwrap_or_default())));
    } else {
        app.state::<Friends>().log_tail.lock().unwrap().reset();
    }
    let body = Value::Object(body);
    let key = body.to_string();
    let now = now_ms();
    let (last_key, last_at) = app.state::<Friends>().presence.lock().unwrap().clone();
    if key == last_key && !(in_game && now - last_at >= PRESENCE_REFRESH_MS) {
        return;
    }
    if let Some((200, _)) = crate::notifs::call(app, "POST", "/friends/presence", Some(body)).await {
        *app.state::<Friends>().presence.lock().unwrap() = (key, now);
    }
}

/// Big public networks - a copy of the game's `SourServerPrivacy.PUBLIC_NETWORKS` (game-side/forge-1.8.9/src/main/java),
/// which is the master list. Keep the two in step.
const PUBLIC_NETWORKS: &[&str] = &[
    "hypixel.net", "minemen.club", "mineplex.com", "cubecraft.net", "hivemc.com", "playhive.com",
    "mccentral.org", "pvp.land", "jartexnetwork.com", "pika-network.net", "blocksmc.com", "manacube.com",
    "wynncraft.com", "2b2t.org", "mc-complex.com", "purpleprison.org", "lunar.gg", "invadedlands.net",
    "gommehd.net", "minehut.com", "mineville.org", "herobrine.org", "munchymc.com", "pvp.gg",
    "ranked.gg", "stray.gg", "zonix.us", "badlion.net", "universocraft.com", "mineberry.org",
    "craftersmc.net", "hoplite.gg", "opblocks.com", "cosmicpvp.com", "vipermc.net", "applemc.fun",
    "minesaga.org", "bedwarspractice.club", "pvplegacy.net", "mcpvp.club",
];

/// The host (no port) when it is a known public network or a subdomain of one; "" for everything else -
/// unknown domains, IPs, localhost, LAN names. The launcher only guesses the server from the log and does
/// not know the game's "Show Server In Status" setting, so it always applies the private-by-default rule.
pub fn public_server(address: &str) -> String {
    let mut h = address.trim().to_ascii_lowercase();
    if h.starts_with('[') || h.matches(':').count() > 1 {
        return String::new(); // IPv6
    }
    if let Some(c) = h.find(':') {
        h.truncate(c);
    }
    let h = h.trim_end_matches('.');
    let is_ipv4 = h.split('.').count() == 4 && h.split('.').all(|p| !p.is_empty() && p.len() <= 3 && p.chars().all(|c| c.is_ascii_digit()));
    if is_ipv4 || !h.contains('.') {
        return String::new();
    }
    if PUBLIC_NETWORKS.iter().any(|n| h == *n || h.ends_with(&format!(".{n}"))) {
        h.to_string()
    } else {
        String::new()
    }
}

/// The current server from a game's latest.log, read incrementally. "Connecting to host, port" is a join;
/// "Starting integrated minecraft server" is singleplayer (shown as no server). A file that got SHORTER is a
/// new session and starts over.
#[derive(Default)]
pub struct LogTail {
    path: Option<PathBuf>,
    pos: u64,
    server: Option<String>,
}

impl LogTail {
    pub fn reset(&mut self) {
        *self = LogTail::default();
    }

    pub fn server(&mut self, log: Option<&Path>) -> Option<String> {
        let log = log?;
        if self.path.as_deref() != Some(log) {
            *self = LogTail { path: Some(log.to_path_buf()), pos: 0, server: None };
        }
        // A log we cannot read just keeps the last answer.
        let _ = self.catch_up(log);
        self.server.clone()
    }

    fn catch_up(&mut self, log: &Path) -> Option<()> {
        let meta = std::fs::metadata(log).ok().filter(|m| m.is_file())?;
        let size = meta.len();
        if size < self.pos {
            self.pos = 0;
            self.server = None;
        }
        if size == self.pos {
            return None;
        }
        // Bounded per tick; a giant backlog is caught up over a few ticks rather than at once.
        let start = self.pos.max(size.saturating_sub(8 * 1024 * 1024));
        let mut bytes = vec![0u8; (size - start) as usize];
        let mut file = std::fs::File::open(log).ok()?;
        file.seek(SeekFrom::Start(start)).ok()?;
        file.read_exact(&mut bytes).ok()?;
        // Only whole lines; the partial last one is read again next tick.
        let last_nl = bytes.iter().rposition(|&b| b == b'\n')?;
        self.pos = start + last_nl as u64 + 1;
        for line in bytes[..last_nl].split(|&b| b == b'\n') {
            let line: String = line.iter().map(|&b| b as char).collect(); // read as ISO-8859-1
            self.server = scan(&line, self.server.take());
        }
        Some(())
    }
}

pub fn scan(line: &str, current: Option<String>) -> Option<String> {
    if line.contains("[CHAT]") {
        return current;
    }
    if line.contains("Starting integrated minecraft server") {
        return Some(String::new());
    }
    let Some(idx) = line.find("Connecting to ") else { return current };
    let rest = java_trim(&line[idx + "Connecting to ".len()..]);
    let comma = rest.find(',').filter(|&c| c > 0);
    let mut host = crate::playtime::normalize_host(comma.map_or(rest, |c| &rest[..c]));
    if let Some(c) = comma {
        let port = java_trim(&rest[c + 1..]);
        if !port.is_empty() && port != "25565" && port.chars().all(|ch| ch.is_ascii_digit()) {
            host = format!("{host}:{port}");
        }
    }
    if host.is_empty() { current } else { Some(host) }
}

// ---- small things ---------------------------------------------------------------------------------

/// Calls run one at a time, in the order asked.
fn run(app: &AppHandle, job: impl Future<Output = ()> + Send + 'static) {
    let job: Job = Box::pin(job);
    let tx = app.state::<Friends>().jobs.lock().unwrap().clone();
    match tx {
        Some(tx) => {
            let _ = tx.send(job);
        }
        None => {
            tauri::async_runtime::spawn(job);
        }
    }
}

fn push(app: &AppHandle, payload: Value) {
    app.state::<crate::PushQueue>().push(app, payload);
}

/// The active account's uuid as 32 hex ("" when it has none usable); None = nobody is signed in.
fn account_uuid(app: &AppHandle) -> Option<String> {
    let hub = app.state::<crate::state::StateHub>();
    let accounts = hub.get(&["accounts"]).unwrap_or(Value::Null);
    let active = hub.get(&["activeAccountId"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    let account = crate::accounts::active_account(&accounts, &active)?;
    Some(uuid(&account["uuid"]).unwrap_or_default())
}

fn has_backend(app: &AppHandle) -> bool {
    let settings = app.state::<crate::state::StateHub>().get(&["settings"]).unwrap_or(Value::Null);
    !crate::exports::backend_base_url(&settings).is_empty()
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn lower_hex(b: u8) -> bool {
    b.is_ascii_digit() || (b'a'..=b'f').contains(&b)
}

/// `FriendsActions.uuid`: 32 lowercase hex (dashes dropped, case folded), or nothing.
pub fn uuid(raw: &Value) -> Option<String> {
    if raw.is_null() {
        return None;
    }
    let hex = jstr(raw).replace('-', "").to_lowercase();
    (hex.len() == 32 && hex.bytes().all(lower_hex)).then_some(hex)
}

/// A friend's uuid, or a group's "g:<16 hex>"; nothing for anything else.
pub fn chat_key(raw: &Value) -> Option<String> {
    let s = jstr(raw);
    match s.strip_prefix("g:") {
        Some(id) if id.len() == 16 && id.bytes().all(lower_hex) => Some(s),
        _ => uuid(raw),
    }
}

/// The REST path of a chat: /friends/<uuid> or /friends/groups/<id>.
fn chat_path(key: &str) -> String {
    match key.strip_prefix("g:") {
        Some(id) => format!("/friends/groups/{id}"),
        None => format!("/friends/{key}"),
    }
}

/// `Jsons.string`: "" for null, the text of a string, else how the value prints.
fn jstr(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// `Jsons.bool(x, false)`.
fn jbool(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        other => jstr(other).eq_ignore_ascii_case("true"),
    }
}

/// `String.trim`.
fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

#[cfg(test)]
mod tests {
    #[test]
    fn public_server_hides_private_addresses() {
        assert_eq!(super::public_server("mc.hypixel.net"), "mc.hypixel.net");
        assert_eq!(super::public_server("HYPIXEL.NET:25565"), "hypixel.net");
        assert_eq!(super::public_server("eu.minemen.club."), "eu.minemen.club");
        assert_eq!(super::public_server("nothypixel.net"), "");
        assert_eq!(super::public_server("hypixel.net.evil.com"), "");
        assert_eq!(super::public_server("myfriends.smp.net"), "");
        assert_eq!(super::public_server("192.168.1.20:25565"), "");
        assert_eq!(super::public_server("51.79.1.2"), "");
        assert_eq!(super::public_server("localhost"), "");
        assert_eq!(super::public_server("[::1]:25565"), "");
        assert_eq!(super::public_server(""), "");
    }

    use super::*;

    const U: &str = "1f2e3d4c5b6a47988a7b6c5d4e3f2a1b";
    const G: &str = "g:0123456789abcdef";

    fn planned(action: &str, r: Value) -> Plan {
        plan(action, &r).unwrap().unwrap().unwrap()
    }

    fn refused(action: &str, r: Value) -> &'static str {
        plan(action, &r).unwrap().unwrap_err()
    }

    #[test]
    fn events_split_anywhere_and_join_their_data_lines() {
        let mut sse = Sse::default();
        assert!(sse.feed(b": keep-alive\n\nevent: snap").is_empty());
        assert!(sse.feed(b"shot\r\ndata: {\"a\":").is_empty());
        assert_eq!(sse.feed(b"1}\r\n\r\n"), vec![("snapshot".to_string(), "{\"a\":1}".to_string())]);
        // No event line = "message"; two data lines join with a newline; retry: is ignored.
        assert_eq!(sse.feed(b"retry: 5\ndata:one\ndata:  two\n\n"), vec![("message".to_string(), "one\ntwo".to_string())]);
        // An event with no data is dropped and its name does not leak into the next one.
        assert_eq!(sse.feed(b"event: presence\n\ndata: x\n\n"), vec![("message".to_string(), "x".to_string())]);
    }

    #[test]
    fn stream_events_become_javas_pushes() {
        let b = json!({ "with": U, "message": { "id": "m" }, "at": 5, "group": "abc", "uuid": U, "id": "gone", "item": { "id": "n" }, "unread": 2 });
        assert_eq!(event_push("snapshot", &b).unwrap()["type"], "friends");
        assert_eq!(event_push("notification", &b).unwrap(), json!({ "type": "notifs.new", "item": { "id": "n" }, "unread": 2 }));
        assert_eq!(event_push("notificationGone", &json!({ "id": "n", "request": "r", "reason": "handled", "unread": 0 })).unwrap(),
                   json!({ "type": "notifs.gone", "id": "n", "request": "r", "reason": "handled" }));
        assert_eq!(event_push("message", &b).unwrap(), json!({ "type": "friends.message", "with": U, "message": { "id": "m" } }));
        assert_eq!(event_push("seen", &b).unwrap(), json!({ "type": "friends.seen", "with": U, "at": 5 }));
        assert_eq!(event_push("gmessage", &b).unwrap()["with"], "g:abc");
        assert_eq!(event_push("gread", &b).unwrap(), json!({ "type": "friends.read", "with": "g:abc", "at": 5 }));
        assert_eq!(event_push("gseen", &b).unwrap(), json!({ "type": "friends.gseen", "with": "g:abc", "uuid": U, "at": 5 }));
        assert_eq!(event_push("groupGone", &b).unwrap(), json!({ "type": "friends.groupGone", "id": "gone" }));
        assert_eq!(event_push("presence", &json!({})).unwrap(), json!({ "type": "friends.presence", "uuid": null, "presence": null }));
        assert!(event_push("mystery", &b).is_none());
    }

    #[test]
    fn ids_are_checked_before_any_call() {
        assert_eq!(uuid(&json!("1f2e3d4c-5b6a-4798-8a7b-6c5d4e3F2a1B")).as_deref(), Some(U));
        assert_eq!(uuid(&json!("g:0123456789abcdef")), None);
        assert_eq!(uuid(&Value::Null), None);
        assert_eq!(chat_key(&json!(G)).as_deref(), Some(G));
        assert_eq!(chat_key(&json!("g:0123456789ABCDEF")), None);
        assert_eq!(refused("friends.act", json!({ "uuid": U, "op": "delete" })), "bad_request");
        assert_eq!(planned("friends.act", json!({ "uuid": U, "op": "close" })).path, format!("/friends/{U}/close"));
        assert_eq!(refused("friends.act", json!({ "uuid": "x", "op": "accept" })), "bad_request");
        assert_eq!(refused("friends.history", json!({ "uuid": "../admin" })), "bad_uuid");
        assert_eq!(refused("friends.send", json!({ "text": "hi" })), "bad_uuid");
        assert_eq!(refused("friends.report", json!({ "uuid": G, "member": "nope" })), "bad_uuid");
        assert_eq!(refused("friends.group", json!({ "op": "add", "group": U, "uuid": U })), "bad_request");
        assert_eq!(refused("friends.group", json!({ "op": "explode", "group": G })), "bad_request");
        assert_eq!(plan("friends.read", &json!({ "uuid": "x" })), Some(Ok(None)));
        assert!(plan("friends.unknown", &json!({})).is_none());
    }

    #[test]
    fn calls_go_where_javas_go() {
        let p = planned("friends.request", json!({ "name": "  Steve " }));
        assert_eq!((p.method, p.path.as_str(), p.body), ("POST", "/friends/requests", Some(json!({ "name": "Steve" }))));
        let p = planned("friends.act", json!({ "uuid": U, "op": "block" }));
        assert_eq!((p.path, p.body), (format!("/friends/{U}/block"), None));
        let p = planned("friends.history", json!({ "uuid": G, "before": 1700000000000i64 }));
        assert_eq!((p.method, p.path.as_str()), ("GET", "/friends/groups/0123456789abcdef/messages?before=1700000000000"));
        assert_eq!(p.then, Then::History { uuid: G.into(), older: true });
        assert_eq!(planned("friends.history", json!({ "uuid": U, "before": "5" })).path, format!("/friends/{U}/messages"));
        let p = planned("friends.send", json!({ "uuid": U, "text": "hi", "nonce": "n1", "replyTo": "0123456789abcdef" }));
        assert_eq!(p.body, Some(json!({ "text": "hi", "replyTo": "0123456789abcdef" })));
        assert_eq!(planned("friends.send", json!({ "uuid": U, "text": "hi", "replyTo": "nope" })).body, Some(json!({ "text": "hi" })));
        assert_eq!(planned("friends.read", json!({ "uuid": G })).path, "/friends/groups/0123456789abcdef/read");
        let p = planned("friends.report", json!({ "uuid": U, "notes": "n", "reason": "spam", "block": true }));
        assert_eq!(p.body, Some(json!({ "notes": "n", "reason": "spam", "block": true })));
        let p = planned("friends.report", json!({ "uuid": G, "member": U, "block": true }));
        assert_eq!(p.body, Some(json!({ "notes": "", "reason": "", "uuid": U, "leave": true })));
        let p = planned("friends.group", json!({ "op": "create", "name": "Squad", "members": [U, "bad", 4] }));
        assert_eq!((p.path.as_str(), p.body), ("/friends/groups", Some(json!({ "members": [U], "name": "Squad" }))));
        let p = planned("friends.group", json!({ "op": "rename", "group": G, "name": "New" }));
        assert_eq!((p.method, p.path.as_str()), ("PUT", "/friends/groups/0123456789abcdef"));
        assert_eq!(planned("friends.group", json!({ "op": "leave", "group": G })).path, "/friends/groups/0123456789abcdef/leave");
        assert_eq!(planned("friends.group", json!({ "op": "delete", "group": G })).path, "/friends/groups/0123456789abcdef/delete");
        let p = planned("friends.settings", json!({ "settings": { "showServer": false, "appearOffline": "yes", "evil": true } }));
        assert_eq!((p.method, p.body), ("PUT", Some(json!({ "showServer": false }))));
    }

    #[test]
    fn answers_become_javas_pushes() {
        let ok = (200, json!({ "pending": true, "friends": false, "message": { "id": "m" }, "more": "true", "group": { "id": "g" }, "settings": { "showServer": true } }));
        assert_eq!(
            pushed(&Then::Request("Steve".into()), Some(&ok)).unwrap().to_string(),
            r#"{"type":"friends.result","op":"request","ok":true,"error":null,"name":"Steve","pending":true,"friends":false,"already":""}"#
        );
        assert_eq!(
            pushed(&Then::Request("Steve".into()), Some(&(404, json!({ "error": "no_such_player" })))).unwrap(),
            json!({ "type": "friends.result", "op": "request", "ok": false, "error": "no_such_player", "name": "Steve" })
        );
        assert_eq!(pushed(&Then::Act { op: "accept".into(), uuid: U.into() }, None).unwrap(), json!({ "type": "friends.result", "op": "accept", "ok": false, "error": "offline", "uuid": U }));
        assert_eq!(
            pushed(&Then::Sent { uuid: U.into(), nonce: "n1".into() }, Some(&ok)).unwrap().to_string(),
            format!(r#"{{"type":"friends.sent","uuid":"{U}","nonce":"n1","ok":true,"error":null,"message":{{"id":"m"}}}}"#)
        );
        assert_eq!(pushed(&Then::Sent { uuid: U.into(), nonce: "n1".into() }, Some(&(429, json!({})))).unwrap()["error"], "http_429");
        let h = pushed(&Then::History { uuid: U.into(), older: false }, Some(&ok)).unwrap();
        assert_eq!((h["more"].clone(), h["theirReadAt"].clone(), h["ok"].clone()), (json!(true), Value::Null, json!(true)));
        assert_eq!(pushed(&Then::History { uuid: U.into(), older: true }, None).unwrap(), json!({ "type": "friends.history", "uuid": U, "older": true, "ok": false }));
        assert_eq!(pushed(&Then::Group("create".into()), Some(&ok)).unwrap()["group"], json!({ "id": "g" }));
        assert_eq!(pushed(&Then::Settings, Some(&ok)).unwrap()["settings"], json!({ "showServer": true }));
        assert_eq!(pushed(&Then::Report(G.into()), Some(&ok)).unwrap()["blocked"], false);
        assert!(pushed(&Then::Silent, Some(&ok)).is_none());
    }

    #[test]
    fn group_events_keep_the_cached_snapshot_in_step() {
        let mut snap = json!({ "groups": [{ "id": "a", "name": "A" }, { "id": "b", "name": "B" }] });
        patch_groups(&mut snap, "group", &json!({ "group": { "id": "a", "name": "A2" } }));
        patch_groups(&mut snap, "group", &json!({ "group": { "id": "c", "name": "C" } }));
        patch_groups(&mut snap, "groupGone", &json!({ "id": "b" }));
        assert_eq!(snap, json!({ "groups": [{ "id": "a", "name": "A2" }, { "id": "c", "name": "C" }] }));
        assert_eq!(gone_group("/friends/groups/0123456789abcdef/delete"), Some("0123456789abcdef"));
        assert_eq!(gone_group("/friends/groups/0123456789abcdef/leave"), Some("0123456789abcdef"));
        assert_eq!(gone_group("/friends/groups/0123456789abcdef"), None);
        assert_eq!(gone_group("/friends/groups/0123456789abcdef/add"), None);
    }

    #[test]
    fn unread_counts_follow_messages_and_reads() {
        let f = "11111111-1111-1111-1111-111111111111";
        let mut snap = json!({ "uuid": U, "friends": [{ "uuid": f, "unread": 2 }], "chats": [{ "uuid": f, "unread": 2 }],
            "groups": [{ "id": "a", "unread": 0 }, { "id": "b", "unread": 1 }] });
        let fu = f.replace('-', "");
        patch_unread(&mut snap, "message", &json!({ "with": fu, "message": { "from": fu } }));
        patch_unread(&mut snap, "message", &json!({ "with": fu, "message": { "from": U } })); // our own: no count
        patch_unread(&mut snap, "gmessage", &json!({ "group": "a", "message": { "from": fu } }));
        patch_unread(&mut snap, "gmessage", &json!({ "group": "a", "message": { "from": "system" } }));
        assert_eq!(snap["friends"][0]["unread"], 3);
        assert_eq!(snap["chats"][0]["unread"], 3);
        assert_eq!(snap["groups"][0]["unread"], 1);
        set_unread(&mut snap, &read_key(&format!("/friends/{fu}/read")).unwrap(), None);
        patch_unread(&mut snap, "gread", &json!({ "group": "b", "at": 5 }));
        assert_eq!(snap["friends"][0]["unread"], 0);
        assert_eq!(snap["chats"][0]["unread"], 0);
        assert_eq!(snap["groups"][1]["unread"], 0);
        assert_eq!(read_key("/friends/groups/0123456789abcdef/read").as_deref(), Some("g:0123456789abcdef"));
        assert_eq!(read_key("/friends/groups/0123456789abcdef/delete"), None);
        assert_eq!(read_key("/friends/chats"), None);
    }

    #[test]
    fn heads_cover_every_list_and_badges_follow_the_ranks() {
        let snap = json!({
            "friends": [{ "uuid": U, "name": "A" }, { "uuid": U, "name": "A" }, { "uuid": "bad", "name": "B" }, { "uuid": U, "name": " " }],
            "incoming": [{ "uuid": "0".repeat(32), "name": "C" }],
            "chats": [{ "uuid": "2".repeat(32), "name": "E" }],
            "groups": [{ "members": [{ "uuid": "1".repeat(32), "name": "D" }] }, "junk"],
        });
        let rows = head_rows(&snap);
        assert_eq!(rows.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>(), ["A", "A", "C", "E", "D"]);
        assert_eq!(friend_uuids(&snap), [U]);
        assert_eq!(badge_of(&json!({ "developer": true, "gold": true })), json!({ "mark": "maroon", "color": "#B0303C" }));
        assert_eq!(badge_of(&json!({ "staff": true })), json!({ "mark": "crimson", "color": "#E5484D" }));
        assert_eq!(badge_of(&json!({ "creator": true, "betaTester": true, "gold": true })), json!({ "mark": "indigo", "color": "#6C63FF" }));
        assert_eq!(badge_of(&json!({ "betaTester": true })), json!({ "mark": "teal", "color": "#2AA9A0" }));
        assert_eq!(badge_of(&json!({ "gold": true })), json!({ "mark": "gold", "color": "#D1A74B" }));
        assert_eq!(badge_of(&json!({ "gold": true, "nameColor": { "mark": "rose", "hex": "#FF88AA" } })), json!({ "mark": "rose", "color": "#FF88AA" }));
        assert_eq!(badge_of(&json!({})), json!({ "mark": "green", "color": null }));
        let chose = |role: &str, id: &str, mark: Value| badge_of(&json!({ role: true, "nameColor": { "id": id, "mark": mark, "hex": "#68C8F8", "explicit": true } }))["mark"].clone();
        assert_eq!(chose("developer", "green", json!("green")), "green");
        assert_eq!(chose("developer", "teal", json!("teal")), "teal");
        assert_eq!(chose("developer", "sky", json!("blue")), "blue");
        assert_eq!(chose("betaTester", "crimson", json!("crimson")), "teal", "a role they no longer have");
        assert_eq!(chose("gold", "prismatic", Value::Null), "prismatic");
        assert_eq!(chose("other", "sky", json!("blue")), "green", "a Gold mark after Gold ended");
    }

    #[test]
    fn the_log_names_the_server() {
        let none = || None::<String>;
        assert_eq!(scan("[12:00:00] [Client thread/INFO]: Connecting to mc.Hypixel.net., 25565", none()).as_deref(), Some("mc.hypixel.net"));
        assert_eq!(scan("Connecting to play.example.org, 25570\r", none()).as_deref(), Some("play.example.org:25570"));
        assert_eq!(scan("[CHAT] Connecting to evil.example, 1", Some("a".into())).as_deref(), Some("a"));
        assert_eq!(scan("Starting integrated minecraft server version 1.8.9", Some("a".into())).as_deref(), Some(""));
        assert_eq!(scan("nothing here", Some("a".into())).as_deref(), Some("a"));
    }

    #[test]
    fn the_log_is_read_as_it_grows() {
        let dir = std::env::temp_dir().join(format!("sour-friends-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("latest.log");
        let mut tail = LogTail::default();
        assert_eq!(tail.server(None), None);
        assert_eq!(tail.server(Some(&log)), None, "no file yet");
        std::fs::write(&log, "boot\nConnecting to a.example, 25565\nConnecting to b.exam").unwrap();
        assert_eq!(tail.server(Some(&log)).as_deref(), Some("a.example"), "the half line waits");
        std::fs::write(&log, "boot\nConnecting to a.example, 25565\nConnecting to b.example, 25565\n").unwrap();
        assert_eq!(tail.server(Some(&log)).as_deref(), Some("b.example"));
        // Shorter = a new game session: start over.
        std::fs::write(&log, "boot\n").unwrap();
        assert_eq!(tail.server(Some(&log)), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
