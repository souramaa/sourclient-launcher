//! "Add account" end to end (`account.add` / `account.cancelSignIn` / `account.pasteBegin` / `account.pasteUrl`
//! and the in-game `account-request.json`): the dialog phases, the allow-list memory and its backend report, the
//! sign-in window, the save (replace by uuid, made active), the `/me` ask, the welcome, and the reply the game's
//! own dialog waits on. The Microsoft half is signin.rs's [`crate::signin::answer`].
//!
//! Rules: a second Add account CANCELS the first (it never refuses); a cancel or a supersede says
//! nothing (the person did it); backing out of Microsoft's page is "cancelled", not "failed"; the window flow
//! raises no launcher dialog until it is done or failed; the game's reply is written AFTER the roster export,
//! because "ok" is what makes the game switch to the token it reads off disk. No URL, code or token is logged.

use crate::msauth::{Chain, MsaConfig};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// Always on: the shell is the only thing that signs anyone in.
pub fn enabled() -> bool {
    true
}

const DEFAULT_CLIENT_ID: &str = "2efcaaf1-afd6-4272-83ff-37a8f18811c0";
const CANCELLED_REPLY: &str = "Sign-in was cancelled.";
const WINDOW_TIMEOUT: Duration = Duration::from_secs(10 * 60);
const BLOCK_MEMORY_MS: i64 = 7 * 24 * 60 * 60 * 1000;

/// One sign-in at a time; a new one bumps `gen`, which everything of the old one checks.
#[derive(Default)]
pub struct Flow {
    gen: AtomicU64,
    cancelled: AtomicU64,
    reply_dir: Mutex<Option<PathBuf>>,
    window: Mutex<Option<(u64, mpsc::Sender<WindowEvent>)>>,
}

enum WindowEvent {
    Code(String),
    Denied,
    Failed(String),
    Closed,
}

/// Why a sign-in did not produce an account.
enum Stop {
    /// Superseded, or cancelled from the launcher: nothing is said.
    Quiet,
    /// The person backed out of Microsoft's page (its own X, `access_denied`).
    BackedOut,
    Allowlist(String),
    Failed(String),
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn settings(app: &AppHandle) -> Value {
    app.state::<crate::state::StateHub>().get(&["settings"]).unwrap_or(Value::Null)
}

/// The configured Microsoft client id; the shipped registration when none is set.
fn client_id(s: &Value) -> String {
    let raw = text(&s["microsoftClientId"]);
    if raw.trim().is_empty() { DEFAULT_CLIENT_ID.into() } else { raw.trim().into() }
}

/// Whether the sign-in fallback is allowed: anything but "off" (blank reads "auto").
fn fallback_enabled(s: &Value) -> bool {
    text(&s["microsoftAuthFallback"]).trim().to_lowercase() != "off"
}

fn blocked_at(s: &Value) -> i64 {
    s["microsoftAllowlistBlockedAt"].as_i64().unwrap_or(0)
}

/// Whether an allow-list block is remembered: a block under seven days old.
fn block_remembered(s: &Value, now: i64) -> bool {
    let at = blocked_at(s);
    at > 0 && (0..BLOCK_MEMORY_MS).contains(&(now - at))
}

fn set_blocked_at(app: &AppHandle, at: i64) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = crate::actions::set_many(&app, vec![(vec!["settings".into(), "microsoftAllowlistBlockedAt".into()], json!(at))]).await;
    });
}

fn push(app: &AppHandle, payload: Value) {
    app.state::<crate::PushQueue>().push(app, payload);
}

fn push_phase(app: &AppHandle, phase: &str, extra: Map<String, Value>) {
    let mut payload = Map::new();
    payload.insert("type".into(), json!("signIn"));
    payload.insert("phase".into(), json!(phase));
    payload.extend(extra);
    push(app, Value::Object(payload));
}

fn toast(app: &AppHandle, message: &str) {
    push(app, json!({ "type": "toast", "message": message }));
}

fn push_account(app: &AppHandle) {
    let card = tauri::async_runtime::block_on(crate::accounts::card(app));
    push(app, json!({ "type": "account", "account": card }));
}

/// The game's reply: `<instance>/sourclient/account-response.json`, one flat line, newlines flattened.
pub fn write_game_response(instance: Option<&Path>, state: &str, message: &str, name: &str) {
    let Some(instance) = instance else { return };
    let esc = |raw: &str| raw.replace('\\', "\\\\").replace('"', "\\\"").replace(['\n', '\r'], " ");
    let body = format!("{{\"state\":\"{}\",\"message\":\"{}\",\"name\":\"{}\",\"at\":{}}}", esc(state), esc(message), esc(name), now_ms());
    let dir = instance.join("sourclient");
    let _ = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(dir.join("account-response.json"), body));
}

pub async fn handle(app: &AppHandle, action: &str, r: &Value) -> Option<Result<String, String>> {
    if !enabled() {
        return None;
    }
    match action {
        "account.add" => {
            let browser = r["browser"].as_str().is_some_and(|b| b.eq_ignore_ascii_case("true")) || r["browser"] == true;
            Some(Ok(start(app, browser, None).to_string()))
        }
        "account.cancelSignIn" => {
            cancel(app);
            Some(Ok(json!({ "ok": true }).to_string()))
        }
        "account.pasteBegin" => Some(Ok(paste_begin().to_string())),
        "account.pasteUrl" => Some(Ok(paste_finish(app, &text(&r["url"])).to_string())),
        _ => None,
    }
}

/// `account.add`. Answers at once; the sign-in runs on its own thread and reports through pushes.
pub fn start(app: &AppHandle, via_browser: bool, reply_dir: Option<PathBuf>) -> Value {
    let s = settings(app);
    // Only fatal with no fallback to carry it. (The getter never reads blank.)
    if client_id(&s).trim().is_empty() && !fallback_enabled(&s) {
        return json!({ "ok": false, "error": "No Microsoft client ID is configured yet \u{2014} set one on the Developer page." });
    }
    let flow = app.state::<Flow>();
    let gen = flow.gen.fetch_add(1, Ordering::SeqCst) + 1; // supersedes whatever was running
    *flow.reply_dir.lock().unwrap() = reply_dir.clone();
    let app = app.clone();
    let spawned = std::thread::Builder::new().name("sour-web-signin".into()).spawn(move || run(&app, gen, via_browser, reply_dir));
    if let Err(e) = spawned {
        return json!({ "ok": false, "error": format!("Could not start the sign-in: {e}") });
    }
    json!({ "ok": true })
}

/// `account.cancelSignIn`: stop the waiting sign-in; tell a waiting game; say nothing in the launcher.
pub fn cancel(app: &AppHandle) {
    let flow = app.state::<Flow>();
    let gen = flow.gen.load(Ordering::SeqCst);
    flow.cancelled.store(gen, Ordering::SeqCst);
    slog!("[SourAuth] sign-in cancelled from the launcher");
    let reply = flow.reply_dir.lock().unwrap().take();
    write_game_response(reply.as_deref(), "failed", CANCELLED_REPLY, "");
    close_window(app);
}

fn stale(app: &AppHandle, gen: u64) -> bool {
    let flow = app.state::<Flow>();
    flow.gen.load(Ordering::SeqCst) != gen || flow.cancelled.load(Ordering::SeqCst) == gen
}

fn run(app: &AppHandle, gen: u64, via_browser: bool, reply_dir: Option<PathBuf>) {
    let mut primary_outcome: Option<bool> = None;
    let result = with_fallback(app, gen, via_browser, reply_dir.as_deref(), &mut primary_outcome);
    close_window(app);
    conclude(app, gen, reply_dir, result, primary_outcome);
}

// ---- sign in through the person's own browser, then paste the address it ends on ----
//
// Our own registration is down, so the sign-in rides Minecraft's official launcher id, and that id may only
// return to https://login.live.com/oauth20_desktop.srf - never to a localhost page we could listen on. In the
// sign-in WINDOW we read that address ourselves; in the person's own browser (their saved Microsoft session,
// passkeys, password manager) nothing can, so they copy the blank page's address back to us. The code in it is
// single-use and short-lived, and is exchanged exactly like the window's.

/// `account.pasteBegin`: open the official sign-in page in the system browser.
fn paste_begin() -> Value {
    let ends = crate::msauth::Endpoints::live();
    let client = match crate::http::Client::new() {
        Ok(c) => c,
        Err(e) => return json!({ "ok": false, "error": e }),
    };
    let chain = Chain { client: &client, ends: &ends, steps: None };
    let url = chain.legacy_authorize_url(true);
    slog!("[SourAuth] paste sign-in: opening the sign-in page in the system browser");
    match open_browser(&url) {
        Ok(()) => json!({ "ok": true }),
        Err(e) => json!({ "ok": false, "error": format!("Could not open your browser: {e}") }),
    }
}

/// The code out of a pasted address, or why there is none. Pure, so the shapes people paste are testable.
pub fn code_from_pasted(raw: &str) -> Result<String, String> {
    let url = raw.trim().trim_matches(|c| c == '"' || c == '\'' || c == '<' || c == '>');
    let lower = url.to_ascii_lowercase();
    let Some(at) = lower.find("oauth20_desktop.srf") else {
        return Err("That is not the right address. After signing in the page goes blank: copy the address of THAT page (it starts with https://login.live.com/oauth20_desktop.srf).".into());
    };
    let host_ok = lower[..at] == *"https://login.live.com/" || lower[..at] == *"login.live.com/";
    if !host_ok {
        return Err("That address is not from login.live.com.".into());
    }
    let query = url[at..].split_once('?').map(|(_, q)| q.split('#').next().unwrap_or("")).unwrap_or("");
    let params = crate::msauth::parse_query(query);
    let get = |k: &str| params.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone());
    if let Some(code) = get("code").filter(|c| !c.trim().is_empty()) {
        return Ok(code);
    }
    match get("error") {
        Some(e) if e == "access_denied" => Err("You said no on the Microsoft page, so nothing changed.".into()),
        Some(e) => Err(format!("Microsoft sign-in failed: {}", get("error_description").filter(|d| !d.trim().is_empty()).unwrap_or(e))),
        None => Err("That address has no sign-in code in it yet. Copy it once the page has gone blank.".into()),
    }
}

/// `account.pasteUrl`: check the paste at once (a bad one answers in the dialog), then exchange on a thread.
fn paste_finish(app: &AppHandle, raw: &str) -> Value {
    let code = match code_from_pasted(raw) {
        Ok(code) => code,
        Err(why) => return json!({ "ok": false, "error": why }),
    };
    let flow = app.state::<Flow>();
    let gen = flow.gen.fetch_add(1, Ordering::SeqCst) + 1;
    *flow.reply_dir.lock().unwrap() = None;
    let app = app.clone();
    let spawned = std::thread::Builder::new().name("sour-paste-signin".into()).spawn(move || {
        slog!("[SourAuth] paste sign-in: code received");
        push_phase(&app, "working", Map::new());
        let result = (|| {
            let ends = crate::msauth::Endpoints::live();
            let client = crate::http::Client::new().map_err(Stop::Failed)?;
            let chain = Chain { client: &client, ends: &ends, steps: None };
            let ask = json!({ "cmd": "signin.legacyCode", "code": code });
            outcome(&app, gen, crate::signin::answer(&chain, &ask, &|_| Ok(()), &|| stale(&app, gen), &crate::profiles::new_uuid(), now_ms()))
        })();
        conclude(&app, gen, None, result, None);
    });
    match spawned {
        Ok(_) => json!({ "ok": true }),
        Err(e) => json!({ "ok": false, "error": format!("Could not start the sign-in: {e}") }),
    }
}

/// The end of every sign-in: say why it stopped, or save the account and announce it.
fn conclude(app: &AppHandle, gen: u64, reply_dir: Option<PathBuf>, result: Result<Value, Stop>, primary_outcome: Option<bool>) {
    let finish = |app: &AppHandle| {
        let flow = app.state::<Flow>();
        if flow.gen.load(Ordering::SeqCst) == gen {
            *flow.reply_dir.lock().unwrap() = None;
        }
    };
    let fresh = match result {
        Ok(account) => account,
        Err(stop) => {
            if stale(app, gen) {
                finish(app);
                return; // superseded or cancelled: the newer attempt (or the person) has the dialog
            }
            match stop {
                Stop::Quiet => {}
                Stop::BackedOut => {
                    push_phase(app, "cancelled", Map::new());
                    write_game_response(reply_dir.as_deref(), "failed", CANCELLED_REPLY, "");
                }
                Stop::Allowlist(mut detail) | Stop::Failed(mut detail) => {
                    if detail.contains("redirect_uri") {
                        detail.push_str(" \u{2014} check Developer > Redirect URI matches the one registered in Entra.");
                    }
                    let mut why = Map::new();
                    why.insert("detail".into(), json!(detail));
                    push_phase(app, "failed", why);
                    toast(app, &format!("Sign-in failed: {detail}"));
                    write_game_response(reply_dir.as_deref(), "failed", &detail, "");
                }
            }
            finish(app);
            return;
        }
    };

    let hub = app.state::<crate::state::StateHub>();
    let uuid = text(&fresh["uuid"]);
    let already = hub.get(&["accounts"]).and_then(|v| v.as_array().cloned()).unwrap_or_default().iter()
        .any(|a| !text(&a["uuid"]).trim().is_empty() && text(&a["uuid"]) == uuid);
    let stored = crate::session::stored_account(&fresh, &crate::dpapi::protect);
    match hub.add_account(stored.clone()) {
        Ok(Some(_)) => {}
        Ok(None) => slog!("[SourAuth] the new account was not saved (no id)"),
        Err(e) => slog!("[SourAuth] the new account was not saved: {e}"),
    }
    slog!("[SourAuth] signed in{}", if already { " (already on the list - refreshed)" } else { "" });
    report_allowlist_outcome(app, &stored, primary_outcome);
    // Push once before asking the backend (drops the gate, "Logging in..."), once after with the real tier.
    push_account(app);
    let _ = crate::meinfo::fetch(app, &stored);
    let mut who = Map::new();
    who.insert("name".into(), json!(text(&fresh["displayName"])));
    who.insert("alreadyAdded".into(), json!(already));
    let card = tauri::async_runtime::block_on(crate::accounts::card(app));
    who.insert("head".into(), card["head"].clone());
    who.insert("tier".into(), card["tier"].clone());
    push_phase(app, "done", who);
    push(app, json!({ "type": "account", "account": card }));
    if let Some(dir) = reply_dir.as_deref() {
        crate::accounts::export_roster(app, dir);
    }
    write_game_response(reply_dir.as_deref(), "ok", "Signed in to Sour Client.", &text(&fresh["displayName"]));
    finish(app);
}

/// Sign in with the fallback. The shell always has the sign-in window, so with the fallback allowed this is the
/// window flow; without it, our own registration in the system browser, and its 403 is the answer.
fn with_fallback(app: &AppHandle, gen: u64, via_browser: bool, reply_dir: Option<&Path>, primary: &mut Option<bool>) -> Result<Value, Stop> {
    let fallback_allowed = fallback_enabled(&settings(app));
    if fallback_allowed {
        prime_allowlist_memory(app);
    }
    if via_browser && fallback_allowed {
        slog!("[SourAuth] sign-in in the system browser, asked for by the person");
        return via_fallback(app, gen, reply_dir);
    }
    if fallback_allowed {
        return in_window(app, gen, reply_dir, primary);
    }
    push_phase(app, "opening", Map::new());
    toast(app, "Check your browser to finish signing in.");
    let s = settings(app);
    match interactive(app, gen, &s, &|url| open_browser(url)) {
        Ok(account) => {
            *primary = Some(true);
            if blocked_at(&s) != 0 {
                set_blocked_at(app, 0);
            }
            toast(app, "Microsoft sign-in complete. Validating Minecraft ownership...");
            Ok(account)
        }
        Err(stop) => Err(stop),
    }
}

/// Sign in in the window: the remembered block skips our registration; its 403 continues in the SAME window, whose
/// cookie jar now holds the account just chosen.
fn in_window(app: &AppHandle, gen: u64, reply_dir: Option<&Path>, primary: &mut Option<bool>) -> Result<Value, Stop> {
    let s = settings(app);
    let skip_primary = block_remembered(&s, now_ms()) || client_id(&s).trim().is_empty();
    let rx = open_window_channel(app, gen);
    write_game_response(reply_dir, "opening", "Sign in with Microsoft in the window that just opened.", "");
    let on_top = reply_dir.is_some();
    let mut chained = false;
    if !skip_primary {
        let navigate = |url: &str| -> Result<(), String> {
            navigate_window(app, gen, url, on_top);
            Ok(())
        };
        match interactive(app, gen, &s, &navigate) {
            Ok(account) => {
                *primary = Some(true);
                if blocked_at(&s) != 0 {
                    set_blocked_at(app, 0);
                }
                return Ok(account);
            }
            Err(Stop::Allowlist(_)) => {
                *primary = Some(false);
                set_blocked_at(app, now_ms());
                slog!("[SourAuth] ALLOWLIST 403 from our own registration - continuing in the same sign-in window");
                chained = true;
            }
            Err(other) => return Err(other),
        }
    } else {
        slog!("[SourAuth] sign-in window: skipping our own registration (refused recently)");
    }
    let url = crate::msauth::Endpoints::live();
    let client = crate::http::Client::new().map_err(Stop::Failed)?;
    let chain = Chain { client: &client, ends: &url, steps: None };
    navigate_window(app, gen, &chain.legacy_authorize_url(!chained), on_top);
    let code = await_code(app, gen, &rx)?;
    let ask = json!({ "cmd": "signin.legacyCode", "code": code });
    outcome(app, gen, crate::signin::answer(&chain, &ask, &|_| Ok(()), &|| stale(app, gen), &crate::profiles::new_uuid(), now_ms()))
}

/// The device-code fallback: the code on screen, then the page in the person's browser, then the wait.
fn via_fallback(app: &AppHandle, gen: u64, reply_dir: Option<&Path>) -> Result<Value, Stop> {
    let ends = crate::msauth::Endpoints::live();
    let client = crate::http::Client::new().map_err(Stop::Failed)?;
    let chain = Chain { client: &client, ends: &ends, steps: None };
    let none = |_: &str| -> Result<(), String> { Ok(()) };
    let begun = crate::signin::answer(&chain, &json!({ "cmd": "signin.fallbackBegin" }), &none, &|| stale(app, gen), "", now_ms());
    if begun["outcome"] != "ok" {
        return Err(stop_of(app, gen, &begun));
    }
    let start = begun["start"].clone();
    let mut extra = Map::new();
    extra.insert("code".into(), start["userCode"].clone());
    // The short address people can type; the page opened carries the code and the account picker.
    extra.insert("url".into(), json!("microsoft.com/link"));
    push_phase(app, "code", extra);
    if open_browser(&text(&start["verificationUri"])).is_err() {
        slog!("[SourAuth] could not open the code page automatically; the code is shown in the launcher");
    }
    write_game_response(reply_dir, "opening", &format!("Enter the code {} at {}", text(&start["userCode"]), text(&start["verificationUri"])), "");
    let ask = json!({ "cmd": "signin.fallbackPoll", "start": start });
    let account = outcome(app, gen, crate::signin::answer(&chain, &ask, &none, &|| stale(app, gen), &crate::profiles::new_uuid(), now_ms()))?;
    push_phase(app, "working", Map::new());
    Ok(account)
}

/// Our own registration (the loopback flow), its page opened by `open`.
fn interactive(app: &AppHandle, gen: u64, s: &Value, open: &dyn Fn(&str) -> Result<(), String>) -> Result<Value, Stop> {
    let ends = crate::msauth::Endpoints::live();
    let client = crate::http::Client::new().map_err(Stop::Failed)?;
    let chain = Chain { client: &client, ends: &ends, steps: None };
    let authority = text(&s["microsoftAuthority"]);
    let redirect = text(&s["microsoftRedirectUri"]);
    let scopes = text(&s["microsoftScopes"]);
    let cfg = MsaConfig {
        client_id: client_id(s),
        authority: if authority.trim().is_empty() { "https://login.microsoftonline.com/consumers/".into() } else { authority },
        redirect_uri: if redirect.trim().is_empty() { "http://localhost:53682/callback".into() } else { redirect },
        scopes: crate::msauth::normalized_scopes(if scopes.trim().is_empty() { "xboxlive.signin xboxlive.offline_access" } else { scopes.trim() }),
    };
    let ask = json!({ "cmd": "signin.interactive", "clientId": cfg.client_id, "authority": cfg.authority,
                      "redirectUri": cfg.redirect_uri, "scopes": cfg.scopes });
    outcome(app, gen, crate::signin::answer(&chain, &ask, open, &|| stale(app, gen), &crate::profiles::new_uuid(), now_ms()))
}

fn outcome(app: &AppHandle, gen: u64, answer: Value) -> Result<Value, Stop> {
    if answer["outcome"] == "ok" {
        return Ok(answer["account"].clone());
    }
    Err(stop_of(app, gen, &answer))
}

fn stop_of(app: &AppHandle, gen: u64, answer: &Value) -> Stop {
    if stale(app, gen) || answer["outcome"] == "cancelled" {
        return Stop::Quiet;
    }
    let message = text(&answer["message"]);
    if answer["outcome"] == "allowlist" { Stop::Allowlist(message) } else { Stop::Failed(message) }
}

/// The backend's view of our registration sets the local allow-list memory, so a fresh install
/// goes straight to the fallback while it is blocked. "unknown" leaves it alone.
fn prime_allowlist_memory(app: &AppHandle) {
    let s = settings(app);
    let base = crate::cloak::base_url(app);
    let id = client_id(&s);
    if base.is_empty() || id.trim().is_empty() {
        return;
    }
    let Ok(client) = crate::http::Client::new() else { return };
    let url = format!("{base}/auth/appid-status?clientId={}", crate::msauth::enc(id.trim()));
    let status = match client.exchange("GET", &url, None, None) {
        Ok((200, body)) => crate::jjson::parse(&body).ok().and_then(|j| j.get("state").and_then(|v| v.str().map(String::from))).unwrap_or_default(),
        _ => String::new(),
    };
    if status == "blocked" && !block_remembered(&s, now_ms()) {
        set_blocked_at(app, now_ms());
        slog!("[SourAuth] backend says our registration is blocked - sign-in will use the fallback");
    } else if status == "ok" && blocked_at(&s) != 0 {
        set_blocked_at(app, 0);
        slog!("[SourAuth] backend says our registration works again - trying it first");
    }
}

/// Report what this sign-in learned about our registration, for the next launcher.
fn report_allowlist_outcome(app: &AppHandle, account: &Value, outcome: Option<bool>) {
    let Some(ok) = outcome else { return };
    let id = client_id(&settings(app));
    let app = app.clone();
    let account = account.clone();
    std::thread::spawn(move || {
        let Some((base, token)) = crate::bsession::bearer_for(&app, &account, false) else { return };
        let Ok(client) = crate::http::Client::new() else { return };
        let body = json!({ "clientId": id.trim(), "state": if ok { "ok" } else { "blocked" } }).to_string();
        let header = format!("Authorization: Bearer {token}\r\nContent-Type: application/json");
        match client.exchange("POST", &format!("{base}/auth/appid-status"), Some(&header), Some(body.as_bytes())) {
            Ok((200 | 404, _)) => {}
            Ok((status, _)) => crate::bsession::backend_log(&data_dir(&app), &[format!("appid-status report -> {status}")]),
            Err(e) => crate::bsession::backend_log(&data_dir(&app), &[format!("appid-status report failed: {e}")]),
        }
    });
}

fn data_dir(app: &AppHandle) -> String {
    text(&settings(app)["dataDirectory"])
}

// ---- the sign-in window (shell.rs draws it) ----

fn open_window_channel(app: &AppHandle, gen: u64) -> mpsc::Receiver<WindowEvent> {
    let (tx, rx) = mpsc::channel();
    *app.state::<Flow>().window.lock().unwrap() = Some((gen, tx));
    rx
}

fn navigate_window(app: &AppHandle, gen: u64, url: &str, on_top: bool) {
    crate::shell::handle_command(app, json!({ "cmd": "signin.navigate", "url": url, "gen": gen, "onTop": on_top,
                                               "redirectPrefix": crate::msauth::LEGACY_DESKTOP_REDIRECT }));
    slog!("[SourAuth] sign-in window open (Tauri, InPrivate)");
}

fn close_window(app: &AppHandle) {
    let taken = app.state::<Flow>().window.lock().unwrap().take();
    if taken.is_some() {
        crate::shell::handle_command(app, json!({ "cmd": "signin.close" }));
    }
}

/// Wait for the code the window's redirect carried; a close, a denial, a cancel or ten minutes end it.
fn await_code(app: &AppHandle, gen: u64, rx: &mpsc::Receiver<WindowEvent>) -> Result<String, Stop> {
    let deadline = std::time::Instant::now() + WINDOW_TIMEOUT;
    loop {
        if stale(app, gen) {
            return Err(Stop::Quiet);
        }
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return Err(Stop::Failed("The sign-in window timed out. Try again from the account menu.".into()));
        }
        match rx.recv_timeout(left.min(Duration::from_millis(250))) {
            Ok(WindowEvent::Code(code)) => return Ok(code),
            Ok(WindowEvent::Denied) => return Err(Stop::BackedOut),
            Ok(WindowEvent::Failed(why)) => return Err(Stop::Failed(why)),
            Ok(WindowEvent::Closed) => return Err(Stop::Quiet),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(Stop::Quiet),
        }
    }
}

/// shell.rs: the window navigated to the legacy redirect. True = it was ours.
pub fn window_redirect(app: &AppHandle, url: &str, gen: u64) -> bool {
    if !url.starts_with(crate::msauth::LEGACY_DESKTOP_REDIRECT) {
        return false;
    }
    let flow = app.state::<Flow>();
    let guard = flow.window.lock().unwrap();
    let Some((current, tx)) = guard.as_ref() else { return false };
    if *current != gen {
        slog!("[SourAuth] ignoring an event from superseded sign-in window {gen}");
        return false;
    }
    let query = url.split_once('?').map(|(_, q)| q.split('#').next().unwrap_or("")).unwrap_or("");
    let params = crate::msauth::parse_query(query);
    let get = |k: &str| params.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone());
    let event = match get("code").filter(|c| !c.trim().is_empty()) {
        Some(code) => {
            slog!("[SourAuth] sign-in window: code received");
            WindowEvent::Code(code)
        }
        None => {
            let error = get("error");
            slog!("[SourAuth] sign-in window: Microsoft returned {}", error.as_deref().unwrap_or("null"));
            if error.as_deref() == Some("access_denied") {
                WindowEvent::Denied
            } else {
                let detail = get("error_description").filter(|d| !d.trim().is_empty()).or(error).unwrap_or_else(|| "no code came back".into());
                WindowEvent::Failed(format!("Microsoft sign-in failed: {detail}"))
            }
        }
    };
    let _ = tx.send(event);
    true
}

/// shell.rs: the person closed the window: cancel, then say "cancelled".
pub fn window_closed(app: &AppHandle, gen: u64) {
    let current = app.state::<Flow>().window.lock().unwrap().as_ref().map(|(g, _)| *g);
    if current != Some(gen) {
        return; // a window we closed ourselves, or a superseded one
    }
    slog!("[SourAuth] sign-in window closed by the user");
    if let Some((_, tx)) = app.state::<Flow>().window.lock().unwrap().take() {
        let _ = tx.send(WindowEvent::Closed);
    }
    cancel(app);
    push_phase(app, "cancelled", Map::new());
}

/// `Desktop.browse` for the sign-in pages: https only.
fn open_browser(url: &str) -> Result<(), String> {
    if !url.to_ascii_lowercase().starts_with("https://") && !url.to_ascii_lowercase().starts_with("http://localhost") && !url.to_ascii_lowercase().starts_with("http://127.0.0.1") {
        return Err("refusing to open a non-https page".into());
    }
    #[cfg(windows)]
    {
        use windows::core::HSTRING;
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let code = unsafe { ShellExecuteW(None, &HSTRING::from("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL) };
        if (code.0 as isize) <= 32 {
            return Err(format!("ShellExecute error {}", code.0 as isize));
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        crate::unixdesk::open(url)
    }
}

// ---- the in-game requests ----

/// `<instance>/sourclient/account-request.json`: add / remove / refresh, consumed BEFORE it is acted on (a
/// request left on disk through a failed sign-in would reopen the browser every two seconds). Called by
/// ingame.rs's 2 s poll while a game runs. Returns a short status, for the log.
pub fn apply_game_request(app: &AppHandle, instance: &Path) -> Option<String> {
    let file = instance.join("sourclient").join("account-request.json");
    if !file.is_file() {
        return None;
    }
    let request = std::fs::read_to_string(&file).ok().and_then(|t| crate::jjson::parse(&t).ok())?;
    if std::fs::remove_file(&file).is_err() {
        return None; // cannot consume it, so do NOT act on it
    }
    let field = |k: &str| request.get(k).and_then(|v| v.str().map(String::from)).unwrap_or_default();
    match field("action").as_str() {
        "add" => {
            write_game_response(Some(instance), "opening", "Check your browser to finish signing in.", "");
            let answer = start(app, field("browser").eq_ignore_ascii_case("true"), Some(instance.to_path_buf()));
            if let Some(failure) = answer["error"].as_str() {
                *app.state::<Flow>().reply_dir.lock().unwrap() = None;
                write_game_response(Some(instance), "failed", failure, "");
                return Some(failure.to_string());
            }
            Some("Opening sign-in in your browser".into())
        }
        "remove" => {
            let uuid = field("uuid");
            let accounts = app.state::<crate::state::StateHub>().get(&["accounts"]).and_then(|v| v.as_array().cloned()).unwrap_or_default();
            let target = accounts.iter().find(|a| !text(&a["uuid"]).trim().is_empty() && text(&a["uuid"]).eq_ignore_ascii_case(&uuid))?.clone();
            let id = text(&target["id"]);
            let _ = tauri::async_runtime::block_on(crate::accounts::handle(app, "account.remove", &json!({ "id": id })));
            Some(format!("Removed {}", text(&target["displayName"])))
        }
        "refresh" => {
            let uuid = field("uuid");
            let accounts = app.state::<crate::state::StateHub>().get(&["accounts"]).and_then(|v| v.as_array().cloned()).unwrap_or_default();
            let Some(target) = accounts.iter().find(|a| !text(&a["uuid"]).trim().is_empty() && text(&a["uuid"]).eq_ignore_ascii_case(&uuid)).cloned() else {
                write_game_response(Some(instance), "failed", "That account is not in the launcher any more.", "");
                return Some("Unknown account".into());
            };
            let who = text(&target["displayName"]);
            let said = who.clone();
            write_game_response(Some(instance), "opening", "Refreshing your session...", &who);
            let app = app.clone();
            let instance = instance.to_path_buf();
            std::thread::Builder::new()
                .name("Sour-GameTokenRefresh".into())
                .spawn(move || {
                    let refreshed = refresh_now_for(&app, &target);
                    if refreshed {
                        crate::accounts::export_roster(&app, &instance);
                        write_game_response(Some(&instance), "ok", "Session refreshed.", &who);
                    } else {
                        write_game_response(Some(&instance), "failed", "Could not refresh that session. Sign in again from the launcher.", &who);
                    }
                })
                .ok();
            Some(format!("Refreshing {said}"))
        }
        _ => None,
    }
}

/// A session refresh for the game's "refresh" row: tokens revealed, the shared budget and in-flight flag, the
/// save. True when the account now holds a usable token.
fn refresh_now_for(app: &AppHandle, stored: &Value) -> bool {
    let mut account = stored.clone();
    for key in ["accessToken", "refreshToken"] {
        account[key] = json!(crate::dpapi::reveal(&text(&stored[key])));
    }
    let s = settings(app);
    let cfg = MsaConfig {
        client_id: client_id(&s),
        authority: text(&s["microsoftAuthority"]),
        scopes: crate::msauth::normalized_scopes(&text(&s["microsoftScopes"])),
        redirect_uri: String::new(),
    };
    let Ok(client) = crate::http::Client::new() else { return false };
    let ends = crate::msauth::Endpoints::live();
    let chain = Chain { client: &client, ends: &ends, steps: None };
    let now = now_ms();
    let sessions = app.state::<crate::session::Sessions>();
    let new_id = crate::profiles::new_uuid();
    match sessions.refresh_now(&account, now, &|line| slog!("{line}"), &|a| crate::session::refresh_minecraft_access(&chain, &cfg, a, &new_id, now)) {
        crate::session::Refresh::Adopted(fresh) => {
            crate::session::persist(app, &fresh);
            true
        }
        crate::session::Refresh::Unchanged => crate::session::has_valid_access_token(&account, now),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_read_through_javas_getters() {
        let s = json!({ "microsoftClientId": "  ", "microsoftAuthFallback": " OFF " });
        assert_eq!(client_id(&s), DEFAULT_CLIENT_ID);
        assert!(!fallback_enabled(&s));
        assert!(fallback_enabled(&json!({})));
        let now = 10 * BLOCK_MEMORY_MS;
        assert!(block_remembered(&json!({ "microsoftAllowlistBlockedAt": now - 1000 }), now));
        assert!(!block_remembered(&json!({ "microsoftAllowlistBlockedAt": now - BLOCK_MEMORY_MS }), now));
        assert!(!block_remembered(&json!({ "microsoftAllowlistBlockedAt": now + 1000 }), now), "a clock that went back forgets it");
        assert!(!block_remembered(&json!({}), now));
    }

    #[test]
    fn a_pasted_address_gives_its_code_or_says_why() {
        assert_eq!(code_from_pasted(" https://login.live.com/oauth20_desktop.srf?code=M.C5_B%2B1&lc=1033 "), Ok("M.C5_B+1".into()));
        assert_eq!(code_from_pasted("\"https://login.live.com/oauth20_desktop.srf?lc=1033&code=M.X#\""), Ok("M.X".into()));
        assert!(code_from_pasted("https://login.live.com/oauth20_desktop.srf?error=access_denied").unwrap_err().contains("said no"));
        assert!(code_from_pasted("https://login.live.com/oauth20_desktop.srf?lc=1033").unwrap_err().contains("no sign-in code"));
        assert!(code_from_pasted("https://evil.example/login.live.com/oauth20_desktop.srf?code=1").unwrap_err().contains("not from login.live.com"));
        assert!(code_from_pasted("hello").unwrap_err().contains("not the right address"));
    }

    #[test]
    fn the_game_reply_is_one_flat_line() {
        let dir = std::env::temp_dir().join(format!("sour-signflow-{}", std::process::id()));
        write_game_response(Some(&dir), "failed", "line one\nsaid \"no\" \\ here", "Ab_1");
        let body = std::fs::read_to_string(dir.join("sourclient").join("account-response.json")).unwrap();
        assert!(body.starts_with("{\"state\":\"failed\",\"message\":\"line one said \\\"no\\\" \\\\ here\",\"name\":\"Ab_1\",\"at\":"));
        assert!(!body.contains('\n'));
        let _ = std::fs::remove_dir_all(dir);
    }
}
