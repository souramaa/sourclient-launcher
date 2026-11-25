//! Token encryption at rest off Windows - what DPAPI does in `dpapi.rs`, for Linux.
//!
//! AES-256-GCM over the UTF-8 token, under one random 32-byte key per user. The key lives in the desktop's
//! own secret store (the freedesktop Secret Service: GNOME Keyring, KWallet, KeePassXC) when there is one,
//! which is the same "only this user, only while signed in" guarantee DPAPI gives. A desktop without one
//! (a bare window manager, a container) gets a key file instead - `<home>/.sourclient/token.key`, mode 0600 -
//! which keeps tokens out of a copied or synced state.json but, like Chrome's fallback, not from this user.
//!
//! The source is part of the marker, so a keyring that is locked or missing on one launch can never make
//! a token sealed under the other key look like garbage that decrypts: it simply reveals as "" (a normal
//! re-sign-in), the same fail-safe rule DPAPI follows.
//!
//! `sclk:1:k:` + base64(nonce 12 || ciphertext+tag)  - key in the Secret Service
//! `sclk:1:f:` + base64(nonce 12 || ciphertext+tag)  - key in the key file

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use std::path::PathBuf;
use std::sync::OnceLock;

pub const PREFIX: &str = "sclk:1:";
const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;
const SERVICE: &str = "SourClient";
const ACCOUNT: &str = "token-key";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Source {
    Keyring,
    File,
}

impl Source {
    fn tag(self) -> &'static str {
        match self {
            Source::Keyring => "k:",
            Source::File => "f:",
        }
    }
}

/// The key for a source, looked up once per run. None = that source cannot hold one here.
fn key(source: Source) -> Option<[u8; 32]> {
    static KEYRING: OnceLock<Option<[u8; 32]>> = OnceLock::new();
    static FILE: OnceLock<Option<[u8; 32]>> = OnceLock::new();
    match source {
        Source::Keyring => *KEYRING.get_or_init(keyring_key),
        Source::File => *FILE.get_or_init(|| file_key(&key_file())),
    }
}

fn fresh_key() -> Option<[u8; 32]> {
    let mut k = [0u8; 32];
    getrandom::getrandom(&mut k).ok()?;
    Some(k)
}

fn decode_key(text: &str) -> Option<[u8; 32]> {
    B64.decode(text.trim()).ok()?.try_into().ok()
}

/// Read the key from the Secret Service, making one on first use. Any error (no daemon, locked and the
/// unlock refused, no D-Bus session) = None, and the caller falls back to the key file.
fn keyring_key() -> Option<[u8; 32]> {
    if std::env::var_os("SOUR_TOKENLOCK_NO_KEYRING").is_some() {
        return None; // tests, and a way out for a keyring that prompts on every launch
    }
    // macOS: the .app is only ad-hoc signed, and the Keychain ties an item to the exact build that
    // made it, so every new build - and the first use of all - asked the player to type their Mac password "to use
    // confidential information". Until the app carries a Developer ID signature the Mac keeps the key in the 0600
    // key file, like a Linux desktop without a secret store. Tokens sealed under the Keychain key reveal as "" (one
    // re-sign-in), and the Keychain is never touched, so nothing prompts.
    if cfg!(target_os = "macos") {
        return None;
    }
    let entry = keyring::Entry::new(SERVICE, ACCOUNT).ok()?;
    match entry.get_password() {
        Ok(text) => decode_key(&text),
        Err(keyring::Error::NoEntry) => {
            let k = fresh_key()?;
            entry.set_password(&B64.encode(k)).ok()?;
            // Read it back: a store that accepts a write and forgets it must not seal tokens nobody can open.
            (entry.get_password().ok().as_deref().and_then(decode_key) == Some(k)).then_some(k)
        }
        Err(_) => None,
    }
}

fn key_file() -> PathBuf {
    crate::install::home().join(".sourclient").join("token.key")
}

/// The key file, created 0600 on first use (create_new, so two launchers racing cannot each write one).
fn file_key(path: &std::path::Path) -> Option<[u8; 32]> {
    if let Ok(text) = std::fs::read_to_string(path) {
        return decode_key(&text);
    }
    let k = fresh_key()?;
    std::fs::create_dir_all(path.parent()?).ok()?;
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    match std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path) {
        Ok(mut f) => {
            f.write_all(B64.encode(k).as_bytes()).ok()?;
            Some(k)
        }
        // Lost the race: the other writer's key is the one.
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => decode_key(&std::fs::read_to_string(path).ok()?),
        Err(_) => None,
    }
}

fn seal_with(key: &[u8; 32], plain: &[u8]) -> Option<Vec<u8>> {
    let mut nonce = [0u8; 12];
    getrandom::getrandom(&mut nonce).ok()?;
    let cipher = Aes256Gcm::new_from_slice(key).ok()?;
    let mut out = nonce.to_vec();
    out.extend(cipher.encrypt(Nonce::from_slice(&nonce), plain).ok()?);
    Some(out)
}

fn open_with(key: &[u8; 32], blob: &[u8]) -> Option<Vec<u8>> {
    if blob.len() < 12 + 16 {
        return None;
    }
    let cipher = Aes256Gcm::new_from_slice(key).ok()?;
    cipher.decrypt(Nonce::from_slice(&blob[..12]), &blob[12..]).ok()
}

/// The marked, sealed form; None when neither source has a key (the caller then keeps the plaintext, as
/// DPAPI's fail-open rule does).
pub fn seal(plain: &str) -> Option<String> {
    for source in [Source::Keyring, Source::File] {
        if let Some(k) = key(source) {
            if let Some(blob) = seal_with(&k, plain.as_bytes()) {
                return Some(format!("{PREFIX}{}{}", source.tag(), B64.encode(blob)));
            }
        }
    }
    None
}

/// The token from a marked value; "" for anything that does not open (wrong key, locked keyring, damage).
pub fn open(marked: &str) -> String {
    let Some(rest) = marked.strip_prefix(PREFIX) else { return String::new() };
    let (source, body) = if let Some(b) = rest.strip_prefix("k:") {
        (Source::Keyring, b)
    } else if let Some(b) = rest.strip_prefix("f:") {
        (Source::File, b)
    } else {
        return String::new();
    };
    let Some(k) = key(source) else { return String::new() };
    let Ok(blob) = B64.decode(body) else { return String::new() };
    open_with(&k, &blob).and_then(|p| String::from_utf8(p).ok()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seal_and_open_round_trip_and_refuse_damage() {
        let k = fresh_key().unwrap();
        let blob = seal_with(&k, "M.C5_BAY.ünïcödé".as_bytes()).unwrap();
        assert_eq!(open_with(&k, &blob).unwrap(), "M.C5_BAY.ünïcödé".as_bytes());
        let mut bad = blob.clone();
        *bad.last_mut().unwrap() ^= 1;
        assert!(open_with(&k, &bad).is_none(), "a flipped bit must not open");
        assert!(open_with(&fresh_key().unwrap(), &blob).is_none(), "another key must not open");
        assert!(open_with(&k, &blob[..10]).is_none());
    }

    #[test]
    fn the_key_file_is_private_and_stable() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("sc-tokenlock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join(".sourclient").join("token.key");
        let a = file_key(&path).unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(file_key(&path).unwrap(), a, "the second read is the same key");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn markers_that_do_not_open_are_blank() {
        assert_eq!(open("sclk:1:x:AAAA"), "");
        assert_eq!(open("sclk:1:f:not-base64!!"), "");
        assert_eq!(open("plain"), "");
    }
}
