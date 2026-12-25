//! Publishing the cloak on right now (plus its animated sheets) to the backend, so other players see it.
//!
//! - Off (or a Gold cloak the account may not wear, or a store cloak it does not own): the public cape comes down
//!   once - DELETE only when our marker says something of ours is up.
//! - On: the shared PNG (`cape-upload.png`) is built down a size ladder until it fits the cap; an unchanged sha that
//!   the server still has is skipped (but its animation is still offered).
//! - A GIF cloak also uploads a sprite sheet (`/anim`), rebuilt once to the server's grid on `bad_grid`, then a
//!   hi-detail sheet (`/anim-hi`) when it is sharper than the small one.
//! - The marker `processed/backend-upload.properties` remembers what went up, per account.

use crate::cloakimg::{self as img, Pic};
use sha2::{Digest as _, Sha256};
use serde_json::Value;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

const SHARED_CAPE_SCALES: [i32; 5] = [16, 8, 4, 2, 1];
const SHARED_CAPE_MAX_BYTES: usize = 512 * 1024;
const BUILT_IN_MAX_BYTES: usize = 256 * 1024;
const SHEET_MAX_BYTES: usize = 900 * 1024;
const SHEET_HI_MAX_BYTES: usize = 3500 * 1024;

/// What a publish came to (`CapePublishResult.status`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    Skipped,
    Removed,
    Published,
    Suggestive,
    Mature,
    Pending,
    RoleCloak,
    StoreCloak,
    OfficialCape,
    ContentRefused,
    Unavailable,
    BadImage,
    Error,
}

/// The server's last word on the animation grid (`serverAnimMaxGrid`).
static ANIM_MAX_GRID: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(8);

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

struct Ctx<'a> {
    app: &'a AppHandle,
    base: &'a str,
    token: &'a str,
    uuid: &'a str,
    data_dir: String,
    cos: Value,
    client: crate::http::Client,
}

impl Ctx<'_> {
    fn log(&self, line: impl Into<String>) {
        crate::bsession::backend_log(&self.data_dir, &[line.into()]);
    }
    fn cosmetics_log(&self, line: String) {
        crate::bsession::launcher_log(&self.data_dir, "cosmetics.log", &[line]);
    }
    fn processed_dir(&self) -> PathBuf {
        Path::new(&self.data_dir).join("cosmetics").join("cloak").join("processed")
    }
    fn marker(&self) -> PathBuf {
        self.processed_dir().join("backend-upload.properties")
    }
    fn auth(&self, content: Option<&str>) -> String {
        match content {
            Some(c) => format!("Authorization: Bearer {}\r\nContent-Type: {c}", self.token),
            None => format!("Authorization: Bearer {}", self.token),
        }
    }
    fn put_png(&self, url: &str, bytes: &[u8]) -> Result<(u32, String), String> {
        self.client.exchange("PUT", url, Some(&self.auth(Some("image/png"))), Some(bytes))
    }
    /// HEAD; None when unreachable (which is not the same as missing).
    fn head(&self, url: &str) -> Option<(u32, Vec<(String, String)>)> {
        self.client.exchange_full("HEAD", url, None, None, crate::http::ReqOpts::default()).ok().map(|(s, h, _)| (s, h))
    }
    fn zoom(&self) -> (i32, i32, i32) {
        let n = |k: &str, d: i64| self.cos[k].as_i64().or_else(|| self.cos[k].as_f64().map(|f| f as i64)).unwrap_or(d) as i32;
        (n("cloakZoomPercent", 100), n("cloakOffsetX", 0), n("cloakOffsetY", 0))
    }
}

/// The launch sync's publish (after the entitlements). Never fails the launch.
pub fn at_launch(app: &AppHandle, base: &str, token: &str, uuid: &str) {
    let outcome = publish(app, base, token, uuid, &mut || {});
    crate::slog!("[capepub] launch publish for {uuid}: {outcome:?}");
}

/// `publishCape`. `started` runs once real screening begins (new bytes going up, or a removal).
pub fn publish(app: &AppHandle, base: &str, token: &str, uuid: &str, started: &mut dyn FnMut()) -> Outcome {
    let hub = app.state::<crate::state::StateHub>();
    let data_dir = hub.get(&["settings", "dataDirectory"]).map(|v| text(&v)).unwrap_or_default();
    let cos = hub.get(&["cosmetics"]).unwrap_or(Value::Null);
    let client = match crate::http::Client::new() {
        Ok(c) => c,
        Err(e) => {
            crate::bsession::backend_log(&data_dir, &[format!("cape publish failed: {e}")]);
            return Outcome::Error;
        }
    };
    let c = Ctx { app, base, token, uuid, data_dir, cos, client };
    // Never one account's cloak under another's name, and never a removal for an account that has picked nothing here.
    let data = Path::new(&c.data_dir);
    let owner = crate::cloakfiles::owner(data);
    if (!owner.is_empty() && owner != uuid) || crate::cloakfiles::unset(data) {
        return Outcome::Skipped;
    }
    let stored = text(&c.cos["customCloakStoredPath"]);
    let processed_path = text(&c.cos["customCloakProcessedPath"]);
    let mut cloak_on = c.cos["customCloakEnabled"].as_bool().unwrap_or(false) && !processed_path.trim().is_empty();
    let gold = crate::cloakfiles::gold_parse(&stored);
    let gold_cloak = stored.starts_with("gold:") || gold.is_some();
    if cloak_on && gold_cloak {
        let me = app.state::<crate::meinfo::MeCache>();
        let premium = me.cached(uuid).is_some_and(|i| i.premium);
        let standing = me.role_standing(uuid);
        if !gold.as_ref().is_some_and(|(_, colour, _)| crate::cloakfiles::colour_allowed(colour, premium, &standing)) {
            cloak_on = false;
        }
    }
    let store_cloak = stored.starts_with("store:");
    if cloak_on && store_cloak {
        match crate::cloakfiles::store_item(&stored) {
            Some(item) if owns_store_item(&c, &item) => {}
            _ => cloak_on = false,
        }
    }

    let marker = c.marker();
    if !cloak_on {
        if read_marker(&marker, uuid, "uploadedSha").is_empty() {
            return Outcome::Skipped; // nothing of ours is up there
        }
        started();
        return match c.client.exchange("DELETE", &format!("{base}/cape/{uuid}"), Some(&c.auth(None)), None) {
            Ok((204, _)) => {
                write_marker(&marker, uuid, "", "");
                c.log("public cape removed (cloak disabled locally)");
                Outcome::Removed
            }
            Ok((status, _)) => {
                c.log(format!("cape DELETE -> {status}"));
                Outcome::Error
            }
            Err(e) => {
                c.log(format!("cape publish failed: {e}"));
                Outcome::Error
            }
        };
    }
    let processed = Path::new(&processed_path);
    if !processed.is_file() {
        return Outcome::Skipped;
    }
    let built = if gold_cloak || store_cloak { shared_sheet(&c, processed, store_cloak) } else { shared_cape(&c, processed) };
    let bytes = match built {
        Ok(b) => b,
        Err(why) => {
            c.log(format!("cape resize failed, nothing uploaded: {why}"));
            return Outcome::BadImage;
        }
    };
    let cap = if gold_cloak || store_cloak { BUILT_IN_MAX_BYTES } else { SHARED_CAPE_MAX_BYTES };
    if bytes.len() > cap {
        c.log(format!("cape still {}B after resize; cap is {cap}B - skipped", bytes.len()));
        return Outcome::BadImage;
    }
    let sha = sha256(&bytes);
    if sha == read_marker(&marker, uuid, "uploadedSha") && server_has_cape(&c) {
        publish_animation(&c, &sha, store_cloak);
        return Outcome::Skipped;
    }
    started();
    let (status, body) = match c.put_png(&format!("{base}/cape/{uuid}"), &bytes) {
        Ok(r) => r,
        Err(e) => {
            c.log(format!("cape publish failed: {e}"));
            return Outcome::Error;
        }
    };
    match status {
        200 => {
            write_marker(&marker, uuid, &sha, "");
            let visible = !body.contains("\"visible\":false");
            let rating = json_string(&body, "rating").to_lowercase();
            let outcome = match rating.as_str() {
                "safe" => Outcome::Published,
                "" if visible => Outcome::Published,
                "suggestive" => Outcome::Suggestive,
                "explicit" => Outcome::Mature,
                _ => Outcome::Pending,
            };
            c.log(format!("cape uploaded ({}B) rating={} -> {}", bytes.len(), if rating.is_empty() { "?" } else { &rating }, status_name(outcome)));
            publish_animation(&c, &sha, store_cloak);
            outcome
        }
        422 => {
            if body.contains("role_cloak") {
                c.log("cape NOT published: that cloak colour belongs to a role this account does not have");
                return Outcome::RoleCloak;
            }
            let which = json_string(&body, "cape");
            let named = if which.is_empty() { String::new() } else { format!(" ({which})") };
            if body.contains("resembles_store_cosmetic") {
                c.log(format!("cape NOT published: it is a store cloak this account does not own{named}"));
                return Outcome::StoreCloak;
            }
            if body.contains("resembles_official_cape") {
                c.log(format!("cape NOT published: resembles an official Minecraft cape{named}"));
                return Outcome::OfficialCape;
            }
            c.log("cape NOT published: the image was refused by content review.");
            Outcome::ContentRefused
        }
        503 if body.contains("moderation_unavailable") => {
            c.log("cape NOT published: content review is unavailable right now. It will retry on the next launch; your cape still shows for you.");
            Outcome::Unavailable
        }
        400 if body.contains("bad_dimensions") => {
            c.log(format!(
                "cape NOT published: backend only accepts vanilla cape sizes (64x32 up to 1024x512); current image is a different size. {body}"
            ));
            Outcome::BadImage
        }
        _ => {
            c.log(format!("cape PUT -> {status} {body}"));
            Outcome::Error
        }
    }
}

/// Publish for the active account (renewed first when stale),
/// a backend session, then [`publish`]. Skipped with no account, no backend or a name the backend refuses;
/// Unavailable when no session could be had (the player asked for a publish and did not get one). Blocking.
pub fn screen(app: &AppHandle, started: &mut dyn FnMut()) -> Outcome {
    let hub = app.state::<crate::state::StateHub>();
    let accounts = hub.get(&["accounts"]).unwrap_or(Value::Null);
    let active = hub.get(&["activeAccountId"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    let Some(stored) = crate::accounts::active_account(&accounts, &active).cloned() else { return Outcome::Skipped };
    let base = crate::cloak::base_url(app);
    let Some(uuid) = crate::bsession::normalize_uuid(&text(&stored["uuid"])).filter(|_| !base.is_empty()) else {
        return Outcome::Skipped;
    };
    if !crate::bsession::valid_name(&text(&stored["displayName"])) {
        return Outcome::Skipped;
    }
    crate::launchsession::refresh_now(app, &stored); // saved to state when it renewed; bearer() reads it back
    match crate::bsession::bearer(app, false) {
        Some((base, token)) => publish(app, &base, &token, &uuid, started),
        None => Outcome::Unavailable,
    }
}

/// The words for the `cape.check` push: (title, message, level, refused). The official-cape text does not
/// name the cape it matched - the Outcome does not carry it (it is in backend.log).
pub fn verdict_text(o: Outcome) -> (&'static str, &'static str, &'static str, bool) {
    const REMOVED: &str = "We removed your cape";
    match o {
        Outcome::Published => ("Looks good", "Your cape passed the check and is live. Everyone on Sour Client can see it, whatever their Content Filter is set to.", "good", false),
        Outcome::Pending => ("Only you can see it for now", "Your cape was accepted but has not been checked yet, so for now only you can see it. Once it has been reviewed, other players will see it \u{2014} unless it is rated adult.", "warn", false),
        Outcome::Suggestive => ("Most players will see it", "Your cape is live. It was rated borderline, so the only players who won't see it are the ones who set their Content Filter to \u{201c}Strict\u{201d}. You always see it yourself.", "warn", false),
        Outcome::Mature => ("Most players won't see it", "Your cape was rated adult, so it is hidden by default. Only players who set their Content Filter to \u{201c}Show Everything\u{201d} will see it \u{2014} most people never change it, so most people won't. You always see it yourself. If you think this was wrong, email contact@sourclient.com.", "warn", false),
        Outcome::OfficialCape => (REMOVED, "That image looks like an official Minecraft cape, so it cannot be used. Minecraft's rules do not allow capes that imitate the official ones, and images that match are refused before they are stored. Pick a different image and try again \u{2014} anything you made yourself is fine.", "bad", true),
        Outcome::RoleCloak => (REMOVED, "That cloak is in the Beta Tester or Developer colours, which only people with that role can wear. Pick one of the other colours, or a different image, and try again.", "bad", true),
        Outcome::StoreCloak => (REMOVED, "That image is one of the cloaks from the Sour Client store, so it can only be worn by someone who owns it. Pick a different image and try again.", "bad", true),
        Outcome::ContentRefused => (REMOVED, "That image did not pass our content check, so it has not been uploaded. Nothing was stored. Pick a different image and try again. If you think this was wrong, email contact@sourclient.com and a person will look at it.", "bad", true),
        Outcome::BadImage => ("That image will not fit a cape", "Capes have to be a 2:1 image, from 64\u{d7}32 up to 1024\u{d7}512, and under 512 KB. Yours is a different shape. It still shows for you locally.", "warn", false),
        Outcome::Unavailable => ("Could not check it right now", "The check could not run, so nothing was uploaded. Your cape still shows for you, and the launcher will try again next time you start it.", "warn", false),
        Outcome::Removed => ("Cape taken down", "Your custom cloak is off, so your public cape has been removed. Other players no longer see it.", "good", false),
        Outcome::Skipped => ("", "", "good", false),
        Outcome::Error => ("Could not upload your cape", "The cape was not uploaded because Sour Client could not be reached. It still shows for you. ", "warn", false),
    }
}

/// `CapePublishResult.status()`.
pub fn status_name(o: Outcome) -> &'static str {
    match o {
        Outcome::Skipped => "skipped",
        Outcome::Removed => "removed",
        Outcome::Published => "published",
        Outcome::Suggestive => "suggestive",
        Outcome::Mature => "mature",
        Outcome::Pending => "pending",
        Outcome::RoleCloak => "role_cloak",
        Outcome::StoreCloak => "store_cloak",
        Outcome::OfficialCape => "official_cape",
        Outcome::ContentRefused => "content_refused",
        Outcome::Unavailable => "unavailable",
        Outcome::BadImage => "bad_image",
        Outcome::Error => "error",
    }
}

/// `ownsStoreItem`: this session's entitlements answer, fetched once when there is none yet.
fn owns_store_item(c: &Ctx, item: &str) -> bool {
    let me = c.app.state::<crate::meinfo::MeCache>();
    if let Some(owned) = me.owned(c.uuid) {
        return owned.iter().any(|o| o == item);
    }
    match c.client.exchange("GET", &format!("{}/entitlements/{}", c.base, c.uuid), Some(&c.auth(None)), None) {
        Ok((200, body)) => crate::meinfo::remember_entitlements(c.app, c.uuid, &body),
        Ok(_) => {}
        Err(e) => c.log(format!("entitlements read for store cloak failed: {e}")),
    }
    me.owned(c.uuid).is_some_and(|owned| owned.iter().any(|o| o == item))
}

fn server_has_cape(c: &Ctx) -> bool {
    match c.head(&format!("{}/cape/{}.png?filter=everything", c.base, c.uuid)) {
        Some((404, _)) => false,
        _ => true,
    }
}

fn server_has_animation(c: &Ctx) -> bool {
    match c.head(&format!("{}/cape/{}.png?filter=everything&anim=1", c.base, c.uuid)) {
        Some((404, _)) => false,
        Some((200, headers)) => headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("X-Sour-Cape-Anim")),
        _ => true,
    }
}

fn read_pic(path: &Path) -> Result<Pic, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    img::read_upright(&bytes).ok_or_else(|| format!("Could not decode processed cloak: {}", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

/// `writeSharedCape`: the framed picture (with side walls) as a cape atlas, down the ladder until under 512 KB.
fn shared_cape(c: &Ctx, processed: &Path) -> Result<Vec<u8>, String> {
    let art = read_pic(processed)?;
    let (z, ox, oy) = c.zoom();
    let framed = img::frame_for_cape(&art, z, ox, oy, img::average_colour(&art), img::WALL_STAGE_W);
    let target = c.processed_dir().join("cape-upload.png");
    let mut tried = Vec::new();
    for scale in SHARED_CAPE_SCALES {
        let png = img::cape_atlas(&framed, scale).png();
        write(&target, &png)?;
        tried.push(format!("{}x{}={}B", 64 * scale, 32 * scale, png.len()));
        if png.len() <= SHARED_CAPE_MAX_BYTES {
            let dropped = if scale == SHARED_CAPE_SCALES[0] { String::new() } else { format!("  [dropped from the top rung; tried {}]", tried.join(", ")) };
            c.cosmetics_log(format!("Shared cape atlas {}x{} {}B -> cape-upload.png{dropped}", 64 * scale, 32 * scale, png.len()));
            return Ok(png);
        }
    }
    Err("Cloak will not fit the 512KB cape limit even at 64x32".into())
}

/// `writeSharedSheet`: a finished cape sheet (Gold: texel-exact, store: smooth) under 256 KB.
fn shared_sheet(c: &Ctx, sheet_png: &Path, smooth: bool) -> Result<Vec<u8>, String> {
    let sheet = read_pic(sheet_png)?;
    let target = c.processed_dir().join("cape-upload.png");
    for scale in SHARED_CAPE_SCALES {
        let png = img::finished_atlas(&sheet, scale, smooth).png();
        write(&target, &png)?;
        if png.len() <= BUILT_IN_MAX_BYTES {
            return Ok(png);
        }
    }
    Err("Cloak sheet will not fit the 256KB cape limit".into())
}

struct Sheet {
    png: Vec<u8>,
    cols: i32,
    frames: usize,
    delay_ms: i32,
}

/// `writeSharedCapeSheet`: the GIF sampled into a square grid of cape atlases, under its byte budget.
fn shared_cape_sheet(c: &Ctx, gif: &crate::gif::Gif, max_cols: i32, hi: bool, finished: bool) -> Option<Sheet> {
    if gif.frames.len() < 2 {
        return None;
    }
    let delays: Vec<Option<i32>> = gif.delays_ms.iter().map(|d| Some(*d)).collect();
    let grid = max_cols.clamp(2, 8);
    let sample = img::sample_gif(gif.frames.len(), &delays, img::gif_loop_ms(&delays), (grid * grid) as usize);
    let (z, ox, oy) = c.zoom();
    let sampled: Vec<Pic> = sample
        .frames
        .iter()
        .map(|&i| {
            let f = &gif.frames[i];
            if finished { f.clone() } else { img::frame_for_cape(f, z, ox, oy, img::average_colour(f), img::STAGE_W) }
        })
        .collect();
    let target = c.processed_dir().join(if hi { "cape-upload-sheet-hi.png" } else { "cape-upload-sheet.png" });
    let budget = if hi { SHEET_HI_MAX_BYTES } else { SHEET_MAX_BYTES };
    let tag = if hi { " (hi)" } else { "" };
    for scale in SHARED_CAPE_SCALES {
        let sheet = if finished { img::compose_finished_sheet(&sampled, scale, sample.cols) } else { img::compose_atlas_sheet(&sampled, scale, sample.cols) };
        let png = sheet.png();
        if write(&target, &png).is_err() {
            return None;
        }
        if png.len() <= budget {
            c.cosmetics_log(format!(
                "Shared cape animation{tag} {0}x{0} grid, {1} frames @ {2}ms, {3}x{4} atlas tiles, {5}B",
                sample.cols, sampled.len(), sample.delay_ms, 64 * scale, 32 * scale, png.len()
            ));
            return Some(Sheet { png, cols: sample.cols, frames: sampled.len(), delay_ms: sample.delay_ms });
        }
    }
    let _ = std::fs::remove_file(&target);
    c.cosmetics_log(format!("Cloak animation{tag} will not fit the sheet size limit; publishing the still frame only."));
    None
}

fn anim_url(c: &Ctx, route: &str, s: &Sheet) -> String {
    format!("{}/cape/{}/{route}?cols={}&frames={}&delay={}", c.base, c.uuid, s.cols, s.frames, s.delay_ms)
}

/// `publishCapeAnimation`: only for a GIF cloak whose processed GIF is on disk.
fn publish_animation(c: &Ctx, still_sha: &str, finished: bool) {
    if !text(&c.cos["customCloakFormat"]).eq_ignore_ascii_case("gif") {
        return;
    }
    let path = c.processed_dir().join("current-cloak.gif");
    if !path.is_file() {
        return;
    }
    let gif = match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| crate::gif::read(&b)) {
        Ok(g) => g,
        Err(e) => {
            c.log(format!("cape animation publish failed (still frame unaffected): {e}"));
            return;
        }
    };
    let Some(mut sheet) = shared_cape_sheet(c, &gif, ANIM_MAX_GRID.load(std::sync::atomic::Ordering::Relaxed), false, finished) else { return };
    let mut sha = sha256(&sheet.png);
    let marker = c.marker();
    if sha == read_marker(&marker, c.uuid, "uploadedAnimSha") && server_has_animation(c) {
        return;
    }
    let mut reply = c.put_png(&anim_url(c, "anim", &sheet), &sheet.png);
    if let Ok((400, body)) = &reply {
        let max = json_int(body, "max");
        if body.contains("bad_grid") && max >= 2 && max < sheet.cols {
            ANIM_MAX_GRID.store(max, std::sync::atomic::Ordering::Relaxed);
            c.log(format!("cape animation: server takes at most {max}x{max}, rebuilding the {0}x{0} sheet to fit", sheet.cols));
            let Some(rebuilt) = shared_cape_sheet(c, &gif, max, false, finished) else { return };
            sheet = rebuilt;
            sha = sha256(&sheet.png);
            reply = c.put_png(&anim_url(c, "anim", &sheet), &sheet.png);
        }
    }
    match reply {
        Ok((200, body)) => {
            write_marker(&marker, c.uuid, still_sha, &sha);
            let visible = !body.contains("\"visible\":false");
            c.log(if visible {
                format!("cape animation published ({} frames @ {}ms, {}B) \u{2014} other players see it move", sheet.frames, sheet.delay_ms, sheet.png.len())
            } else {
                format!(
                    "cape animation uploaded ({} frames, {}B) \u{2014} waiting on content review. Other players see the still frame until it clears.",
                    sheet.frames,
                    sheet.png.len()
                )
            });
            publish_animation_hi(c, &gif, &sheet, finished);
        }
        Ok((404 | 405, _)) => c.log("cape animation skipped: this backend is older than animated capes. Other players see the first frame."),
        Ok((422, _)) => c.log("cape animation NOT published: the animation was refused by content review. Your still frame is still up."),
        Ok((status, body)) => c.log(format!("cape anim PUT -> {status} {body}")),
        Err(e) => c.log(format!("cape animation publish failed (still frame unaffected): {e}")),
    }
}

fn publish_animation_hi(c: &Ctx, gif: &crate::gif::Gif, small: &Sheet, finished: bool) {
    let Some(hi) = shared_cape_sheet(c, gif, small.cols, true, finished) else { return };
    if hi.png.len() <= small.png.len() {
        c.log("cape animation: hi sheet is no sharper than the small one, skipping it");
        return;
    }
    match c.put_png(&anim_url(c, "anim-hi", &hi), &hi.png) {
        Ok((200, _)) => c.log(format!(
            "cape animation (hi) published: {} frames in a {1}x{1} grid, {2}B \u{2014} updated clients see full-size tiles",
            hi.frames,
            hi.cols,
            hi.png.len()
        )),
        Ok((404 | 405, _)) => c.log("cape animation (hi) skipped: this backend predates the hi-detail sheet. Other players see the small one, which is unchanged."),
        Ok((status, body)) => c.log(format!("cape anim-hi PUT -> {status} {body}")),
        Err(e) => c.log(format!("cape animation (hi) publish failed (the small sheet is unaffected): {e}")),
    }
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// `jsonString`: the first `"field": "value"` in a body, loosely.
fn json_string(body: &str, field: &str) -> String {
    let key = format!("\"{field}\"");
    let Some(at) = body.find(&key) else { return String::new() };
    let rest = &body[at + key.len()..];
    let Some(colon) = rest.find(':') else { return String::new() };
    let rest = &rest[colon..];
    let Some(open) = rest.find('"') else { return String::new() };
    let rest = &rest[open + 1..];
    rest.find('"').map(|close| rest[..close].to_string()).unwrap_or_default()
}

fn json_int(body: &str, key: &str) -> i32 {
    let k = format!("\"{key}\"");
    let Some(at) = body.find(&k) else { return 0 };
    let rest = body[at + k.len()..].trim_start();
    let Some(rest) = rest.strip_prefix(':') else { return 0 };
    let digits: String = rest.trim_start().chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().unwrap_or(0)
}

/// `readMarker`: the key, for THIS account only.
fn read_marker(marker: &Path, uuid: &str, key: &str) -> String {
    let Ok(body) = std::fs::read_to_string(marker) else { return String::new() };
    let props = parse_properties(&body);
    if props.iter().find(|(k, _)| k == "uuid").map(|(_, v)| v.as_str()) != Some(uuid) {
        return String::new();
    }
    props.into_iter().find(|(k, _)| k == key).map(|(_, v)| v).unwrap_or_default()
}

fn parse_properties(body: &str) -> Vec<(String, String)> {
    body.lines()
        .map(str::trim_start)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with('!'))
        .filter_map(|l| {
            let at = l.find(['=', ':'])?;
            Some((l[..at].trim().to_string(), l[at + 1..].trim().to_string()))
        })
        .collect()
}

/// `writeMarker` (a `Properties.store` file).
fn write_marker(marker: &Path, uuid: &str, sha: &str, anim_sha: &str) {
    let now = chrono::Local::now().format("%a %b %d %H:%M:%S %Z %Y");
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let body = format!(
        "#Sour Client backend cape upload marker\r\n#{now}\r\nuploadedAnimSha={anim_sha}\r\nuuid={uuid}\r\nuploadedSha={sha}\r\nupdatedAt={ms}\r\n"
    );
    let _ = write(marker, body.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loose_json_reads_like_java() {
        let body = r#"{"rating": "Suggestive","visible":false,"error":"bad_grid","max": 6}"#;
        assert_eq!(json_string(body, "rating"), "Suggestive");
        assert_eq!(json_string(body, "cape"), "");
        assert_eq!(json_int(body, "max"), 6);
        assert_eq!(json_int(body, "cols"), 0);
    }

    #[test]
    fn the_marker_is_per_account() {
        let dir = std::env::temp_dir().join(format!("sour-capepub-{}", std::process::id()));
        let marker = dir.join("backend-upload.properties");
        write_marker(&marker, "u1", "abc", "def");
        assert_eq!(read_marker(&marker, "u1", "uploadedSha"), "abc");
        assert_eq!(read_marker(&marker, "u1", "uploadedAnimSha"), "def");
        assert_eq!(read_marker(&marker, "u2", "uploadedSha"), "");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
