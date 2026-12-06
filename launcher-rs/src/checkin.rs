//! The launcher's anti-tamper check-in, the counterpart of the mod's `SourTamperReport`.
//!
//! Once per start, 30 s in, on its own thread, one POST to a HARD-CODED `https://api.sourclient.com/client/launcher-hello`
//! (not the configurable backend, so a reskin pointed at its own server still reports here). The body is facts only:
//! version, OS/arch, the SHA-256 and file name of this executable, the product name / bundle id this binary was
//! built with, the hash of the brand art compiled in, the host of the backend it is pointed at, the id of its build
//! mark, and the active account's uuid. No IP is stored, no hardware id is sent. Whether any of that is a copy is
//! decided on the server, never here.
//!
//! The build mark: an official release build compiles in 16 random bytes (`SOUR_LAUNCHER_MARK`, build.rs); a build
//! from source has none. The check-in carries only `mark_id` (a hash), and `/auth/complete` carries
//! `HMAC-SHA256(mark, challenge)` so the backend can tell a login from one of our builds apart from any other client
//! that says it is the launcher. The challenge is the server's and single-use, so a proof cannot be replayed.
//!
//! The answer is always 204 and is ignored; a failure costs nothing and is never retried past `post_json`'s own.

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;
use tauri::{AppHandle, Manager};

include!(concat!(env!("OUT_DIR"), "/lmark.rs"));

/// Read through a volatile load so the 16 bytes stay in the binary as they are (not folded into the HMAC pads):
fn mark() -> Option<[u8; 16]> {
    // SAFETY: a plain read of an immutable static of a Copy type.
    unsafe { std::ptr::read_volatile(&MARK) }
}

const URL: &str = "https://api.sourclient.com/client/launcher-hello";
const DELAY_SECS: u64 = 30;
const VERSION: &str = env!("SOUR_LAUNCHER_VERSION");

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The public id of a mark (what the check-in carries). Same as backend `markId`.
pub fn mark_id(mark: &[u8; 16]) -> String {
    let mut h = Sha256::new();
    h.update(b"sour-lm:");
    h.update(mark);
    hex(&h.finalize()[..16])
}

fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner = Sha256::new();
    inner.update(block.map(|b| b ^ 0x36));
    inner.update(msg);
    let mut outer = Sha256::new();
    outer.update(block.map(|b| b ^ 0x5c));
    outer.update(inner.finalize());
    outer.finalize().into()
}

fn proof_with(mark: &[u8; 16], challenge: &str) -> String {
    hex(&hmac_sha256(mark, challenge.as_bytes())[..16])
}

/// The extra `/auth/complete` fields (handshake.rs): `"lv"` always, `"lp"` only from a marked build.
pub fn auth_fields(challenge: &str) -> String {
    let mut out = format!(r#","lv":{}"#, Value::from(VERSION));
    if let Some(mark) = mark() {
        out.push_str(&format!(r#","lp":"{}""#, proof_with(&mark, challenge)));
    }
    out
}

fn sha256_file(path: &Path) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Some(hex(&h.finalize()))
}

/// What the user sees the program called: the AppImage file on Linux, the `.app` bundle on a Mac, else the exe.
fn exe_name(exe: &Path, appimage: Option<&str>) -> String {
    if let Some(name) = appimage.and_then(|a| Path::new(a).file_name()).map(|n| n.to_string_lossy().into_owned()) {
        return name;
    }
    if let Some(app) = exe.ancestors().find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"))) {
        if let Some(n) = app.file_name() {
            return n.to_string_lossy().into_owned();
        }
    }
    exe.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

pub struct Facts {
    pub exe_sha: String,
    pub exe_name: String,
    pub product: String,
    pub ident: String,
    pub api: String,
    pub uuid: String,
}

pub fn body(f: &Facts) -> Value {
    json!({
        "version": VERSION,
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "exe": f.exe_sha,
        "exeName": f.exe_name,
        "build": mark().map(|m| mark_id(&m)).unwrap_or_default(),
        "product": f.product,
        "ident": f.ident,
        "brand": BRAND_SHA,
        "api": f.api,
        "uuid": f.uuid,
    })
}

fn url() -> String {
    // A debug build may be pointed at a local backend for testing; a release build never can.
    #[cfg(debug_assertions)]
    if let Ok(u) = std::env::var("SOUR_CHECKIN_URL") {
        if !u.trim().is_empty() {
            return u.trim().to_string();
        }
    }
    URL.to_string()
}

pub fn send(url: &str, body: &Value) -> Result<(), String> {
    crate::http::Client::new()?.post_json(url, &body.to_string()).map(|_| ())
}

/// main.rs setup: the one check-in of this run.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(DELAY_SECS));
        let exe = std::env::current_exe().unwrap_or_default();
        let appimage = std::env::var("APPIMAGE").ok();
        let hub = app.state::<crate::state::StateHub>();
        let settings = hub.get(&["settings"]).unwrap_or(Value::Null);
        let active = hub.get(&["activeAccountId"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
        let uuid = hub
            .get(&["accounts"])
            .and_then(|l| l.as_array().and_then(|l| l.iter().find(|a| !active.is_empty() && a["id"].as_str() == Some(active.as_str())).and_then(|a| a["uuid"].as_str().map(str::to_string))))
            .unwrap_or_default();
        let config = app.config();
        let facts = Facts {
            exe_sha: sha256_file(&exe).unwrap_or_default(),
            exe_name: exe_name(&exe, appimage.as_deref()),
            product: config.product_name.clone().unwrap_or_default(),
            ident: config.identifier.clone(),
            api: crate::exports::backend_base_url(&settings),
            uuid,
        };
        if let Err(e) = send(&url(), &body(&facts)) {
            eprintln!("[checkin] not sent: {e}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_matches_rfc_4231_case_2() {
        assert_eq!(hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")), "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
    }

    #[test]
    fn cross_language_vectors() {
        // backend/test/launchertamper.test.mjs asserts the same two strings for the same mark.
        let mark = [7u8; 16];
        assert_eq!(mark_id(&mark), "2c2c31928fb94ed26aa1916377c69b79");
        assert_eq!(proof_with(&mark, "challenge-1"), "94e5fe4e35d94ece9d472f068fa2674b");
    }

    #[test]
    fn auth_fields_name_the_version_and_prove_only_when_marked() {
        let f = auth_fields("CH");
        assert!(f.starts_with(&format!(r#","lv":"{VERSION}""#)));
        assert_eq!(f.contains(r#""lp":""#), mark().is_some());
        let v: Value = serde_json::from_str(&format!(r#"{{"challenge":"CH"{f}}}"#)).unwrap();
        assert_eq!(v["lv"], VERSION);
    }

    #[test]
    fn exe_names() {
        // Only Windows splits a path on '\'; on a Mac this whole string is one file name.
        #[cfg(windows)]
        assert_eq!(exe_name(Path::new(r"C:\Program Files\SourClient\SourClient.exe"), None), "SourClient.exe");
        assert_eq!(exe_name(Path::new("/Applications/Sour Client.app/Contents/MacOS/SourClient"), None), "Sour Client.app");
        assert_eq!(exe_name(Path::new("/tmp/.mount_x/usr/bin/SourClient"), Some("/home/a/SourClient-1.0.99-x86_64.AppImage")), "SourClient-1.0.99-x86_64.AppImage");
    }

    #[test]
    fn body_carries_facts_and_no_raw_mark() {
        let f = Facts { exe_sha: "a".repeat(64), exe_name: "SourClient.exe".into(), product: "SourClient".into(), ident: "com.sourclient.launcher".into(), api: "https://api.sourclient.com".into(), uuid: "u".into() };
        let b = body(&f);
        assert_eq!(b["version"], VERSION);
        assert_eq!(b["brand"].as_str().unwrap().len(), 64);
        assert_eq!(b["build"].as_str().unwrap().len(), if mark().is_some() { 32 } else { 0 });
        if let Some(m) = mark() {
            assert!(!b.to_string().contains(&hex(&m)), "the raw mark never leaves the binary");
        }
    }

    #[test]
    fn hashes_its_own_test_binary() {
        let exe = std::env::current_exe().unwrap();
        assert_eq!(sha256_file(&exe).unwrap().len(), 64);
    }

    /// End to end against a running backend (not run by default):
    /// `SOUR_CHECKIN_URL=http://127.0.0.1:8787/client/launcher-hello cargo test checkin::tests::live -- --ignored`
    #[test]
    #[ignore]
    fn live() {
        let url = std::env::var("SOUR_CHECKIN_URL").expect("SOUR_CHECKIN_URL");
        let exe = std::env::current_exe().unwrap();
        let product = std::env::var("CHECKIN_PRODUCT").unwrap_or_else(|_| "SourClient".into());
        let f = Facts { exe_sha: sha256_file(&exe).unwrap(), exe_name: exe_name(&exe, None), product, ident: "com.sourclient.launcher".into(), api: "https://api.sourclient.com".into(), uuid: std::env::var("CHECKIN_UUID").unwrap_or_default() };
        send(&url, &body(&f)).expect("sent");
    }

    /// The real handshake (handshake.rs, so the real `auth_fields`) against a SOUR_DEV_AUTH=1 backend:
    /// `SOUR_LIVE_BASE=http://127.0.0.1:8787 cargo test checkin::tests::live_auth -- --ignored`
    #[test]
    #[ignore]
    fn live_auth() {
        use crate::handshake::{Handshakes, Outcome, Request};
        let base = std::env::var("SOUR_LIVE_BASE").expect("SOUR_LIVE_BASE");
        let uuid = std::env::var("CHECKIN_UUID").unwrap_or_else(|_| "0".repeat(31) + "9");
        let client = crate::http::Client::new().unwrap();
        let post = |url: &str, body: &str| client.exchange("POST", url, Some("Content-Type: application/json"), Some(body.as_bytes()));
        let req = Request { base: &base, uuid: &uuid, name: "Tester", access_token: "" };
        let mut log = vec![];
        let out = Handshakes::default().run(&req, &|| 0, &post, "http://127.0.0.1:1/join", &mut log);
        assert!(matches!(out, Outcome::Ok { .. }), "{out:?} {log:?}");
    }
}
