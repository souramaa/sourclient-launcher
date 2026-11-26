//! The key for the tokens in the files a running game shares with the launcher (26-11).
//!
//! Three files in `<profile>/sourclient/` carry a live token: `accounts.json` (the in-game account switcher's list,
//! a Minecraft token for every signed-in account), `backend-session.json` (the game's Sour backend bearer) and
//! `active-account.json` (the account the game switched to). They used to hold those tokens as plain text, so a
//! zipped and shared profile folder, or any program that read it, carried every account with it.
//!
//! Now only the TOKEN FIELDS are sealed - AES-256-GCM, `sgk1:` + base64(nonce 12 || ciphertext+tag) - and the rest of
//! each file stays readable (names, uuids, tiers), so nothing else that reads them changes. The key is one random
//! 32 bytes per launcher home, kept in `<home>/.sourclient/game-key` wrapped by `dpapi::protect` (DPAPI on Windows,
//! tokenlock elsewhere), and handed to each game it starts in the `SOUR_GAME_KEY` environment variable: never on the
//! command line, never in the profile folder. The game (SourGameKey.java, all three versions) unseals with the
//! same key and seals what it writes back.
//!
//! What this does not cover, and cannot: code running INSIDE the game. It can read the game's own environment and
//! the session the game is playing on, as on every Minecraft launcher.
//!
//! Fail-safe rules. `seal` with no key gives "" (an empty token, so the switcher cannot switch: never plaintext);
//! `open` passes an unmarked value through (a file an older game wrote) and gives "" for a marked one it cannot
//! open.

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const PREFIX: &str = "sgk1:";
pub const ENV: &str = "SOUR_GAME_KEY";
const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

fn key_file() -> PathBuf {
    crate::install::home().join(".sourclient").join("game-key")
}

/// The key, loaded (or made) once per run. None only when the OS has no randomness to give.
pub fn key() -> Option<[u8; 32]> {
    static KEY: OnceLock<Option<[u8; 32]>> = OnceLock::new();
    *KEY.get_or_init(|| load_or_make(&key_file(), crate::dpapi::protect, crate::dpapi::reveal))
}

/// The key as the game gets it (`SOUR_GAME_KEY`), standard base64.
pub fn key_text() -> Option<String> {
    key().map(|k| B64.encode(k))
}

fn decode_key(text: &str) -> Option<[u8; 32]> {
    B64.decode(text.trim()).ok()?.try_into().ok()
}

/// Read the stored key, or make one and store it. A key that cannot be STORED still serves this run: every game
/// this launcher starts gets it, so the only cost is that a game outliving a launcher restart loses its switcher
/// list until it is relaunched.
fn load_or_make(path: &Path, protect: impl Fn(&str) -> String, reveal: impl Fn(&str) -> String) -> Option<[u8; 32]> {
    if let Ok(stored) = std::fs::read_to_string(path) {
        if let Some(k) = decode_key(&reveal(stored.trim())) {
            return Some(k);
        }
        crate::slog!("[gamekey] stored key unreadable - making a new one (games started before this re-read nothing)");
    }
    let mut k = [0u8; 32];
    getrandom::getrandom(&mut k).ok()?;
    let body = protect(&B64.encode(k));
    let written = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| {
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, body).and_then(|()| std::fs::rename(&tmp, path))
    });
    if let Err(e) = written {
        crate::slog!("[gamekey] key not stored ({e}) - using it for this run only");
    }
    Some(k)
}

/// Seal a token for a game file. "" stays "", and with no key the answer is "" (never the plaintext).
pub fn seal(plain: &str) -> String {
    match key() {
        Some(k) => seal_with(&k, plain),
        None => String::new(),
    }
}

/// Open a token from a game file. Unmarked = an older game's plaintext, passed through.
pub fn open(stored: &str) -> String {
    if !stored.starts_with(PREFIX) {
        return stored.to_string();
    }
    key().map(|k| open_with(&k, stored)).unwrap_or_default()
}

pub fn seal_with(key: &[u8; 32], plain: &str) -> String {
    if plain.is_empty() {
        return String::new();
    }
    let mut nonce = [0u8; 12];
    if getrandom::getrandom(&mut nonce).is_err() {
        return String::new();
    }
    let Ok(cipher) = Aes256Gcm::new_from_slice(key) else { return String::new() };
    let Ok(sealed) = cipher.encrypt(Nonce::from_slice(&nonce), plain.as_bytes()) else { return String::new() };
    let mut blob = nonce.to_vec();
    blob.extend(sealed);
    format!("{PREFIX}{}", B64.encode(blob))
}

pub fn open_with(key: &[u8; 32], stored: &str) -> String {
    let Some(body) = stored.strip_prefix(PREFIX) else { return stored.to_string() };
    let Ok(blob) = B64.decode(body.trim()) else { return String::new() };
    if blob.len() < 12 + 16 {
        return String::new();
    }
    let Ok(cipher) = Aes256Gcm::new_from_slice(key) else { return String::new() };
    cipher
        .decrypt(Nonce::from_slice(&blob[..12]), &blob[12..])
        .ok()
        .and_then(|p| String::from_utf8(p).ok())
        .unwrap_or_default()
}

/// Every profile's game files from before the key: the plain-text tokens they hold are blanked in place (the
/// launcher rewrites `accounts.json` and `backend-session.json` sealed at the next launch or poll, and
/// `active-account.json` is dropped at every launch anyway). Run once per launcher start, off the UI thread.
/// Returns how many files it changed.
pub fn scrub_plaintext(instances_root: &Path) -> usize {
    let Ok(dirs) = std::fs::read_dir(instances_root) else { return 0 };
    let mut changed = 0;
    for dir in dirs.flatten() {
        let folder = dir.path().join("sourclient");
        for name in ["accounts.json", "backend-session.json", "active-account.json"] {
            let file = folder.join(name);
            let Ok(raw) = std::fs::read_to_string(&file) else { continue };
            let Some(scrubbed) = scrub_text(&raw) else { continue };
            if std::fs::write(&file, scrubbed).is_ok() {
                changed += 1;
            }
        }
    }
    changed
}

/// The file with every unsealed `"token"` blanked, or None when it holds none.
fn scrub_text(raw: &str) -> Option<String> {
    let mut value: serde_json::Value = serde_json::from_str(raw).ok()?;
    let mut hit = false;
    blank_tokens(&mut value, &mut hit);
    hit.then(|| value.to_string())
}

fn blank_tokens(v: &mut serde_json::Value, hit: &mut bool) {
    match v {
        serde_json::Value::Object(map) => {
            for (k, child) in map.iter_mut() {
                if k == "token" {
                    if let Some(s) = child.as_str() {
                        if !s.is_empty() && !s.starts_with(PREFIX) {
                            *child = serde_json::Value::String(String::new());
                            *hit = true;
                        }
                    }
                } else {
                    blank_tokens(child, hit);
                }
            }
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(|c| blank_tokens(c, hit)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const K: [u8; 32] = [7u8; 32];

    #[test]
    fn a_sealed_token_opens_with_the_key_and_only_the_key() {
        let s = seal_with(&K, "eyJ.mc-token");
        assert!(s.starts_with(PREFIX));
        assert!(!s.contains("mc-token"));
        assert_eq!(open_with(&K, &s), "eyJ.mc-token");
        assert_eq!(open_with(&[8u8; 32], &s), "", "a different key opens nothing");
        assert_ne!(seal_with(&K, "eyJ.mc-token"), s, "a fresh nonce every time");
    }

    #[test]
    fn plaintext_passes_through_and_garbage_opens_as_blank() {
        assert_eq!(open_with(&K, "old-plain"), "old-plain");
        assert_eq!(open_with(&K, "sgk1:!!!"), "");
        assert_eq!(open_with(&K, "sgk1:AAAA"), "");
        assert_eq!(seal_with(&K, ""), "");
    }

    /// The exact bytes SourGameKey.java must open - the Java tests carry this same vector.
    #[test]
    fn the_cross_language_vector_opens() {
        let vector = "sgk1:AAECAwQFBgcICQoLbO6CFXMk6HtEBN7l6Hwa7VVlYRE1Cz0nIw==";
        assert_eq!(open_with(&K, vector), "token-123");
    }

    #[test]
    fn the_key_is_stored_wrapped_and_read_back() {
        let dir = std::env::temp_dir().join(format!("sour-gamekey-{}", std::process::id()));
        let path = dir.join("game-key");
        let wrap = |s: &str| format!("W:{s}");
        let unwrap = |s: &str| s.strip_prefix("W:").unwrap_or("").to_string();
        let first = load_or_make(&path, wrap, unwrap).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().starts_with("W:"));
        assert_eq!(load_or_make(&path, wrap, unwrap).unwrap(), first);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn scrub_blanks_plain_tokens_and_keeps_sealed_ones() {
        let raw = r#"{"active":"u1","accounts":[{"name":"A","uuid":"u1","token":"plain"},{"name":"B","uuid":"u2","token":"sgk1:xyz"}]}"#;
        let out = scrub_text(raw).unwrap();
        assert!(!out.contains("plain"));
        assert!(out.contains("sgk1:xyz"));
        assert!(out.contains(r#""name":"A""#));
        assert_eq!(scrub_text(r#"{"uuid":"u","token":""}"#), None);
        assert_eq!(scrub_text(r#"{"uuid":"u","token":"sgk1:a"}"#), None);
    }
}
