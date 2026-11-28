//! The Skin tab of the Cosmetics page (the `skin.*` actions).
//!
//! Three ways to a new skin - one of YOUR SKINS (PNG files in `<dataDir>/skins`), a PLAYER'S skin found by
//! name, the other ARM width on the skin already worn - plus REVERT to the skin the account wore before its
//! first change here. Every change goes to Mojang's own profile API, so it is the account's real skin.
//!
//! Anything that talks to Mojang answers `ok` at once and reports by push (`skin.result` / `skin.found` /
//! `skin.current`); one `busy` latch, so two clicks never race two uploads.
//!
//! The library is the folder: every 64x64 (or 64x32) picture in it is a skin. Beside the files only
//! `arms.properties` (the arm width chosen for each) and `skin-original.properties` (Revert), both in the
//! `.properties` format existing installs already use.
//!
//! THE TOKEN goes in the Authorization header and nowhere else: never a log line, never a message. It comes
//! from the active account, whose stale session is renewed first.

use crate::exports::Image;
use crate::layout::OMap;
use base64::Engine;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

const PROFILE: &str = "https://api.minecraftservices.com/minecraft/profile";
const NAME_LOOKUP: &str = "https://api.mojang.com/users/profiles/minecraft/";
const SESSION: &str = "https://sessionserver.mojang.com/session/minecraft/profile/";
/// The only host a skin image is ever fetched from.
const TEXTURE_HOST: &str = "textures.minecraft.net";
/// A real skin PNG is a few KB. This bounds what a drag-and-drop can make the launcher decode.
pub const MAX_SKIN_BYTES: usize = 256 * 1024;
/// A folder somebody points at a texture-pack dump must not become a 5,000-tile page.
const LIBRARY_MAX: usize = 240;
const STEVE_ENTRY: &str = "assets/minecraft/textures/entity/steve.png";
const ARMS_COMMENT: &str = "Sour Client skins: the arm width chosen for each saved skin";
const ORIGINALS_COMMENT: &str = "Sour Client skin changer: the skin each account wore before its first change here";

#[derive(Default)]
pub struct Skins {
    busy: AtomicBool,
    /// The last player found by name, held so "wear it" and "save it" need no second lookup.
    last_found: Mutex<Option<FoundSkin>>,
}

#[derive(Clone)]
pub struct FoundSkin {
    pub name: String,
    pub url: Option<String>,
    pub slim: bool,
    /// None = they wear the default skin.
    pub png: Option<Vec<u8>>,
}

/// Mojang (or this file) said no: a sentence for the page, and the HTTP status (0 when the refusal is ours).
pub type Refused = (String, u32);

fn no(message: impl Into<String>) -> Refused {
    (message.into(), 0)
}

pub async fn handle(app: &AppHandle, action: &str, r: &Value) -> Option<Result<String, String>> {
    if !crate::accounts::enabled() {
        return None;
    }
    let ok = json!({ "ok": true }).to_string();
    let lib = library_dir(app);
    Some(Ok(match action {
        "skin.data" => {
            let a = app.clone();
            tauri::async_runtime::spawn_blocking(move || push(&a, json!({ "type": "skin.current", "current": current(&a) })));
            data(app).to_string()
        }
        "skin.lookup" => {
            let (a, name) = (app.clone(), sval(r, "name", ""));
            tauri::async_runtime::spawn_blocking(move || {
                let (payload, found) = lookup_push(&Mojang { send: &live_send }, &name);
                *a.state::<Skins>().last_found.lock().unwrap() = found;
                push(&a, payload);
            });
            ok
        }
        "skin.add" => match add(&lib, &sval(r, "name", "skin.png"), &sval(r, "data", ""), r["slim"] == true) {
            Ok(id) => with_added(data(app), &id),
            Err(message) => refuse(&message),
        },
        "skin.saveFound" => {
            let held = app.state::<Skins>().last_found.lock().unwrap().clone();
            match save_found(&lib, held.as_ref()) {
                Ok(id) => with_added(data(app), &id),
                Err(message) => refuse(&message),
            }
        }
        "skin.delete" => match delete(&lib, &sval(r, "id", "")) {
            Ok(()) => data(app).to_string(),
            Err(message) => refuse(&message),
        },
        "skin.arms" => {
            set_arms(&lib, &sval(r, "id", ""), r["slim"] == true);
            data(app).to_string()
        }
        "skin.apply" => start(app, Job::Apply { source: sval(r, "source", ""), id: sval(r, "id", ""), slim: r["slim"] == true }),
        "skin.revert" => start(app, Job::Revert),
        "skin.openFolder" => {
            if let Err(e) = std::fs::create_dir_all(&lib).map_err(|e| e.to_string()).and_then(|_| crate::profiles::open_folder(&lib)) {
                result(app, false, &format!("Could not open the skins folder: {e}"), None);
            }
            ok
        }
        _ => return None,
    }))
}

// ---- what the page shows --------------------------------------------------------------------------

fn data(app: &AppHandle) -> Value {
    let lib = library_dir(app);
    let account = active(app);
    json!({
        "ok": true,
        "signedIn": account.is_some(),
        "name": account.as_ref().and_then(|a| a["displayName"].as_str()).unwrap_or(""),
        "canRevert": can_revert(&lib, account.as_ref()),
        "busy": app.state::<Skins>().busy.load(Ordering::SeqCst),
        "library": library(&lib),
        "folder": lib.to_string_lossy(),
    })
}

fn with_added(mut payload: Value, id: &str) -> String {
    payload["added"] = json!(id);
    payload.to_string()
}

fn can_revert(lib: &Path, account: Option<&Value>) -> bool {
    account.is_some_and(|a| original(&lib.join("skin-original.properties"), &text(&a["uuid"])).is_some())
}

/// Every skin in the folder, newest first: `{id, name, src, slim}`. `slim` is the player's choice if one was made,
/// otherwise what the picture was drawn for.
pub fn library(dir: &Path) -> Vec<Value> {
    let Ok(listing) = std::fs::read_dir(dir) else { return Vec::new() };
    let arms = load_props(&dir.join("arms.properties"));
    let mut files: Vec<(u128, PathBuf)> = listing
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().ends_with(".png")) && p.is_file())
        .map(|p| (modified(&p), p))
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0));
    let mut out = Vec::new();
    for (_, file) in files.into_iter().take(LIBRARY_MAX) {
        // One unreadable file must not empty the whole library; some other picture is not a skin: not listed.
        let Ok(bytes) = std::fs::read(&file) else { continue };
        if bytes.len() > MAX_SKIN_BYTES {
            continue;
        }
        let image = crate::exports::decode_like_imageio(&bytes);
        if problem_with(image.as_ref()).is_some() {
            continue;
        }
        let id = file.file_name().unwrap().to_string_lossy().to_string();
        let slim = match prop(&arms, &id) {
            Some(chosen) => chosen == "slim",
            None => looks_slim(image.as_ref().unwrap()),
        };
        out.push(json!({ "id": id, "name": id[..id.len() - 4], "src": crate::heads::data_uri(&bytes), "slim": slim }));
    }
    out
}

fn modified(file: &Path) -> u128 {
    std::fs::metadata(file).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis()).unwrap_or(0)
}

/// The skin the active account wears, for the "Now wearing" card and the stage. No skin on the account (or
/// Mojang did not answer): the local game's own default, read from the user's install and never bundled.
fn current(app: &AppHandle) -> Value {
    let uuid = active(app).map(|a| text(&a["uuid"])).unwrap_or_default();
    match skin_blocking(app, &uuid) {
        Some((png, slim)) => json!({ "src": crate::heads::data_uri(&png), "slim": slim, "isDefault": false }),
        None => json!({ "src": local_default_skin(&data_dir(app)).map(|png| crate::heads::data_uri(&png)), "slim": false, "isDefault": true }),
    }
}

/// The full skin and Mojang's model for it, from the shared disk cache when
/// fresh, else fetched and cached. Never a skin with a guessed model.
pub(crate) fn skin_blocking(app: &AppHandle, uuid: &str) -> Option<(Vec<u8>, bool)> {
    let key = crate::heads::normalize(uuid)?;
    let dir = crate::heads::cache_dir(app);
    if let Some(dir) = &dir {
        let skin = crate::heads::fresh(&dir.join(format!("{key}-skin.png")), now_ms() as u128);
        let model = std::fs::read_to_string(dir.join(format!("{key}-model.txt"))).ok().map(|m| m.trim().eq_ignore_ascii_case("slim"));
        if let (Some(skin), Some(slim)) = (skin, model) {
            return Some((skin, slim));
        }
    }
    let heads = app.state::<crate::heads::Heads>();
    if heads.failed_recently(&key, now_ms()) {
        return None;
    }
    crate::heads::await_profile_slot();
    let fetched = (|| {
        let profile = crate::heads::fetch(&format!("{SESSION}{key}"))?;
        let (url, slim) = crate::heads::textures(&String::from_utf8_lossy(&profile))?;
        let skin = crate::heads::fetch(&url)?;
        crate::exports::decode_png(&skin)?;
        Some((skin, slim))
    })();
    match &fetched {
        Some((skin, slim)) => {
            if let Some(dir) = &dir {
                if std::fs::create_dir_all(dir).is_ok() {
                    let _ = std::fs::write(dir.join(format!("{key}-skin.png")), skin);
                    let _ = std::fs::write(dir.join(format!("{key}-model.txt")), if *slim { "slim" } else { "classic" });
                }
            }
        }
        None => heads.mark_failed(&key, now_ms()),
    }
    fetched
}

/// The launcher just CHANGED this account's skin, so this is what it wears now: written into the cache both
/// launchers share, because Mojang's session server keeps serving the old texture for a while.
fn remember(app: &AppHandle, uuid: &str, skin: &[u8], slim: bool) {
    let Some(key) = crate::heads::normalize(uuid) else { return };
    let head = crate::heads::extract_head(skin);
    if let Some(dir) = crate::heads::cache_dir(app) {
        if std::fs::create_dir_all(&dir).is_ok() {
            if let Some(head) = &head {
                let _ = std::fs::write(dir.join(format!("{key}.png")), head);
            }
            let _ = std::fs::write(dir.join(format!("{key}-skin.png")), skin);
            let _ = std::fs::write(dir.join(format!("{key}-model.txt")), if slim { "slim" } else { "classic" });
        }
    }
    app.state::<crate::heads::Heads>().remember(&key, head.map(|h| crate::heads::data_uri(&h)));
}

/// steve.png out of the first installed version jar that has one.
pub fn local_default_skin(data_dir: &Path) -> Option<Vec<u8>> {
    let versions = std::fs::read_dir(data_dir.join("minecraft").join("versions")).ok()?;
    for dir in versions.filter_map(|e| e.ok()).map(|e| e.path()) {
        let Some(name) = dir.file_name().map(|n| n.to_string_lossy().to_string()) else { continue };
        let Ok(file) = std::fs::File::open(dir.join(format!("{name}.jar"))) else { continue };
        let Ok(mut zip) = zip::ZipArchive::new(file) else { continue };
        let Ok(mut entry) = zip.by_name(STEVE_ENTRY) else { continue };
        let mut bytes = Vec::new();
        if std::io::Read::read_to_end(&mut entry, &mut bytes).is_ok() && crate::exports::decode_like_imageio(&bytes).is_some() {
            return Some(bytes);
        }
    }
    None
}

// ---- Mojang ---------------------------------------------------------------------------------------

/// One HTTP exchange. `bearer` is the access token or nothing; it is never put anywhere else.
pub struct Req<'a> {
    pub method: &'a str,
    pub url: &'a str,
    pub bearer: Option<&'a str>,
    pub content_type: Option<&'a str>,
    pub body: Option<&'a [u8]>,
}

/// What an account wears. `url` is None for the default skin (Steve / Alex).
#[derive(Clone, Debug, PartialEq)]
pub struct Wearing {
    pub url: Option<String>,
    pub slim: bool,
}

/// Everything goes through `send` (None = could not reach Mojang), so the tests drive the parsing, the
/// request shapes and the refusals against canned answers. A test that changed a real skin would be a bug.
pub struct Mojang<'a> {
    pub send: &'a dyn Fn(&Req) -> Option<(u32, Vec<u8>)>,
}

fn live_send(req: &Req) -> Option<(u32, Vec<u8>)> {
    let client = crate::http::Client::with_agent("SourClient").ok()?;
    let mut lines = Vec::new();
    if let Some(token) = req.bearer {
        lines.push(format!("Authorization: Bearer {token}"));
    }
    if let Some(kind) = req.content_type {
        lines.push(format!("Content-Type: {kind}"));
    }
    let header = lines.join("\r\n");
    let opts = crate::http::ReqOpts { follow: false, timeout_ms: Some(15_000), range_from: None };
    let (status, _, body) = client.exchange_full(req.method, req.url, (!header.is_empty()).then_some(header.as_str()), req.body, opts).ok()?;
    Some((status, body))
}

impl Mojang<'_> {
    fn ask(&self, req: Req, doing: &str) -> Result<(u32, Vec<u8>), Refused> {
        (self.send)(&req).ok_or_else(|| no(format!("Could not reach Mojang to {doing}. Check your connection and try again.")))
    }

    /// The skin this account wears right now, straight from Mojang.
    pub fn wearing(&self, token: &str) -> Result<Wearing, Refused> {
        let (status, body) = self.ask(Req { method: "GET", url: PROFILE, bearer: Some(token), content_type: None, body: None }, "read your profile")?;
        if status != 200 {
            return Err(refused_why(status, "read your profile", &body, token));
        }
        active_skin(&String::from_utf8_lossy(&body))
    }

    /// A player's skin by name. Two unauthenticated lookups: name to id, id to textures.
    pub fn lookup(&self, raw: &str) -> Result<(String, Wearing), Refused> {
        let name = java_trim(raw);
        if !valid_name(name) {
            return Err(no("A Minecraft name is 1-16 letters, numbers or _."));
        }
        let url = format!("{NAME_LOOKUP}{name}");
        let (status, body) = self.ask(Req { method: "GET", url: &url, bearer: None, content_type: None, body: None }, "look up that name")?;
        match status {
            204 | 404 => return Err((format!("No player called {name}."), status)),
            429 => return Err(("Mojang is busy with name lookups right now. Try again in a minute.".into(), 429)),
            200 => {}
            _ => return Err((format!("Mojang did not answer the name lookup ({status}). Try again in a minute."), status)),
        }
        let unreadable = || no(format!("Mojang's answer for {name} could not be read. Try again in a minute."));
        let profile: Value = serde_json::from_slice(&body).ok().filter(Value::is_object).ok_or_else(unreadable)?;
        let id = text(&profile["id"]);
        let real = profile["name"].as_str().unwrap_or(name).to_string();
        if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(unreadable());
        }
        let url = format!("{SESSION}{id}");
        let (status, body) = self.ask(Req { method: "GET", url: &url, bearer: None, content_type: None, body: None }, "fetch that skin")?;
        if status != 200 {
            return Err((format!("Mojang did not send {real}'s skin ({status}). Try again in a minute."), status));
        }
        Ok((real, textures_of(&String::from_utf8_lossy(&body))?))
    }

    /// A skin image from Mojang's texture host, or nothing. Only ever that host: the URL arrives inside JSON.
    pub fn download(&self, url: &str) -> Option<Vec<u8>> {
        if !mojang_texture(url) {
            return None;
        }
        let (status, body) = (self.send)(&Req { method: "GET", url, bearer: None, content_type: None, body: None })?;
        (status == 200 && body.len() <= MAX_SKIN_BYTES && crate::exports::decode_like_imageio(&body).is_some()).then_some(body)
    }

    /// Upload a skin PNG that already passed [`problem_with`].
    pub fn upload(&self, token: &str, slim: bool, file_name: &str, png: &[u8]) -> Result<(), Refused> {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let boundary = format!("----SourSkin{:x}", nanos as u64);
        let kind = format!("multipart/form-data; boundary={boundary}");
        let body = multipart(&boundary, slim, file_name, png);
        let url = format!("{PROFILE}/skins");
        let (status, answer) = self.ask(Req { method: "POST", url: &url, bearer: Some(token), content_type: Some(&kind), body: Some(&body) }, "upload that skin")?;
        if ok(status) { Ok(()) } else { Err(refused_why(status, "upload", &answer, token)) }
    }

    /// Wear a texture Mojang already hosts: a copied player's, the other arm width, a revert.
    pub fn wear_url(&self, token: &str, slim: bool, url: &str) -> Result<(), Refused> {
        if !mojang_texture(url) {
            return Err(no("That skin is not one Mojang hosts, so it cannot be copied."));
        }
        let body = json!({ "variant": if slim { "slim" } else { "classic" }, "url": url }).to_string();
        let skins = format!("{PROFILE}/skins");
        let req = Req { method: "POST", url: &skins, bearer: Some(token), content_type: Some("application/json"), body: Some(body.as_bytes()) };
        let (status, answer) = self.ask(req, "change your skin")?;
        if ok(status) { Ok(()) } else { Err(refused_why(status, "change", &answer, token)) }
    }

    /// Back to the default skin.
    pub fn reset(&self, token: &str) -> Result<(), Refused> {
        let url = format!("{PROFILE}/skins/active");
        let (status, answer) = self.ask(Req { method: "DELETE", url: &url, bearer: Some(token), content_type: None, body: None }, "reset your skin")?;
        if ok(status) { Ok(()) } else { Err(refused_why(status, "reset", &answer, token)) }
    }
}

fn ok(status: u32) -> bool {
    (200..300).contains(&status)
}

pub fn active_skin(profile_json: &str) -> Result<Wearing, Refused> {
    let parsed: Value = serde_json::from_str(profile_json).map_err(|_| no("Mojang sent a profile this launcher could not read. Try again in a minute."))?;
    for skin in parsed["skins"].as_array().into_iter().flatten() {
        if text(&skin["state"]) == "ACTIVE" {
            if let Some(url) = skin["url"].as_str().filter(|u| !blank(u)) {
                return Ok(Wearing { url: Some(url.to_string()), slim: text(&skin["variant"]).eq_ignore_ascii_case("slim") });
            }
        }
    }
    Ok(Wearing { url: None, slim: false })
}

/// The SKIN entry out of a session-server profile.
pub fn textures_of(session_json: &str) -> Result<Wearing, Refused> {
    let unreadable = || no("Mojang sent a skin this launcher could not read. Try again in a minute.");
    let profile: Value = serde_json::from_str::<Value>(session_json).ok().filter(Value::is_object).ok_or_else(unreadable)?;
    for property in profile["properties"].as_array().into_iter().flatten().filter(|p| p["name"] == "textures") {
        let decoded = base64::engine::general_purpose::STANDARD.decode(text(&property["value"])).map_err(|_| unreadable())?;
        let textures: Value = serde_json::from_slice::<Value>(&decoded).ok().filter(Value::is_object).ok_or_else(unreadable)?;
        let skin = &textures["textures"]["SKIN"];
        if let Some(url) = skin["url"].as_str().filter(|u| !blank(u)) {
            let slim = skin["metadata"].is_object() && text(&skin["metadata"]["model"]).eq_ignore_ascii_case("slim");
            return Ok(Wearing { url: Some(url.to_string()), slim });
        }
    }
    Ok(Wearing { url: None, slim: false })
}

pub fn valid_name(name: &str) -> bool {
    let n = java_trim(name);
    (1..=16).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

pub fn mojang_texture(url: &str) -> bool {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"));
    let Some(rest) = rest else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    // No user-info and no port tricks: the host is the whole authority, or the part before a numeric port.
    let host = match authority.rsplit_once(':') {
        Some((h, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => h,
        _ => authority,
    };
    !authority.contains('@') && host.eq_ignore_ascii_case(TEXTURE_HOST)
}

pub fn multipart(boundary: &str, slim: bool, file_name: &str, png: &[u8]) -> Vec<u8> {
    let safe: String = file_name.chars().map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '_' }).collect();
    let mut out = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"variant\"\r\n\r\n{}\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{safe}\"\r\nContent-Type: image/png\r\n\r\n",
        if slim { "slim" } else { "classic" }
    )
    .into_bytes();
    out.extend_from_slice(png);
    out.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    out
}

/// One sentence per way Mojang says no.
pub fn refused(status: u32, what: &str) -> Refused {
    let message = match status {
        401 | 403 => format!("Mojang refused this sign-in ({status}). Sign out of the account and back in, then try again."),
        429 => "Mojang says that is too many skin changes. Wait a minute and try again.".into(),
        400 => "Mojang did not accept that skin (400). Check it is a normal 64x64 PNG.".into(),
        _ => format!("Mojang answered {status} to the {what}. Try again in a minute."),
    };
    (message, status)
}

/// As [`refused`], with Mojang's own reason appended when its error JSON carries one.
pub fn refused_why(status: u32, what: &str, body: &[u8], token: &str) -> Refused {
    let (message, status) = refused(status, what);
    let why = mojang_reason(body, token);
    if why.is_empty() {
        return (message, status);
    }
    match message.find(". ").filter(|&dot| dot > 0) {
        Some(dot) => (format!("{} - {why}{}", &message[..dot], &message[dot..]), status),
        None => (format!("{message} ({why})"), status),
    }
}

/// The refusal's reason field, or "" - and "" whenever it could be carrying a credential: anything containing
/// the token, or any unbroken run of 24+ characters (a JWT or a key never has spaces).
pub fn mojang_reason(body: &[u8], token: &str) -> String {
    if body.is_empty() {
        return String::new();
    }
    let text = String::from_utf8_lossy(&body[..body.len().min(4096)]).to_string();
    let Ok(parsed) = serde_json::from_str::<Value>(&text) else { return String::new() };
    let reason = ["errorMessage", "developerMessage", "error", "details"].iter().filter_map(|k| parsed[*k].as_str()).find(|v| !blank(v)).unwrap_or("");
    if (!token.is_empty() && reason.contains(token)) || reason.split(' ').any(|run| run.chars().count() >= 24) {
        return String::new();
    }
    let clean: String = reason.chars().map(|c| if c.is_ascii_alphanumeric() || " .,:;'()/_-".contains(c) { c } else { ' ' }).collect();
    java_trim(&clean).chars().take(160).collect()
}

/// Why this picture cannot be a skin, in words for the page - or None when it can. Mojang takes 64x64 and the
/// old 64x32 and nothing else.
pub fn problem_with(image: Option<&Image>) -> Option<String> {
    let Some(image) = image else { return Some("That file is not a picture this launcher can read. A skin is a PNG.".into()) };
    (image.w != 64 || (image.h != 64 && image.h != 32)).then(|| format!("That picture is {}x{}. A Minecraft skin is 64x64 (or the old 64x32).", image.w, image.h))
}

/// Which arms a skin PICTURE was drawn for: on a slim skin columns 54-55 of rows 20-31 belong to no face and
/// are transparent. A legacy 64x32 skin is never slim.
pub fn looks_slim(skin: &Image) -> bool {
    if skin.w != 64 || skin.h != 64 {
        return false;
    }
    (20..32).all(|y| (54..56).all(|x| skin.rgba[(y * 64 + x) * 4 + 3] < 128))
}

// ---- find a player --------------------------------------------------------------------------------

/// The `skin.found` push for a name, and what to hold for "wear it" / "save it".
pub fn lookup_push(mojang: &Mojang, name: &str) -> (Value, Option<FoundSkin>) {
    let found = mojang.lookup(name).and_then(|(real, worn)| {
        let png = match &worn.url {
            Some(url) => Some(mojang.download(url).ok_or_else(|| no(format!("Mojang did not send {real}'s skin. Try again in a minute.")))?),
            None => None,
        };
        Ok(FoundSkin { name: real, url: worn.url, slim: worn.slim, png })
    });
    match found {
        Ok(f) => {
            let src = f.png.as_ref().map(|png| crate::heads::data_uri(png));
            (json!({ "type": "skin.found", "query": name, "ok": true, "name": f.name, "slim": f.slim, "isDefault": f.png.is_none(), "src": src }), Some(f))
        }
        Err((message, _)) => (json!({ "type": "skin.found", "query": name, "ok": false, "error": message }), None),
    }
}

// ---- the library ----------------------------------------------------------------------------------

/// A dropped file into the library. Re-encoded, never the raw upload: what lands in the folder is a PNG
/// whatever the file called itself. Err = the sentence for the page.
pub fn add(lib: &Path, raw_name: &str, base64_data: &str, slim: bool) -> Result<String, String> {
    let lenient = base64::engine::GeneralPurpose::new(
        &base64::alphabet::STANDARD,
        base64::engine::GeneralPurposeConfig::new().with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent),
    );
    let bytes = lenient.decode(base64_data).map_err(|_| "That file could not be read.".to_string())?;
    if bytes.is_empty() || bytes.len() > MAX_SKIN_BYTES {
        return Err("That file is too big to be a skin. A skin is a small 64x64 PNG.".into());
    }
    let image = crate::exports::decode_like_imageio(&bytes);
    if let Some(problem) = problem_with(image.as_ref()) {
        return Err(problem);
    }
    let id = store(lib, raw_name, &image.unwrap().png_bytes()).map_err(|e| format!("Could not save that skin: {e}"))?;
    // No arms stored for a dropped file unless the player chose: the library reads them off the picture.
    if slim {
        set_arms(lib, &id, true);
    }
    Ok(id)
}

pub fn save_found(lib: &Path, held: Option<&FoundSkin>) -> Result<String, String> {
    let (held, png) = held.and_then(|h| h.png.as_ref().map(|png| (h, png))).ok_or("Find a player first.")?;
    let id = store(lib, &format!("{}.png", held.name), png).map_err(|e| format!("Could not save that skin: {e}"))?;
    set_arms(lib, &id, held.slim);
    Ok(id)
}

/// The file name a skin is stored under: safe characters only, never hidden, at most 48 before ".png".
pub fn safe_base(raw: &str) -> String {
    let stem = if raw.len() >= 4 && raw.is_char_boundary(raw.len() - 4) && raw[raw.len() - 4..].eq_ignore_ascii_case(".png") { &raw[..raw.len() - 4] } else { raw };
    let swapped: String = stem
        .encode_utf16()
        .map(|u| match char::from_u32(u as u32) {
            Some(c) if c.is_ascii_alphanumeric() || " ._()-".contains(c) => c,
            _ => '_',
        })
        .collect();
    let mut base = java_trim(&swapped).to_string();
    if base.is_empty() || base.starts_with('.') {
        base = "skin".into();
    }
    if base.len() > 48 {
        base = java_trim(&base[..48]).to_string();
    }
    base
}

/// Write a PNG into the library under a safe, unused name; the file name comes back.
fn store(lib: &Path, raw_name: &str, png: &[u8]) -> Result<String, String> {
    std::fs::create_dir_all(lib).map_err(|e| e.to_string())?;
    let base = safe_base(raw_name);
    let mut id = format!("{base}.png");
    let mut n = 2;
    while lib.join(&id).exists() {
        id = format!("{base} ({n}).png");
        n += 1;
    }
    std::fs::write(lib.join(&id), png).map_err(|e| e.to_string())?;
    Ok(id)
}

pub fn delete(lib: &Path, id: &str) -> Result<(), String> {
    let file = library_file(lib, id).ok_or("That skin is not in your skins folder.")?;
    std::fs::remove_file(&file).map_err(|e| format!("Could not delete that skin: {e}"))?;
    let mut arms = load_props(&lib.join("arms.properties"));
    let before = arms.0.len();
    arms.0.retain(|(k, _)| k != id);
    if arms.0.len() != before {
        save_arms(lib, &arms);
    }
    Ok(())
}

/// A file name from the page, resolved INSIDE the library or not at all.
pub fn library_file(lib: &Path, id: &str) -> Option<PathBuf> {
    if blank(id) || id.contains('/') || id.contains('\\') || id.contains("..") {
        return None;
    }
    let file = lib.join(id);
    file.is_file().then_some(file)
}

pub fn set_arms(lib: &Path, id: &str, slim: bool) {
    if library_file(lib, id).is_none() {
        return;
    }
    let mut arms = load_props(&lib.join("arms.properties"));
    arms.put(id, if slim { "slim" } else { "classic" }.to_string());
    save_arms(lib, &arms);
}

fn save_arms(lib: &Path, arms: &OMap) {
    // Unwritable: the choice is lost on restart, nothing else.
    if std::fs::create_dir_all(lib).is_ok() {
        let _ = std::fs::write(lib.join("arms.properties"), crate::imports::properties_store(arms, ARMS_COMMENT));
    }
}

fn load_props(file: &Path) -> OMap {
    std::fs::read(file).map(|bytes| crate::exports::properties_load(&bytes)).unwrap_or_default()
}

fn prop<'a>(props: &'a OMap, key: &str) -> Option<&'a str> {
    props.0.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

// ---- Revert: the skin each account wore before its first change here ---------------------------------

fn original_key(uuid: &str) -> Option<String> {
    crate::heads::normalize(uuid)
}

/// The saved original, or None when this account has never changed its skin here.
pub fn original(file: &Path, uuid: &str) -> Option<Wearing> {
    let key = original_key(uuid)?;
    let all = load_props(file);
    let url = prop(&all, &format!("{key}.url"))?;
    Some(Wearing { url: (url != "default").then(|| url.to_string()), slim: prop(&all, &format!("{key}.variant")) == Some("slim") })
}

/// Remember `now` as this account's original, the FIRST time only. False = it had to be written and could
/// not be, which means: change nothing.
pub fn remember_original(file: &Path, uuid: &str, now: &Wearing) -> bool {
    let Some(key) = original_key(uuid) else { return false };
    let mut all = load_props(file);
    if prop(&all, &format!("{key}.url")).is_some() {
        return true;
    }
    all.put(&format!("{key}.url"), now.url.clone().unwrap_or_else(|| "default".into()));
    all.put(&format!("{key}.variant"), if now.slim { "slim" } else { "classic" }.to_string());
    if let Some(parent) = file.parent() {
        if std::fs::create_dir_all(parent).is_err() {
            return false;
        }
    }
    std::fs::write(file, crate::imports::properties_store(&all, ORIGINALS_COMMENT)).is_ok()
}

// ---- changing the skin ----------------------------------------------------------------------------

enum Job {
    Apply { source: String, id: String, slim: bool },
    Revert,
}

/// The active account with a token that is still good.
pub struct Signed {
    pub uuid: String,
    pub name: String,
    pub token: String,
}

/// What a change came to: what to say, and the skin now worn (None = nothing to show).
#[derive(Debug)]
pub struct Done {
    pub said: String,
    pub png: Option<Vec<u8>>,
    pub slim: bool,
    pub is_default: bool,
}

/// Run one change in the background, refusing a second while the first is still talking to Mojang.
fn start(app: &AppHandle, job: Job) -> String {
    if app.state::<Skins>().busy.swap(true, Ordering::SeqCst) {
        return refuse("Still working on the last change.");
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let signed = signed_in(&app).await;
        let a = app.clone();
        let changed = tauri::async_runtime::spawn_blocking(move || run(&a, job, signed)).await;
        match changed {
            Ok(_) => {}
            Err(_) => {
                slog!("[skin] change failed: the worker panicked");
                result(&app, false, "Something went wrong changing your skin. Try again.", None);
            }
        }
        app.state::<Skins>().busy.store(false, Ordering::SeqCst);
    });
    json!({ "ok": true }).to_string()
}

/// True = the skin changed.
fn run(app: &AppHandle, job: Job, signed: Result<Signed, Refused>) -> bool {
    let lib = library_dir(app);
    let data = data_dir(app);
    let mojang = Mojang { send: &live_send };
    let held = app.state::<Skins>().last_found.lock().unwrap().clone();
    let what = match &job {
        Job::Apply { source, .. } => source.clone(),
        Job::Revert => "revert".into(),
    };
    let done = signed.and_then(|signed| {
        let done = match &job {
            Job::Apply { source, id, slim } => apply(&lib, &mojang, &signed, held.as_ref(), source, id, *slim),
            Job::Revert => revert(&lib, &mojang, &signed, &|| local_default_skin(&data)),
        }?;
        Ok((signed, done))
    });
    match done {
        Ok((signed, done)) => {
            if let Some(png) = &done.png {
                remember(app, &signed.uuid, png, done.slim);
            }
            slog!("[skin] {what} -> accepted");
            let shown = done.png.as_ref().map(|png| shown(png, done.slim, done.is_default));
            result(app, true, &format!("{} Other players see it once you rejoin a server.", done.said), shown);
            true
        }
        Err((message, status)) => {
            slog!("[skin] {what} -> refused ({status})");
            result(app, false, &message, None);
            false
        }
    }
}

pub fn apply(lib: &Path, mojang: &Mojang, signed: &Signed, held: Option<&FoundSkin>, source: &str, id: &str, slim: bool) -> Result<Done, Refused> {
    let originals = lib.join("skin-original.properties");
    let before = mojang.wearing(&signed.token)?;
    let keep_original = || {
        if remember_original(&originals, &signed.uuid, &before) {
            Ok(())
        } else {
            Err(no("Could not save your current skin for Revert, so nothing was changed."))
        }
    };
    let (png, said) = match source {
        "library" => {
            let file = library_file(lib, id).ok_or_else(|| no("That skin is no longer in your skins folder."))?;
            let bytes = std::fs::read(&file).map_err(|_| no("That skin file could not be read."))?;
            if let Some(problem) = problem_with(crate::exports::decode_like_imageio(&bytes).as_ref()) {
                return Err(no(problem));
            }
            keep_original()?;
            keep_current_in_library(lib, mojang, &signed.name, &before);
            mojang.upload(&signed.token, slim, id, &bytes)?;
            set_arms(lib, id, slim);
            (Some(bytes), format!("Equipped {}.", &id[..id.len().saturating_sub(4)]))
        }
        "found" => {
            let (held, png) = held.and_then(|h| h.png.as_ref().map(|png| (h, png))).ok_or_else(|| no("Find a player first."))?;
            keep_original()?;
            keep_current_in_library(lib, mojang, &signed.name, &before);
            mojang.wear_url(&signed.token, slim, held.url.as_deref().unwrap_or(""))?;
            (Some(png.clone()), format!("Equipped {}'s skin.", held.name))
        }
        "arms" => {
            let url = before.url.clone().ok_or_else(|| no("The default skin is equipped. Pick or copy a skin first."))?;
            keep_original()?;
            mojang.wear_url(&signed.token, slim, &url)?;
            (mojang.download(&url), format!("{} arms saved.", if slim { "Slim" } else { "Classic" }))
        }
        _ => return Err(no("Unknown skin source.")),
    };
    Ok(Done { said, png, slim, is_default: false })
}

pub fn revert(lib: &Path, mojang: &Mojang, signed: &Signed, default_skin: &dyn Fn() -> Option<Vec<u8>>) -> Result<Done, Refused> {
    let original = original(&lib.join("skin-original.properties"), &signed.uuid)
        .ok_or_else(|| no("Nothing to revert: this account's skin has not been changed from here."))?;
    let png = match &original.url {
        None => {
            mojang.reset(&signed.token)?;
            default_skin()
        }
        Some(url) => {
            mojang.wear_url(&signed.token, original.slim, url)?;
            mojang.download(url)
        }
    };
    Ok(Done { said: "Your original skin is back.".into(), png, slim: original.slim, is_default: original.url.is_none() })
}

/// The skin worn before a change goes into the library, so it is a card to swap back to. Named
/// `<account> <texture id, 6>`, so the same skin is never kept twice; never the default skin; never blocks
/// the change.
fn keep_current_in_library(lib: &Path, mojang: &Mojang, account_name: &str, before: &Wearing) {
    let Some(url) = &before.url else { return };
    let hex: String = url.rsplit('/').next().unwrap_or("").chars().filter(char::is_ascii_hexdigit).collect();
    if hex.len() < 6 {
        return;
    }
    let tag = hex[..6].to_lowercase();
    if let Ok(names) = std::fs::read_dir(lib) {
        if names.filter_map(|e| e.ok()).any(|e| e.file_name().to_string_lossy().to_lowercase().contains(&tag)) {
            return;
        }
    }
    let Some(png) = mojang.download(url) else { return };
    let owner: String = account_name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
    if let Ok(id) = store(lib, &format!("{} {tag}.png", if owner.is_empty() { "my skin" } else { &owner }), &png) {
        set_arms(lib, &id, before.slim);
    }
}

/// The active account, its stale session renewed first rather than letting Mojang answer 401.
async fn signed_in(app: &AppHandle) -> Result<Signed, Refused> {
    let stored = active(app);
    let a = app.clone();
    let fresh = match stored {
        Some(stored) => tauri::async_runtime::spawn_blocking(move || crate::launchsession::refresh_now(&a, &stored)).await.ok(),
        None => None,
    };
    let answer = skin_account_answer(fresh.as_ref());
    if answer["ok"] == true {
        return Ok(Signed { uuid: text(&answer["uuid"]), name: text(&answer["name"]), token: text(&answer["token"]) });
    }
    Err(no(if answer["reason"] == "none" {
        "Sign in to a Minecraft account to change its skin."
    } else {
        "This account's sign-in has run out. Sign in again, then change the skin."
    }))
}

/// The (refreshed) active account as `{ok, uuid, name, token}`, or the reason why not.
fn skin_account_answer(fresh: Option<&Value>) -> Value {
    let Some(fresh) = fresh else { return json!({ "ok": false, "reason": "none" }) };
    let token = text(&fresh["accessToken"]);
    if token.trim().is_empty() || fresh["uuid"].as_str().is_none() {
        return json!({ "ok": false, "reason": "expired" });
    }
    json!({ "ok": true, "uuid": fresh["uuid"], "name": text(&fresh["displayName"]), "token": token })
}

/// The outcome of a change, with what is now worn when it worked.
fn result(app: &AppHandle, ok: bool, message: &str, current: Option<Value>) {
    let lib = library_dir(app);
    let mut payload = json!({ "type": "skin.result", "ok": ok, "message": message });
    if let Some(current) = current {
        payload["current"] = current;
    }
    payload["canRevert"] = json!(can_revert(&lib, active(app).as_ref()));
    payload["library"] = json!(library(&lib));
    push(app, payload);
}

fn shown(png: &[u8], slim: bool, is_default: bool) -> Value {
    let head = crate::heads::extract_head(png).map(|h| crate::heads::data_uri(&h));
    json!({ "src": crate::heads::data_uri(png), "slim": slim, "isDefault": is_default, "head": head })
}

// ---- plumbing -------------------------------------------------------------------------------------

fn data_dir(app: &AppHandle) -> PathBuf {
    let data = app.state::<crate::state::StateHub>().get(&["settings", "dataDirectory"]);
    PathBuf::from(crate::launch::jpath(data.as_ref().and_then(Value::as_str).unwrap_or("")))
}

fn library_dir(app: &AppHandle) -> PathBuf {
    data_dir(app).join("skins")
}

fn active(app: &AppHandle) -> Option<Value> {
    let hub = app.state::<crate::state::StateHub>();
    let accounts = hub.get(&["accounts"]).unwrap_or(Value::Null);
    let active = hub.get(&["activeAccountId"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    crate::accounts::active_account(&accounts, &active).cloned()
}

fn push(app: &AppHandle, payload: Value) {
    app.state::<crate::PushQueue>().push(app, payload);
}

fn refuse(message: &str) -> String {
    json!({ "ok": false, "error": message }).to_string()
}

/// The request's `key` as text (a non-string value as its JSON), or `fallback` when absent.
fn sval(r: &Value, key: &str, fallback: &str) -> String {
    match r.get(key) {
        None => fallback.to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    }
}

fn text(v: &Value) -> String {
    match v {
        Value::Null => "null".into(), // String.valueOf(null)
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn blank(s: &str) -> bool {
    s.chars().all(char::is_whitespace)
}

fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const U: &str = "1f2e3d4c5b6a47988a7b6c5d4e3f2a1b";
    const TEX: &str = "http://textures.minecraft.net/texture/abcdef0123456789";

    fn skin_png(w: u32, h: u32, slim: bool) -> Vec<u8> {
        let mut rgba = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let clear = slim && (54..56).contains(&x) && (20..32).contains(&y);
                rgba.extend_from_slice(&[x as u8, y as u8, 7, if clear { 0 } else { 255 }]);
            }
        }
        let mut png = Vec::new();
        let mut enc = png::Encoder::new(&mut png, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&rgba).unwrap();
        png
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sour-skin-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn b64(bytes: &[u8]) -> String {
        base64::engine::general_purpose::STANDARD.encode(bytes)
    }

    fn session_profile(url: &str, slim: bool) -> Vec<u8> {
        let meta = if slim { r#","metadata":{"model":"slim"}"# } else { "" };
        let tex = b64(format!(r#"{{"textures":{{"SKIN":{{"url":"{url}"{meta}}}}}}}"#).as_bytes());
        format!(r#"{{"id":"{U}","properties":[{{"name":"textures","value":"{tex}"}}]}}"#).into_bytes()
    }

    #[test]
    fn pictures_are_judged_like_java() {
        let img = |w, h, slim| crate::exports::decode_like_imageio(&skin_png(w, h, slim));
        assert_eq!(problem_with(None).unwrap(), "That file is not a picture this launcher can read. A skin is a PNG.");
        assert_eq!(problem_with(img(128, 128, false).as_ref()).unwrap(), "That picture is 128x128. A Minecraft skin is 64x64 (or the old 64x32).");
        assert!(problem_with(img(64, 64, false).as_ref()).is_none());
        assert!(problem_with(img(64, 32, false).as_ref()).is_none());
        assert!(looks_slim(&img(64, 64, true).unwrap()));
        assert!(!looks_slim(&img(64, 64, false).unwrap()));
        assert!(!looks_slim(&img(64, 32, true).unwrap()), "a legacy skin is never slim");
    }

    #[test]
    fn mojang_answers_are_read_like_java() {
        let worn = active_skin(&format!(r#"{{"skins":[{{"state":"INACTIVE","url":"x"}},{{"state":"ACTIVE","url":"{TEX}","variant":"SLIM"}}]}}"#)).unwrap();
        assert_eq!(worn, Wearing { url: Some(TEX.into()), slim: true });
        assert_eq!(active_skin(r#"{"skins":[]}"#).unwrap(), Wearing { url: None, slim: false });
        assert_eq!(active_skin("nope").unwrap_err().0, "Mojang sent a profile this launcher could not read. Try again in a minute.");
        assert_eq!(textures_of(&String::from_utf8(session_profile(TEX, true)).unwrap()).unwrap(), Wearing { url: Some(TEX.into()), slim: true });
        assert_eq!(textures_of(r#"{"properties":[]}"#).unwrap(), Wearing { url: None, slim: false });
        assert!(textures_of(r#"{"properties":[{"name":"textures","value":"!!"}]}"#).is_err());
        assert!(mojang_texture(TEX) && mojang_texture("https://TEXTURES.minecraft.net/texture/a"));
        for bad in ["https://evil.example/texture/a", "https://textures.minecraft.net@evil.example/a", "ftp://textures.minecraft.net/a", "https://textures.minecraft.net.evil.example/a"] {
            assert!(!mojang_texture(bad), "{bad}");
        }
        assert!(valid_name(" Notch_1 ") && !valid_name("") && !valid_name("seventeen_letters_") && !valid_name("bad name"));
    }

    #[test]
    fn refusals_say_what_java_says() {
        assert_eq!(refused(403, "upload").0, "Mojang refused this sign-in (403). Sign out of the account and back in, then try again.");
        assert_eq!(refused(429, "upload").0, "Mojang says that is too many skin changes. Wait a minute and try again.");
        assert_eq!(refused(400, "upload").0, "Mojang did not accept that skin (400). Check it is a normal 64x64 PNG.");
        assert_eq!(refused(500, "upload").0, "Mojang answered 500 to the upload. Try again in a minute.");
        let why = refused_why(403, "change", br#"{"errorMessage":"Forbidden: profile is suspended"}"#, "tok");
        assert_eq!(why.0, "Mojang refused this sign-in (403) - Forbidden: profile is suspended. Sign out of the account and back in, then try again.");
        assert_eq!(refused_why(429, "change", br#"{"error":"slow down"}"#, "tok").0, "Mojang says that is too many skin changes - slow down. Wait a minute and try again.");
        // Anything that could be a credential is dropped whole.
        assert_eq!(mojang_reason(br#"{"error":"bad token SECRETTOKEN here"}"#, "SECRETTOKEN"), "");
        assert_eq!(mojang_reason(br#"{"error":"eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9 expired"}"#, "t"), "");
        assert_eq!(mojang_reason(br#"{"error":"<b>no</b>"}"#, "t"), "b no /b");
        assert_eq!(mojang_reason(b"not json", "t"), "");
    }

    #[test]
    fn the_upload_is_javas_multipart() {
        let body = multipart("B", true, "my skin (2).png", b"PNG");
        assert_eq!(
            String::from_utf8(body).unwrap(),
            "--B\r\nContent-Disposition: form-data; name=\"variant\"\r\n\r\nslim\r\n--B\r\nContent-Disposition: form-data; name=\"file\"; filename=\"my_skin__2_.png\"\r\nContent-Type: image/png\r\n\r\nPNG\r\n--B--\r\n"
        );
    }

    #[test]
    fn stored_names_are_safe() {
        assert_eq!(safe_base("Cool Skin.PNG"), "Cool Skin");
        assert_eq!(safe_base("../../evil.png"), "skin", "a leading dot is never kept");
        assert_eq!(safe_base("a/b\\c:d.png"), "a_b_c_d");
        assert_eq!(safe_base(""), "skin");
        assert_eq!(safe_base("h\u{e9}llo \u{1F600}.png"), "h_llo __");
        assert_eq!(safe_base(&"x".repeat(60)).len(), 48);
    }

    #[test]
    fn the_library_is_the_folder() {
        let lib = temp("lib");
        assert!(library(&lib.join("missing")).is_empty());
        assert_eq!(add(&lib, "First.png", &b64(&skin_png(64, 64, true)), false).unwrap(), "First.png");
        assert_eq!(add(&lib, "First.png", &b64(&skin_png(64, 64, false)), true).unwrap(), "First (2).png");
        assert_eq!(add(&lib, "x.png", "!!!", false).unwrap_err(), "That file could not be read.");
        assert_eq!(add(&lib, "x.png", "", false).unwrap_err(), "That file is too big to be a skin. A skin is a small 64x64 PNG.");
        assert_eq!(add(&lib, "x.png", &b64(b"hello"), false).unwrap_err(), "That file is not a picture this launcher can read. A skin is a PNG.");
        assert!(add(&lib, "x.png", &b64(&skin_png(32, 32, false)), false).unwrap_err().starts_with("That picture is 32x32."));
        std::fs::write(lib.join("notes.txt"), "x").unwrap();
        std::fs::write(lib.join("screenshot.png"), skin_png(32, 16, false)).unwrap();
        let listed = library(&lib);
        let slim_of = |id: &str| listed.iter().find(|i| i["id"] == id).map(|i| i["slim"] == true);
        assert_eq!(listed.len(), 2, "only skins are listed");
        assert_eq!(slim_of("First.png"), Some(true), "read off the picture");
        assert_eq!(slim_of("First (2).png"), Some(true), "the player's choice beats the picture");
        assert_eq!(listed[0]["name"].as_str().map(|n| n.starts_with("First")), Some(true));
        set_arms(&lib, "First.png", false);
        assert_eq!(library(&lib).iter().find(|i| i["id"] == "First.png").unwrap()["slim"], false);
        set_arms(&lib, "..\\evil.png", true);
        assert_eq!(delete(&lib, "../First.png").unwrap_err(), "That skin is not in your skins folder.");
        delete(&lib, "First.png").unwrap();
        assert!(!lib.join("First.png").exists());
        assert!(!String::from_utf8_lossy(&std::fs::read(lib.join("arms.properties")).unwrap()).contains("First.png="));
        let _ = std::fs::remove_dir_all(&lib);
    }

    #[test]
    fn the_original_is_kept_once() {
        let lib = temp("orig");
        let file = lib.join("skins").join("skin-original.properties");
        assert_eq!(original(&file, U), None);
        assert!(remember_original(&file, U, &Wearing { url: Some(TEX.into()), slim: true }));
        assert!(remember_original(&file, U, &Wearing { url: None, slim: false }), "never overwritten");
        assert_eq!(original(&file, "1f2e3d4c-5b6a-4798-8a7b-6c5d4e3F2a1B"), Some(Wearing { url: Some(TEX.into()), slim: true }));
        let other = "0".repeat(32);
        assert!(remember_original(&file, &other, &Wearing { url: None, slim: false }));
        assert_eq!(original(&file, &other), Some(Wearing { url: None, slim: false }));
        assert!(!remember_original(&file, "not-a-uuid", &Wearing { url: None, slim: false }));
        let _ = std::fs::remove_dir_all(&lib);
    }

    /// A canned Mojang: the profile says `worn`, everything else succeeds; every request is recorded.
    fn fake<'a>(worn: &'a str, seen: &'a RefCell<Vec<String>>) -> impl Fn(&Req) -> Option<(u32, Vec<u8>)> + 'a {
        move |req: &Req| {
            seen.borrow_mut().push(format!("{} {} {}", req.method, req.url, req.bearer.map(|_| "auth").unwrap_or("anon")));
            Some(match (req.method, req.url) {
                ("GET", PROFILE) => (200, worn.as_bytes().to_vec()),
                ("GET", u) if u.starts_with(NAME_LOOKUP) => (200, format!(r#"{{"id":"{U}","name":"Notch"}}"#).into_bytes()),
                ("GET", u) if u.starts_with(SESSION) => (200, session_profile(TEX, true)),
                ("GET", u) if u.starts_with("http://textures.minecraft.net/") => (200, skin_png(64, 64, false)),
                ("POST", _) | ("DELETE", _) => (204, Vec::new()),
                _ => (404, Vec::new()),
            })
        }
    }

    #[test]
    fn a_library_skin_is_uploaded_and_the_old_one_kept() {
        let lib = temp("apply");
        add(&lib, "Mine.png", &b64(&skin_png(64, 64, false)), false).unwrap();
        let seen = RefCell::new(Vec::new());
        let worn = format!(r#"{{"skins":[{{"state":"ACTIVE","url":"{TEX}","variant":"CLASSIC"}}]}}"#);
        let send = fake(&worn, &seen);
        let mojang = Mojang { send: &send };
        let me = Signed { uuid: U.into(), name: "Nova_Run!".into(), token: "tok".into() };
        let done = apply(&lib, &mojang, &me, None, "library", "Mine.png", true).unwrap();
        assert_eq!((done.said.as_str(), done.slim, done.is_default), ("Equipped Mine.", true, false));
        assert_eq!(done.png.unwrap(), std::fs::read(lib.join("Mine.png")).unwrap());
        assert_eq!(seen.borrow().last().unwrap(), "POST https://api.minecraftservices.com/minecraft/profile/skins auth");
        assert!(lib.join("Nova_Run abcdef.png").is_file(), "the skin worn before is a card now");
        assert_eq!(original(&lib.join("skin-original.properties"), U), Some(Wearing { url: Some(TEX.into()), slim: false }));
        // Again: the old skin is not kept twice.
        apply(&lib, &mojang, &me, None, "library", "Mine.png", false).unwrap();
        assert_eq!(std::fs::read_dir(&lib).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().contains("abcdef")).count(), 1);
        assert_eq!(apply(&lib, &mojang, &me, None, "library", "Gone.png", false).unwrap_err().0, "That skin is no longer in your skins folder.");
        assert_eq!(apply(&lib, &mojang, &me, None, "found", "", false).unwrap_err().0, "Find a player first.");
        assert_eq!(apply(&lib, &mojang, &me, None, "teleport", "", false).unwrap_err().0, "Unknown skin source.");
        // Revert goes back to the first skin, by URL.
        let done = revert(&lib, &mojang, &me, &|| None).unwrap();
        assert_eq!((done.said.as_str(), done.slim, done.is_default, done.png.is_some()), ("Your original skin is back.", false, false, true));
        let _ = std::fs::remove_dir_all(&lib);
    }

    #[test]
    fn a_found_player_is_worn_by_url_and_the_default_cannot_change_arms() {
        let lib = temp("found");
        let seen = RefCell::new(Vec::new());
        let send = fake(r#"{"skins":[]}"#, &seen);
        let mojang = Mojang { send: &send };
        let (payload, held) = lookup_push(&mojang, " notch ");
        assert_eq!((payload["ok"].clone(), payload["name"].clone(), payload["slim"].clone(), payload["isDefault"].clone()), (json!(true), json!("Notch"), json!(true), json!(false)));
        assert_eq!(payload["query"], " notch ");
        let me = Signed { uuid: U.into(), name: "Me".into(), token: "tok".into() };
        let done = apply(&lib, &mojang, &me, held.as_ref(), "found", "", true).unwrap();
        assert_eq!(done.said, "Equipped Notch's skin.");
        assert_eq!(save_found(&lib, held.as_ref()).unwrap(), "Notch.png");
        assert_eq!(library(&lib)[0]["slim"], true, "Mojang's model for a found player is kept");
        assert_eq!(apply(&lib, &mojang, &me, None, "arms", "", true).unwrap_err().0, "The default skin is equipped. Pick or copy a skin first.");
        // The account wore the default before its first change: Revert resets and shows the local default.
        let done = revert(&lib, &mojang, &me, &|| Some(vec![1])).unwrap();
        assert_eq!((done.is_default, done.png), (true, Some(vec![1])));
        assert!(seen.borrow().iter().any(|l| l == "DELETE https://api.minecraftservices.com/minecraft/profile/skins/active auth"));
        let (payload, held) = lookup_push(&mojang, "bad name");
        assert_eq!(payload, json!({ "type": "skin.found", "query": "bad name", "ok": false, "error": "A Minecraft name is 1-16 letters, numbers or _." }));
        assert!(held.is_none());
        assert_eq!(save_found(&lib, None).unwrap_err(), "Find a player first.");
        let _ = std::fs::remove_dir_all(&lib);
    }

    #[test]
    fn no_network_is_a_sentence_and_nothing_changes() {
        let lib = temp("offline");
        let mojang = Mojang { send: &|_: &Req| None };
        let me = Signed { uuid: U.into(), name: "Me".into(), token: "tok".into() };
        assert_eq!(apply(&lib, &mojang, &me, None, "arms", "", true).unwrap_err().0, "Could not reach Mojang to read your profile. Check your connection and try again.");
        assert_eq!(original(&lib.join("skin-original.properties"), U), None);
        let _ = std::fs::remove_dir_all(&lib);
    }
}
