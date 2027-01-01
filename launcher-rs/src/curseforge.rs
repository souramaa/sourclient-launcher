//! CurseForge through the Sour backend's proxy: the launcher holds no CurseForge key.
//!
//! - Every call carries `Authorization: Bearer <Sour session token>` (bsession.rs), held only for the request.
//!   It is never written to a log or a file.
//! - One try per call (`once_*`): the proxy caches and rate-limits itself, so a retry here would only add delay.
//! - 503 (key not configured / busy), 404 (routes not deployed yet), no session, or a backend set to off all mean
//!   "CurseForge unavailable" and the page shows Modrinth alone.
//! - Ids are CurseForge's numbers as strings. Inside the mods index and the install planner a CurseForge project
//!   is written `cf:<id>` so it can never collide with a Modrinth id; the page always sees the bare number plus
//!   `source: "curseforge"`.
//! - A CurseForge file is reshaped into a Modrinth-like version (`version_number`, `files[0]`, `dependencies`
//!   with `cf:` project ids, `source: "curseforge"`), so `modlocal`'s chooser, planner and installer are shared.
//!   Its download URL is asked for only when it is about to be fetched, because an author can turn third-party
//!   downloads off: then install answers `{needsBrowser: true, url, fileName}`.

use crate::http::Client;
use serde_json::{json, Value};

pub const PREFIX: &str = "cf:";
/// What a failed call says when the reason is "CurseForge is not available here", so callers can tell it apart.
pub const UNAVAILABLE: &str = "CurseForge isn’t available right now. Try again later.";

#[derive(Clone)]
pub struct Cf {
    pub base: String,
    token: String,
}

impl std::fmt::Debug for Cf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Cf {{ base: {:?}, token: <hidden> }}", self.base)
    }
}

/// What `read` answers for a 401, so `Link::call` can ask for a fresh token and try once more.
pub const SIGNED_OUT: &str = "Sign in again to use CurseForge.";

/// The backend URL and a session token. None = no backend, not signed in, or no session.
pub async fn session(app: &tauri::AppHandle) -> Option<Cf> {
    session_ask(app, false).await
}

/// `forget`: drop the held token first (the proxy just answered 401 to it), so a new one is minted.
pub async fn session_ask(app: &tauri::AppHandle, forget: bool) -> Option<Cf> {
    // The shell's own token store (bsession.rs); blocking (it may run the handshake), so off the runtime.
    let app = app.clone();
    let got = tauri::async_runtime::spawn_blocking(move || crate::bsession::bearer(&app, forget)).await.ok()??;
    Some(Cf { base: got.0.trim_end_matches('/').to_string(), token: got.1 })
}

/// The same, from a blocking thread that is not inside the async runtime (the Play-time ask).
pub fn session_blocking(app: &tauri::AppHandle, forget: bool) -> Option<Cf> {
    tauri::async_runtime::block_on(session_ask(app, forget))
}

/// A session asked for lazily (only when a CurseForge call is really made) and kept for the request; a 401 drops
/// it, gets a fresh token and tries once more.
pub struct Link {
    cached: std::sync::Mutex<Option<Option<Cf>>>,
    fetch: Box<dyn Fn(bool) -> Option<Cf> + Send + Sync>,
}

impl Link {
    pub fn new(fetch: impl Fn(bool) -> Option<Cf> + Send + Sync + 'static) -> Link {
        Link { cached: std::sync::Mutex::new(None), fetch: Box::new(fetch) }
    }

    /// A blocking-thread link that asks the helper (the mods worker, the Play-time pass).
    pub fn for_app(app: &tauri::AppHandle) -> Link {
        let app = app.clone();
        Link::new(move |forget| session_blocking(&app, forget))
    }

    #[cfg(test)]
    pub fn none() -> Link {
        Link::new(|_| None)
    }

    fn current(&self, forget: bool) -> Option<Cf> {
        let mut c = self.cached.lock().unwrap_or_else(|p| p.into_inner());
        if forget || c.is_none() {
            *c = Some((self.fetch)(forget));
        }
        c.clone().flatten()
    }

    pub fn call(&self, f: impl Fn(&Cf) -> Result<Value, String>) -> Result<Value, String> {
        let cf = self.current(false).ok_or_else(|| UNAVAILABLE.to_string())?;
        match f(&cf) {
            Err(e) if e == SIGNED_OUT => f(&self.current(true).ok_or_else(|| UNAVAILABLE.to_string())?),
            other => other,
        }
    }
}

/// The bearer header for any backend route (standing.rs uses it too).
pub fn bearer_header(cf: &Cf) -> String {
    header(cf)
}

/// The Friends live stream (server-sent events).
pub fn stream_header(cf: &Cf) -> String {
    format!("Accept: text/event-stream\r\nAuthorization: Bearer {}", cf.token)
}

fn header(cf: &Cf) -> String {
    format!("Accept: application/json\r\nContent-Type: application/json\r\nAuthorization: Bearer {}", cf.token)
}

fn read(path: &str, answer: Result<Result<String, u32>, String>) -> Result<Value, String> {
    match answer? {
        Ok(text) => serde_json::from_str(&text).map_err(|e| format!("The backend answered something that isn’t JSON ({e}): {path}")),
        Err(404 | 503) => Err(UNAVAILABLE.into()),
        Err(401) => Err(SIGNED_OUT.into()),
        Err(429) => Err("CurseForge is busy - try again in a minute.".into()),
        Err(code) => Err(format!("CurseForge answered HTTP {code} for {path}.")),
    }
}

pub fn get(client: &Client, cf: &Cf, path: &str) -> Result<Value, String> {
    read(path, client.once_text(&format!("{}{path}", cf.base), Some(&header(cf))))
}

pub fn post(client: &Client, cf: &Cf, path: &str, body: &Value) -> Result<Value, String> {
    read(path, client.once_post_text(&format!("{}{path}", cf.base), &header(cf), &body.to_string()))
}

/// CurseForge's fingerprint: MurmurHash2 (seed 1) over the bytes with 9, 10, 13 and 32 removed - the backend's
/// `curseforgeFingerprint`, line for line.
pub fn fingerprint(buf: &[u8]) -> u32 {
    let bytes: Vec<u8> = buf.iter().copied().filter(|b| !matches!(b, 9 | 10 | 13 | 32)).collect();
    const M: u32 = 0x5bd1_e995;
    let len = bytes.len();
    let mut h: u32 = 1 ^ (len as u32);
    let mut i = 0;
    while len - i >= 4 {
        let mut k = u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
        k = k.wrapping_mul(M);
        k ^= k >> 24;
        k = k.wrapping_mul(M);
        h = h.wrapping_mul(M) ^ k;
        i += 4;
    }
    let rest = len - i;
    if rest == 3 {
        h ^= (bytes[i + 2] as u32) << 16;
    }
    if rest >= 2 {
        h ^= (bytes[i + 1] as u32) << 8;
    }
    if rest >= 1 {
        h ^= bytes[i] as u32;
        h = h.wrapping_mul(M);
    }
    h ^= h >> 13;
    h = h.wrapping_mul(M);
    h ^= h >> 15;
    h
}

/// A string or numeric id as a string (CurseForge ids are numbers upstream, strings from the proxy).
pub fn st(v: &Value, k: &str) -> String {
    match &v[k] {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// A proxy `Version` as a Modrinth-shaped version (see the module doc).
pub fn as_version(v: &Value) -> Value {
    json!({
        "source": "curseforge",
        "id": st(v, "id"),
        "project_id": format!("{PREFIX}{}", st(v, "projectId")),
        "version_number": st(v, "number"),
        "date_published": st(v, "date"),
        "version_type": st(v, "channel"),
        "loaders": v["loaders"],
        "game_versions": v["gameVersions"],
        "dependencies": v["requiredDeps"].as_array().into_iter().flatten()
            .map(|d| json!({ "project_id": format!("{PREFIX}{}", st(d, "id")), "dependency_type": "required", "title": st(d, "title") }))
            .collect::<Vec<_>>(),
        "files": [{ "primary": true, "filename": st(v, "fileName"), "url": "", "hashes": { "sha1": st(&v["hashes"], "sha1") } }],
        "downloadable": v["downloadable"],
        "pageUrl": v["pageUrl"],
        "changelog": "",
    })
}

/// A CurseForge download URL we will fetch: https on `forgecdn.net` only (the proxy refuses others too).
pub fn cdn_ok(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("").to_ascii_lowercase();
    !host.contains(['@', ':']) && (host == "forgecdn.net" || host.ends_with(".forgecdn.net"))
}

/// `loader` as the proxy spells it; the profile's Modrinth loader names are the same words. A pack has none.
pub fn query(target: &crate::modrinth::Target) -> String {
    if crate::modrinth::is_pack(target) {
        return format!("gameVersion={}", crate::modrinth::enc(&target.game_version));
    }
    format!("gameVersion={}&loader={}", crate::modrinth::enc(&target.game_version), crate::modrinth::enc(&target.loader))
}

/// `mods.search` sort names -> the proxy's.
pub fn sort(ours: &str) -> &'static str {
    match ours {
        "dl" => "downloads",
        "fol" => "follows",
        "upd" | "new" => "updated",
        "az" => "name",
        _ => "relevance",
    }
}

/// A proxy `Hit` as the page's Hit (installed flags are set by the caller).
pub fn hit(h: &Value) -> Value {
    let mut out = h.clone();
    out["id"] = Value::from(st(h, "id"));
    out["alsoOn"] = json!([]);
    out["clash"] = Value::Null;
    out["installed"] = Value::from(false);
    out["installedVersion"] = Value::Null;
    out
}

/// A proxy `Version` as the page's version row (`mods.versions`).
pub fn version_row(v: &Value) -> Value {
    json!({
        "id": st(v, "id"),
        "number": st(v, "number"),
        "date": st(v, "date"),
        "channel": st(v, "channel"),
        "sizeBytes": v["sizeBytes"],
        "requiredDeps": v["requiredDeps"],
        "changelog": Value::Null,
        "downloadable": v["downloadable"],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_matches_the_reference_on_known_shapes() {
        // Whitespace bytes are not part of the hash.
        assert_eq!(fingerprint(b"a b\tc\r\n"), fingerprint(b"abc"));
        // Produced by the backend's JS reference (`curseforgeFingerprint`): every tail
        // length 0-3 plus whitespace stripping. On a real jar the two agreed too (IPN 2.2.6 -> 4186140920).
        let reference: [(&[u8], u32); 7] = [
            (b"", 1540447798),
            (b"a", 626045324),
            (b"ab", 1692487918),
            (b"abc", 1621425345),
            (b"abcd", 3376380438),
            (b"hello world jar bytes", 42794810),
            (b"The quick brown fox\r\njumps", 1051591822),
        ];
        for (input, want) in reference {
            assert_eq!(fingerprint(input), want, "{:?}", String::from_utf8_lossy(input));
        }
        // Optional real-jar check: point SOUR_TEST_IPN_JAR at InventoryProfilesNext-fabric-1.21.11-2.2.6.jar.
        if let Some(jar) = std::env::var_os("SOUR_TEST_IPN_JAR").and_then(|p| std::fs::read(p).ok()) {
            assert_eq!(fingerprint(&jar), 4186140920);
        }
    }

    #[test]
    fn only_forgecdn_downloads_are_fetched() {
        assert!(cdn_ok("https://edge.forgecdn.net/files/5000/1/jei.jar"));
        assert!(cdn_ok("https://mediafilez.forgecdn.net/files/1/2/a.jar"));
        for bad in ["http://edge.forgecdn.net/a.jar", "https://forgecdn.net.evil.com/a.jar", "https://evil.com/edge.forgecdn.net/a.jar", "https://x@edge.forgecdn.net/a.jar", "https://www.curseforge.com/minecraft/mc-mods/jei/files/1"] {
            assert!(!cdn_ok(bad), "{bad}");
        }
    }

    #[test]
    fn a_401_asks_for_a_new_token_once() {
        let asked = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
        let a2 = asked.clone();
        let link = Link::new(move |forget| {
            a2.lock().unwrap().push(forget);
            Some(Cf { base: "b".into(), token: if forget { "new".into() } else { "old".into() } })
        });
        let got = link.call(|cf| if cf.token == "old" { Err(SIGNED_OUT.into()) } else { Ok(json!(cf.token)) });
        assert_eq!(got, Ok(json!("new")));
        assert_eq!(*asked.lock().unwrap(), vec![false, true]);
        // Kept for the request: the next call asks nobody.
        assert_eq!(link.call(|cf| Ok(json!(cf.token))), Ok(json!("new")));
        assert_eq!(asked.lock().unwrap().len(), 2);
        assert_eq!(Link::none().call(|_| Ok(json!(1))), Err(UNAVAILABLE.to_string()));
    }

    #[test]
    fn versions_reshape_for_the_planner() {
        let v = json!({ "source": "curseforge", "projectId": "238222", "id": "5000", "number": "JEI 1.0", "fileName": "jei-1.0.jar",
            "date": "2026-01-01T00:00:00Z", "channel": "release", "gameVersions": ["1.8.9"], "loaders": ["forge"],
            "requiredDeps": [{ "source": "curseforge", "id": "1234", "title": "Lib" }], "hashes": { "sha1": "ab" }, "downloadable": true });
        let m = as_version(&v);
        assert_eq!((m["project_id"].as_str(), m["version_number"].as_str()), (Some("cf:238222"), Some("JEI 1.0")));
        assert_eq!(m["dependencies"][0]["project_id"], "cf:1234");
        assert_eq!(m["files"][0]["filename"], "jei-1.0.jar");
    }
}
