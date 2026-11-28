//! Skin heads, for the account menu and card (accounts.rs) and the other pages.
//!
//! Disk cache: `<dataDirectory>/cache/heads/<uuid32>.png`, plus `-skin.png` and `-model.txt` beside it,
//! 24 h by mtime.
//!
//! The rules that matter: Mojang's profile endpoint gets one request per 350 ms from this process (the
//! endpoint rate-limits per IP, and the menu asks for every account at once); a failed fetch is not retried
//! for 90 s; one fetch per uuid at a time, later askers wait for it.

use base64::Engine;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

const TTL_MS: u128 = 24 * 60 * 60 * 1000;
const RETRY_AFTER_MS: i64 = 90_000;
const PROFILE_GAP_MS: i64 = 350;

pub type Waiter = Box<dyn FnOnce() + Send>;

#[derive(Default)]
pub struct Heads {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    /// uuid32 -> `data:image/png;base64,...`
    mem: HashMap<String, String>,
    in_flight: HashSet<String>,
    failed_at: HashMap<String, i64>,
    waiters: HashMap<String, Vec<Waiter>>,
}

/// What a lookup came to.
pub enum Lookup {
    Hit(String),
    /// Nobody is fetching it: the caller must (and is now marked in flight).
    Fetch,
    /// Someone already is, or it failed less than 90 s ago; `on_loaded` (if any) waits for that fetch.
    Wait,
}

static NEXT_PROFILE_SLOT: Mutex<i64> = Mutex::new(0);

impl Heads {
    pub fn lookup(&self, key: &str, now_ms: i64, on_loaded: Option<Waiter>) -> Lookup {
        let mut f = self.inner.lock().unwrap();
        if let Some(uri) = f.mem.get(key) {
            return Lookup::Hit(uri.clone());
        }
        if f.failed_at.get(key).is_some_and(|at| now_ms - at <= RETRY_AFTER_MS) {
            return Lookup::Wait; // failedRecently: no waiter, nothing is coming
        }
        f.failed_at.remove(key);
        if !f.in_flight.insert(key.to_string()) {
            if let Some(w) = on_loaded {
                f.waiters.entry(key.to_string()).or_default().push(w);
            }
            return Lookup::Wait;
        }
        if let Some(w) = on_loaded {
            f.waiters.entry(key.to_string()).or_default().push(w);
        }
        Lookup::Fetch
    }

    /// skin.rs's full-skin fetch shares the 90 s failure wait.
    pub fn failed_recently(&self, key: &str, now_ms: i64) -> bool {
        self.inner.lock().unwrap().failed_at.get(key).is_some_and(|at| now_ms - at <= RETRY_AFTER_MS)
    }

    pub fn mark_failed(&self, key: &str, now_ms: i64) {
        self.inner.lock().unwrap().failed_at.insert(key.to_string(), now_ms);
    }

    /// The launcher just changed this account's skin: this head is the truth now (None = not a skin; forget).
    pub fn remember(&self, key: &str, uri: Option<String>) {
        let mut f = self.inner.lock().unwrap();
        f.failed_at.remove(key);
        match uri {
            Some(uri) => f.mem.insert(key.to_string(), uri),
            None => f.mem.remove(key),
        };
    }

    /// The fetch's end: remember the head (or the failure) and hand back whoever waited for it - they run
    /// only on success.
    pub fn finish(&self, key: &str, uri: Option<String>, now_ms: i64) -> Vec<Waiter> {
        let mut f = self.inner.lock().unwrap();
        f.in_flight.remove(key);
        let waiters = f.waiters.remove(key).unwrap_or_default();
        match uri {
            Some(uri) => {
                f.mem.insert(key.to_string(), uri);
                waiters
            }
            None => {
                f.failed_at.insert(key.to_string(), now_ms);
                Vec::new()
            }
        }
    }
}

/// `SkinHeadService.normalize`: 32 lowercase hex, dashes dropped; anything else is no head.
pub fn normalize(uuid: &str) -> Option<String> {
    let key = uuid.replace('-', "").trim().to_ascii_lowercase();
    (key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit())).then_some(key)
}

/// `HomeActions.headDataUri(uuid, onLoaded)`: the head now, or None while it is fetched in the background
/// (`on_loaded` runs when it lands, on that thread).
pub fn head_or_fetch(app: &AppHandle, uuid: &str, on_loaded: Option<Waiter>) -> Option<String> {
    let key = normalize(uuid)?;
    match app.state::<Heads>().lookup(&key, now(), on_loaded) {
        Lookup::Hit(uri) => Some(uri),
        Lookup::Wait => None,
        Lookup::Fetch => {
            let app = app.clone();
            std::thread::spawn(move || {
                let dir = cache_dir(&app);
                let uri = load(dir.as_deref(), &key, now() as u128, &|url| fetch(url));
                for w in app.state::<Heads>().finish(&key, uri, now()) {
                    w();
                }
            });
            None
        }
    }
}

pub(crate) fn cache_dir(app: &AppHandle) -> Option<PathBuf> {
    let data = app.state::<crate::state::StateHub>().get(&["settings", "dataDirectory"])?;
    let data = data.as_str().filter(|s| !s.is_empty())?.to_string();
    Some(PathBuf::from(data).join("cache").join("heads"))
}

/// One GET: Some(body) on a 200, None otherwise (`SkinHeadService.get` / `fetchPng`).
pub(crate) fn fetch(url: &str) -> Option<Vec<u8>> {
    let client = crate::http::Client::new().ok()?;
    let opts = crate::http::ReqOpts { follow: true, timeout_ms: Some(8_000), range_from: None };
    match client.exchange_full("GET", url, None, None, opts) {
        Ok((200, _, body)) => Some(body),
        _ => None,
    }
}

/// The worker's body: the disk cache when fresh, else Mojang (profile -> textures -> skin), written back to
/// the disk cache as its three files.
pub fn load(dir: Option<&Path>, key: &str, now_ms: u128, get: &dyn Fn(&str) -> Option<Vec<u8>>) -> Option<String> {
    if let Some(dir) = dir {
        if let Some(head) = fresh(&dir.join(format!("{key}.png")), now_ms) {
            return Some(data_uri(&head));
        }
    }
    await_profile_slot();
    let profile = get(&format!("https://sessionserver.mojang.com/session/minecraft/profile/{key}"))?;
    let (url, slim) = textures(&String::from_utf8_lossy(&profile))?;
    let skin = get(&url)?;
    let head = extract_head(&skin)?;
    if let Some(dir) = dir {
        if std::fs::create_dir_all(dir).is_ok() {
            let _ = std::fs::write(dir.join(format!("{key}.png")), &head);
            let _ = std::fs::write(dir.join(format!("{key}-skin.png")), &skin);
            let _ = std::fs::write(dir.join(format!("{key}-model.txt")), if slim { "slim" } else { "classic" });
        }
    }
    Some(data_uri(&head))
}

pub(crate) fn fresh(file: &Path, now_ms: u128) -> Option<Vec<u8>> {
    let modified = std::fs::metadata(file).ok()?.modified().ok()?;
    let at = modified.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis();
    if now_ms.saturating_sub(at) > TTL_MS {
        return None;
    }
    let bytes = std::fs::read(file).ok()?;
    crate::exports::decode_png(&bytes).map(|_| bytes) // a torn file is a miss, as ImageIO.read's null is
}

pub(crate) fn await_profile_slot() {
    let wait = {
        let mut next = NEXT_PROFILE_SLOT.lock().unwrap();
        let now = now();
        let slot = now.max(*next);
        *next = slot + PROFILE_GAP_MS;
        slot - now
    };
    if wait > 0 {
        std::thread::sleep(std::time::Duration::from_millis(wait as u64));
    }
}

/// The profile's `textures` property -> (skin URL, slim).
pub fn textures(profile: &str) -> Option<(String, bool)> {
    let profile: Value = serde_json::from_str(profile).ok()?;
    let props = profile["properties"].as_array()?;
    let value = props.iter().find(|p| p["name"] == "textures").or_else(|| props.first())?["value"].as_str()?;
    let decoded = base64::engine::general_purpose::STANDARD.decode(value).ok()?;
    let textures: Value = serde_json::from_slice(&decoded).ok()?;
    let skin = &textures["textures"]["SKIN"];
    let url = skin["url"].as_str().filter(|u| u.starts_with("http://") || u.starts_with("https://"))?;
    let slim = skin["metadata"]["model"].as_str().is_some_and(|m| m.eq_ignore_ascii_case("slim"));
    Some((url.to_string(), slim))
}

/// `extractHead`: the 8x8 face at (8,8) with the hat layer at (40,8) drawn over it (SrcOver), as an RGBA PNG.
/// None for a skin smaller than 64x32.
pub fn extract_head(skin_png: &[u8]) -> Option<Vec<u8>> {
    let skin = crate::exports::decode_png(skin_png)?;
    let (w, h) = (skin.w as usize, skin.h as usize);
    if w < 64 || h < 32 {
        return None;
    }
    let px = |x: usize, y: usize| {
        let i = (y * w + x) * 4;
        [skin.rgba[i], skin.rgba[i + 1], skin.rgba[i + 2], skin.rgba[i + 3]]
    };
    let mut out = Vec::with_capacity(8 * 8 * 4);
    for y in 0..8 {
        for x in 0..8 {
            out.extend_from_slice(&src_over(px(40 + x, 8 + y), px(8 + x, 8 + y)));
        }
    }
    let mut png = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut png, 8, 8);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().ok()?;
        writer.write_image_data(&out).ok()?;
    }
    Some(png)
}

/// Non-premultiplied source-over (Java2D's drawImage onto an ARGB image).
fn src_over(src: [u8; 4], dst: [u8; 4]) -> [u8; 4] {
    let (sa, da) = (src[3] as u32, dst[3] as u32);
    if sa == 255 || da == 0 {
        return src;
    }
    if sa == 0 {
        return dst;
    }
    let oa = sa + da * (255 - sa) / 255;
    let c = |s: u8, d: u8| ((s as u32 * sa + d as u32 * da * (255 - sa) / 255 + oa / 2) / oa) as u8;
    [c(src[0], dst[0]), c(src[1], dst[1]), c(src[2], dst[2]), oa as u8]
}

pub fn data_uri(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png))
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skin_png(w: u32, h: u32, paint: &dyn Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
        let mut rgba = Vec::new();
        for y in 0..h {
            for x in 0..w {
                rgba.extend_from_slice(&paint(x, y));
            }
        }
        let mut png = Vec::new();
        let mut enc = png::Encoder::new(&mut png, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&rgba).unwrap();
        png
    }

    fn face_and_hat(x: u32, y: u32) -> [u8; 4] {
        match (x, y) {
            (8..=15, 8..=15) => [200, 10, 10, 255],                         // face: red
            (40, 8) => [0, 0, 255, 255],                                     // hat, top-left: opaque blue
            (41, 8) => [0, 255, 0, 0],                                       // hat: transparent
            _ => [9, 9, 9, if x >= 32 { 0 } else { 255 }],
        }
    }

    #[test]
    fn the_head_is_the_face_with_the_hat_over_it() {
        let head = extract_head(&skin_png(64, 64, &face_and_hat)).unwrap();
        let img = crate::exports::decode_png(&head).unwrap();
        assert_eq!((img.w, img.h), (8, 8));
        assert_eq!(&img.rgba[0..4], &[0, 0, 255, 255], "opaque hat wins");
        assert_eq!(&img.rgba[4..8], &[200, 10, 10, 255], "transparent hat shows the face");
        assert_eq!(&img.rgba[60..64], &[200, 10, 10, 255]);
        assert!(extract_head(&skin_png(32, 32, &face_and_hat)).is_none(), "too small");
        assert!(extract_head(&skin_png(64, 32, &face_and_hat)).is_some(), "the legacy 64x32 layout");
    }

    #[test]
    fn textures_come_out_of_the_profile() {
        let tex = r#"{"textures":{"SKIN":{"url":"http://textures.minecraft.net/texture/abc","metadata":{"model":"slim"}}}}"#;
        let b64 = base64::engine::general_purpose::STANDARD.encode(tex);
        let profile = format!(r#"{{"id":"x","name":"n","properties":[{{"name":"textures","value":"{b64}"}}]}}"#);
        assert_eq!(textures(&profile), Some(("http://textures.minecraft.net/texture/abc".into(), true)));
        let classic = base64::engine::general_purpose::STANDARD.encode(r#"{"textures":{"SKIN":{"url":"https://t/x"}}}"#);
        assert_eq!(textures(&format!(r#"{{"properties":[{{"name":"textures","value":"{classic}"}}]}}"#)), Some(("https://t/x".into(), false)));
        assert_eq!(textures(r#"{"properties":[]}"#), None);
        assert_eq!(textures("not json"), None);
    }

    #[test]
    fn uuids_normalize_like_java() {
        assert_eq!(normalize("1f2e3d4c-5b6a-4798-8a7b-6c5d4e3F2a1B").as_deref(), Some("1f2e3d4c5b6a47988a7b6c5d4e3f2a1b"));
        assert_eq!(normalize(""), None);
        assert_eq!(normalize("xyz"), None);
    }

    #[test]
    fn one_fetch_at_a_time_and_a_failure_waits_ninety_seconds() {
        let heads = Heads::default();
        let fired = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let f = fired.clone();
        assert!(matches!(heads.lookup("k", 0, None), Lookup::Fetch));
        assert!(matches!(heads.lookup("k", 1, Some(Box::new(move || { f.fetch_add(1, std::sync::atomic::Ordering::SeqCst); }))), Lookup::Wait));
        for w in heads.finish("k", Some("data:x".into()), 2) {
            w();
        }
        assert_eq!(fired.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert!(matches!(heads.lookup("k", 3, None), Lookup::Hit(ref u) if u == "data:x"));

        assert!(matches!(heads.lookup("bad", 0, None), Lookup::Fetch));
        assert!(heads.finish("bad", None, 1000).is_empty());
        assert!(matches!(heads.lookup("bad", 1000 + RETRY_AFTER_MS, None), Lookup::Wait));
        assert!(matches!(heads.lookup("bad", 1001 + RETRY_AFTER_MS, None), Lookup::Fetch));
    }

    #[test]
    fn a_fresh_disk_head_is_used_and_a_fetch_fills_the_cache_in_javas_files() {
        let dir = std::env::temp_dir().join(format!("sour-heads-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let skin = skin_png(64, 64, &face_and_hat);
        let tex = base64::engine::general_purpose::STANDARD.encode(r#"{"textures":{"SKIN":{"url":"https://skin/1","metadata":{"model":"slim"}}}}"#);
        let profile = format!(r#"{{"properties":[{{"name":"textures","value":"{tex}"}}]}}"#);
        let asked = std::cell::RefCell::new(Vec::new());
        let get = |url: &str| -> Option<Vec<u8>> {
            asked.borrow_mut().push(url.to_string());
            if url.contains("sessionserver") { Some(profile.clone().into_bytes()) } else { Some(skin.clone()) }
        };
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
        let uri = load(Some(&dir), "abc", now, &get).unwrap();
        assert!(uri.starts_with("data:image/png;base64,"));
        assert_eq!(asked.borrow().len(), 2);
        assert_eq!(std::fs::read_to_string(dir.join("abc-model.txt")).unwrap(), "slim");
        assert!(dir.join("abc-skin.png").is_file());
        // Second time: the disk, no network.
        assert_eq!(load(Some(&dir), "abc", now, &get).unwrap(), uri);
        assert_eq!(asked.borrow().len(), 2);
        // A day later the disk copy is stale.
        let _ = load(Some(&dir), "abc", now + TTL_MS + 60_000, &get);
        assert_eq!(asked.borrow().len(), 4);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
