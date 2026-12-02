#![allow(dead_code)]

//! Token encryption at rest. The format MUST stay stable: a blob an earlier launcher version wrote has to
//! decrypt here, or every user is signed out on update.
//!
//! Format: `dpapi:1:` + standard base64 (with padding) of the CryptProtectData blob over the UTF-8
//! token. No description string, no entropy, no flags. Fails OPEN:
//! `protect` returns the input on any failure (never lose a token to a hardening step), `reveal`
//! returns "" for a marked value it cannot decrypt (a blank token means a normal re-sign-in, never
//! ciphertext treated as a token), and passes unmarked values (old plaintext) straight through.

pub const MARKER: &str = "dpapi:1:";

use base64::Engine;
const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

#[cfg(windows)]
pub fn protect(plaintext: &str) -> String {
    if plaintext.is_empty() || plaintext.starts_with(MARKER) {
        return plaintext.to_string();
    }
    match crypt(true, plaintext.as_bytes()) {
        Some(blob) => format!("{MARKER}{}", B64.encode(blob)),
        None => plaintext.to_string(),
    }
}

/// Off Windows the lock is `tokenlock` (AES-GCM, key in the Secret Service or a 0600 key file). Same rules:
/// never double-wrapped, fails open to the plaintext.
#[cfg(not(windows))]
pub fn protect(plaintext: &str) -> String {
    if plaintext.is_empty() || plaintext.starts_with(MARKER) || plaintext.starts_with(crate::tokenlock::PREFIX) {
        return plaintext.to_string();
    }
    crate::tokenlock::seal(plaintext).unwrap_or_else(|| plaintext.to_string())
}

/// Did `protect` really lock it? (DPAPI on Windows, tokenlock elsewhere.) `protect` hands back the input when it
/// cannot, so a caller that writes to disk checks this instead of storing a plaintext token.
pub fn is_sealed(stored: &str) -> bool {
    #[cfg(not(windows))]
    if stored.starts_with(crate::tokenlock::PREFIX) {
        return true;
    }
    stored.starts_with(MARKER)
}

pub fn reveal(stored: &str) -> String {
    #[cfg(not(windows))]
    if stored.starts_with(crate::tokenlock::PREFIX) {
        return crate::tokenlock::open(stored);
    }
    let Some(body) = stored.strip_prefix(MARKER) else {
        return stored.to_string();
    };
    let Ok(cipher) = B64.decode(body) else { return String::new() };
    // A DPAPI blob off Windows (a state.json copied from a Windows PC): crypt is None, so "" - a re-sign-in.
    crypt(false, &cipher).and_then(|plain| String::from_utf8(plain).ok()).unwrap_or_default()
}

#[cfg(windows)]
fn crypt(encrypt: bool, input: &[u8]) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB,
    };
    let in_blob = CRYPT_INTEGER_BLOB { cbData: input.len() as u32, pbData: input.as_ptr() as *mut u8 };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();
    unsafe {
        let result = if encrypt {
            CryptProtectData(&in_blob, None, None, None, None, 0, &mut out_blob)
        } else {
            CryptUnprotectData(&in_blob, None, None, None, None, 0, &mut out_blob)
        };
        if result.is_err() || out_blob.pbData.is_null() {
            return None;
        }
        let out = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out_blob.pbData as *mut core::ffi::c_void)));
        Some(out)
    }
}

#[cfg(not(windows))]
fn crypt(_encrypt: bool, _input: &[u8]) -> Option<Vec<u8>> {
    None
}

#[cfg(all(test, not(windows)))]
mod linux_tests {
    use super::*;

    #[test]
    fn round_trip_through_the_key_file() {
        // No Secret Service in a test run: the key file under a scratch home.
        let home = std::env::temp_dir().join(format!("sc-dpapi-home-{}", std::process::id()));
        std::env::set_var("SOUR_HELPER_HOME", &home);
        std::env::set_var("SOUR_TOKENLOCK_NO_KEYRING", "1");
        let token = "M.C5_BAY.0.U.-fake-refresh-token-ünïcödé";
        let stored = protect(token);
        assert!(stored.starts_with("sclk:1:f:"), "{stored}");
        assert_eq!(reveal(&stored), token);
        assert_eq!(protect(&stored), stored, "never double-wrapped");
        assert_eq!(reveal("eyJplain"), "eyJplain", "old plaintext passes through");
        assert_eq!(reveal("dpapi:1:AAAA"), "", "a Windows blob is a re-sign-in here");
        assert_eq!(protect(""), "");
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_passthrough() {
        let token = "M.C5_BAY.0.U.-fake-refresh-token-ünïcödé";
        let stored = protect(token);
        assert!(stored.starts_with(MARKER));
        assert_eq!(reveal(&stored), token);
        assert_eq!(protect(&stored), stored, "never double-wrapped");
        assert_eq!(reveal("eyJplain"), "eyJplain", "old plaintext passes through");
        assert_eq!(reveal("dpapi:1:not-base64!!"), "", "undecryptable = blank, never ciphertext");
        assert_eq!(protect(""), "");
    }

    /// Blobs from an existing install decrypt here. Runs only when pointed at a COPY of a real state.json:
    ///   $env:SOUR_TEST_STATE_COPY = 'C:\scratch\home\.sourclient\state.json'; cargo test dpapi -- --nocapture
    /// Prints only lengths and the first 8 hex of a SHA-256 - never a token.
    #[test]
    fn java_blobs_from_a_state_copy_decrypt() {
        let Ok(path) = std::env::var("SOUR_TEST_STATE_COPY") else { return };
        let text = std::fs::read_to_string(&path).expect("state copy");
        let state: serde_json::Value = serde_json::from_str(&text).unwrap();
        let mut seen = 0;
        for account in state["accounts"].as_array().cloned().unwrap_or_default() {
            for field in ["accessToken", "refreshToken"] {
                let stored = account[field].as_str().unwrap_or("");
                if !stored.starts_with(MARKER) {
                    continue;
                }
                let plain = reveal(stored);
                assert!(!plain.is_empty(), "a Java blob failed to decrypt in Rust");
                assert_eq!(reveal(&protect(&plain)), plain);
                println!("{field}: {} chars, sha256 {}", plain.len(), short_sha(&plain));
                seen += 1;
            }
        }
        assert!(seen > 0, "the copy had no protected tokens to test");
    }

    /// Writes a blob to `SOUR_TEST_DPAPI_OUT=<file>` so another implementation can check it decrypts.
    #[test]
    fn write_a_blob_for_java() {
        let Ok(out) = std::env::var("SOUR_TEST_DPAPI_OUT") else { return };
        std::fs::write(out, protect("sour-rust-to-java-ünï")).unwrap();
    }

    fn short_sha(text: &str) -> String {
        use sha2::Digest;
        let digest = sha2::Sha256::digest(text.as_bytes());
        digest.iter().take(4).map(|b| format!("{b:02x}")).collect()
    }
}
