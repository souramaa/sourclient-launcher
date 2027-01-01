use super::*;
use std::cell::RefCell;
use std::collections::HashMap;

/// A throwaway RSA-3072 pair minted with the JDK (KeyPairGenerator + SHA256withRSA), so the CNG check is
/// proved against signatures from an independent implementation. The private half was never kept.
const TEST_KEY: &str = "MIIBojANBgkqhkiG9w0BAQEFAAOCAY8AMIIBigKCAYEA7S+ZGjSkV8T9QAITKChhgqYr8oBIAZFCnYWv1BnuK1KGuK2XxDkwzL0VWiFthvw1A9eS6QWumls0JDUsA0+cTn5SOlckoDdU68CKuEfhIeHktTPgoIiCwQl8GZAXT3Nd71h/6bTbRgSxqhhVXspqTwXFVHrKzJ6yadrV440IRhrsINzVeB2EuDANe/Q2poXQ9xZx1SpyXkfEyTV1TTEGZNmn10xrpRewS9qNPyuaquzqnC79EQdXFm8Va1fyfpDzT+WhjS6ZNQCr1vFcIAQQ3/oqLhLrWg7nxk/hNSKQvyl0QFaTTKMmfRv6IaTsrM2PYNg8hUWCpa3bCyfwZIYnEeIXMZp919nKjhppFLNT0YfMpJK70/6Nj2RyROy+qIj2TUBLM8jP838gkgNaDpTMY2DP9ZePzR1HCJfz5340PWmUZmzfPx11rGPbmyKDQlqoi17rHNPF/ebmCimPIUCpFjcWuotO+vKs28+uNGEpKHBJzXNZVa28Ovutkz4ZL1C7AgMBAAE=";
/// Over signed_payload("9.9.9", "https://example.invalid/SourClient-9.9.9.exe", "a"*64, forward, 100).
const TEST_SIG: &str = "sohLa9GU8vdD45Rw8II/TYVyUrTki95PT1EuMIB155YarvbIvxxqYRt8hs6nuz6eV4uG+WdVjBcZtiI8ALAbYAAkhr60qYczk7jE4Qw0xhqJyIUoRo9acc6z1Gd5bDtbLBQ5N4nHE6HHrgGs60hPjMWSjlsebcTEXBdWwusPQLbGnMiaNeVThhA0i9VgyvGvArXslbrUZ6pNkYqC1Ifr+nmZgrh6AuaKWi11UoQBQv3FiPrXGva337SAtzDYbgq4+CsXtopp4EqNkdEPlF24uGPE9LaigV5WU1Tx9qJ71YT0dtc1pVp5LIi+WcthUA5iYsPMkRuvPWQMFYpiQFVHlT4n8OyaW4qyrsBSH98qS9rzYDWIHfYp/ZLJQFSeR6NNAJ27uM6mm6kWU5cQxUKT5aLRWujcZPi1MpDn/Z7PzoLYd2LCa858Iy3VRJqQchqddBPYZCuEYzq4xPiWhbdlDWL6JevGYpRd0tN/CAneq2mSIEBnyO1pKmABuqFfJi/V";
/// Over signed_delta_payload("9.9.9", "https://example.invalid/delta.json", "b"*64).
const TEST_DELTA_SIG: &str = "WTEfXyzZapVAIi4denJH3G1pRh7pZ/AvIHp9k7XkS+zS3/tKgM6VRv2onxtWofY7e6SgljIZ3QRgdHFsb9yWKi/PvHSEI2dsrONS8pTj2eXCt3cBiHwhTfcxY3OISvn/N+ddLjk5PQFFS5H+YmGRTV+1D2X/yevrwEHTPEltbTzFoSuBC6FUTQmctylc0zjX/2WdxJ6/YuR2k/BonNhkhj7Ik5WIFmjXibudNTO+gXYHvF2mY3h/GQLMVwKal9OiE9I2LAtDu8OQVH7TZTCgV+Ym8oF7eMlIAsv6axzeuHyoiNtyasPrT5D7KikpOL4ZKnn/BccOq5CqcgnBhKH8C0mqCMooROkL+jexdZ0zxQY5K5yqhVdws7gt7FOztYnZ5zW+nFuIQOM5haYS95TIqeSbnma1gO7n1G5gnnVwJmMZaKDEkbK8uMllbx1bnplx9GW059Qn5WCL0JPrDYlrSDGVbOJZcg53wkMgJwT0ygjw7E+xccqrABXhLBr/fAZe";

#[derive(Default)]
struct FakeNet {
    files: HashMap<String, Result<Vec<u8>, Option<u32>>>,
    calls: RefCell<Vec<String>>,
    /// Ranges on: `download_resume` continues from what the file holds, and a url here has its line cut after
    /// that many bytes (once), the way a dropped connection leaves a partial file.
    ranges: bool,
    cuts: RefCell<HashMap<String, usize>>,
    /// Where each ranged request started, as "url@offset".
    resumed_from: RefCell<Vec<String>>,
}

impl FakeNet {
    fn ok(mut self, url: &str, body: &[u8]) -> Self {
        self.files.insert(url.into(), Ok(body.to_vec()));
        self
    }
    fn status(mut self, url: &str, s: u32) -> Self {
        self.files.insert(url.into(), Err(Some(s)));
        self
    }
    fn drop_line(mut self, url: &str) -> Self {
        self.files.insert(url.into(), Err(None));
        self
    }
    fn ranged(mut self) -> Self {
        self.ranges = true;
        self
    }
    fn cut_after(self, url: &str, bytes: usize) -> Self {
        self.cuts.borrow_mut().insert(url.into(), bytes);
        self
    }
    fn answer(&self, url: &str) -> Result<Vec<u8>, Fetch> {
        self.calls.borrow_mut().push(url.into());
        match self.files.get(url) {
            Some(Ok(b)) => Ok(b.clone()),
            Some(Err(Some(s))) => Err(Fetch::Status(*s, format!("Download failed for {url} with HTTP {s}"))),
            Some(Err(None)) => Err(Fetch::Network(format!("connection reset ({url})"))),
            None => Err(Fetch::Status(404, format!("Download failed for {url} with HTTP 404"))),
        }
    }
    fn count(&self, url: &str) -> usize {
        self.calls.borrow().iter().filter(|c| *c == url).count()
    }
}

impl Net for FakeNet {
    fn text(&self, url: &str) -> Result<String, Fetch> {
        self.answer(url).map(|b| String::from_utf8_lossy(&b).into_owned())
    }
    fn download(&self, url: &str, target: &Path) -> Result<(), Fetch> {
        let b = self.answer(url)?;
        fs::write(target, b).map_err(|e| Fetch::Network(e.to_string()))
    }
    fn download_resume(&self, url: &str, part: &Path, expected: Option<u64>) -> Result<(), Fetch> {
        if !self.ranges {
            let _ = fs::remove_file(part);
            return self.download(url, part);
        }
        let have = fs::metadata(part).map(|m| m.len() as usize).unwrap_or(0);
        if expected == Some(have as u64) {
            return Ok(());
        }
        self.resumed_from.borrow_mut().push(format!("{url}@{have}"));
        let body = self.answer(url)?;
        let from = have.min(body.len());
        let mut out = fs::read(part).unwrap_or_default();
        out.truncate(from);
        if let Some(n) = self.cuts.borrow_mut().remove(url) {
            out.extend_from_slice(&body[from..n.max(from).min(body.len())]);
            fs::write(part, out).unwrap();
            return Err(Fetch::Network(format!("connection reset ({url})")));
        }
        out.extend_from_slice(&body[from..]);
        fs::write(part, out).map_err(|e| Fetch::Network(e.to_string()))
    }
}

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sour-update-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

const MANIFEST_URL: &str = "https://updates.invalid/launcher.json";
const INSTALLER_URL: &str = "https://updates.invalid/SourClient-1.2.0.exe";
const DELTA_URL: &str = "https://updates.invalid/delta-1.2.0.json";
const BLOBS: &str = "https://updates.invalid/blobs/";

fn manifest(extra: Value, installer: &[u8]) -> String {
    let mut m = json!({ "version": "1.2.0", "url": INSTALLER_URL, "sha256": sha256_hex(installer), "notes": "n" });
    for (k, v) in extra.as_object().unwrap() {
        m[k] = v.clone();
    }
    m.to_string()
}

fn ask(dir: &Path, install: Option<PathBuf>) -> Ask {
    Ask { manifest_url: MANIFEST_URL.into(), current: "1.1.0".into(), bucket: 5, cache_dir: dir.join("updates"), install_dir: install }
}

fn run(a: &Ask, net: &FakeNet) -> Answer {
    check(a, net, "", &mut || 42, &mut |_| {})
}

/* --------------------------------------------------------------- signature */

#[test]
fn a_jdk_signature_verifies_on_cng_and_anything_else_is_refused() {
    let sha = "a".repeat(64);
    let url = "https://example.invalid/SourClient-9.9.9.exe";
    let good = signed_payload("9.9.9", url, &sha, false, 100);
    assert_eq!(verify(TEST_KEY, &good, TEST_SIG), Ok(()));
    // Padded and upper-case inputs canonicalise to the same text.
    assert_eq!(verify(TEST_KEY, &signed_payload(" 9.9.9 ", url, &sha.to_uppercase(), false, 100), TEST_SIG), Ok(()));
    // Base64 without its padding is still read.
    assert_eq!(verify(TEST_KEY, &good, TEST_SIG.trim_end_matches('=')), Ok(()));
    let mismatch = Err("update manifest signature does not match; refusing this installer".to_string());
    assert_eq!(verify(TEST_KEY, &signed_payload("9.9.9", url, &sha, true, 100), TEST_SIG), mismatch);
    assert_eq!(verify(TEST_KEY, &signed_payload("9.9.9", url, &sha, false, 99), TEST_SIG), mismatch);
    assert_eq!(verify(TEST_KEY, &good, TEST_DELTA_SIG), mismatch);
    assert_eq!(verify(TEST_KEY, &good, "AAAA"), mismatch, "a short signature is a no, not an error");
    assert_eq!(verify(TEST_KEY, &good, " "), Err("update manifest is not signed; refusing to download an unverifiable installer".into()));
    assert_eq!(verify(TEST_KEY, &good, "**"), Err("update manifest signature is not valid base64".into()));
    // No key compiled in = not enforcing.
    assert_eq!(verify("", &good, ""), Ok(()));
    let delta = signed_delta_payload("9.9.9", "https://example.invalid/delta.json", &"b".repeat(64));
    assert_eq!(verify(TEST_KEY, &delta, TEST_DELTA_SIG), Ok(()));
}

#[test]
fn the_production_key_imports() {
    // A real key that reads as a key: the answer is "does not match", never "could not be checked".
    let r = verify(PUBLIC_KEY_B64, b"x", TEST_SIG);
    assert_eq!(r, Err("update manifest signature does not match; refusing this installer".into()));
}

#[test]
fn a_manifest_is_refused_as_java_refuses_it() {
    let refuse = |body: &str| parse_manifest(body, "").unwrap_err();
    assert_eq!(refuse("[1]"), "update manifest was not a JSON object");
    assert_eq!(refuse("<html>"), "update manifest was not a JSON object");
    assert_eq!(refuse(r#"{"url":"https://x"}"#), "update manifest is missing version or url");
    assert_eq!(refuse(r#"{"version":"1","url":"https://x"}"#), "update manifest has no sha256; refusing to download an unverifiable installer");
    assert_eq!(refuse(r#"{"version":"1","url":"http://x","sha256":"ab"}"#), "update url must be https");
    // Enforced: an unsigned manifest never reaches a download.
    assert_eq!(
        parse_manifest(r#"{"version":"1","url":"https://x","sha256":"ab"}"#, TEST_KEY).unwrap_err(),
        "update manifest is not signed; refusing to download an unverifiable installer"
    );
    let signed = json!({ "version": "9.9.9", "url": "https://example.invalid/SourClient-9.9.9.exe", "sha256": "a".repeat(64),
        "signature": TEST_SIG, "delta": "https://example.invalid/delta.json", "deltaSha256": "b".repeat(64), "deltaSignature": TEST_DELTA_SIG });
    let info = parse_manifest(&signed.to_string(), TEST_KEY).unwrap();
    assert_eq!((info.rollout, info.rollback, info.mandatory), (100, false, false));
    assert_eq!(info.delta, Some(("https://example.invalid/delta.json".into(), "b".repeat(64))));
    // A delta pointer with a wrong signature is dropped; the manifest stands.
    let mut bad = signed.clone();
    bad["deltaSignature"] = json!(TEST_SIG);
    assert_eq!(parse_manifest(&bad.to_string(), TEST_KEY).unwrap().delta, None);
    let mut http = signed.clone();
    http["delta"] = json!("http://example.invalid/delta.json");
    assert_eq!(parse_manifest(&http.to_string(), "").unwrap().delta, None);
}

#[test]
fn rollout_and_versions_read_as_java_reads_them() {
    for (raw, want) in [
        (json!(null), 100),
        (json!(25), 25),
        (json!(25.5), 26),
        (json!(-3), 0),
        (json!(250), 100),
        (json!("40"), 40),
        (json!(" 7 "), 7),
        (json!("abc"), 100),
        (json!(true), 100),
        (json!("NaN"), 0),
    ] {
        assert_eq!(rollout_of(&raw), want, "{raw}");
    }
    use std::cmp::Ordering::*;
    for (a, b, want) in [
        ("1.2", "1.2.1", Less),
        ("1.2.0", "1.2", Equal),
        ("1.0.10", "1.0.9", Greater),
        ("1.2.0-beta", "1.2.0", Equal),
        ("1.1.13", "1.1.13", Equal),
        ("2", "10", Less),
        ("x.1", "0.1", Equal),
        ("99999999999.0", "0.0", Equal),
    ] {
        assert_eq!(compare_versions(a, b), want, "{a} vs {b}");
    }
    assert_eq!(safe_file_name("1.2/../0", "https://x/a.MSI"), "SourClient-1.2_.._0.msi");
    assert_eq!(safe_file_name("1.2.0", "https://x/a.exe?y"), "SourClient-1.2.0.exe");
    assert_eq!(safe_file_name("1.3.0", "https://x/SourClient-1.3.0.dmg"), "SourClient-1.3.0.dmg");
    for (p, ok) in [("a/b.jar", true), ("/a", false), ("a\\b", false), ("C:x", false), ("a//b", false), ("a/./b", false), ("a/../b", false), (" ", false)] {
        assert_eq!(safe_relative(p), ok, "{p}");
    }
}

/* --------------------------------------------------------------- the check */

#[test]
fn up_to_date_and_outside_the_wave_fetch_nothing_but_the_manifest() {
    let dir = temp("uptodate");
    let net = FakeNet::default().ok(MANIFEST_URL, manifest(json!({ "version": "1.1.0" }), b"x").as_bytes());
    let a = run(&ask(&dir, None), &net);
    assert_eq!((a.state, a.message.as_str()), ("UP_TO_DATE", "SourClient 1.1.0 is the latest version."));
    let net = FakeNet::default().ok(MANIFEST_URL, manifest(json!({ "version": "1.0.9" }), b"x").as_bytes());
    assert_eq!(run(&ask(&dir, None), &net).state, "UP_TO_DATE", "never offered a downgrade");

    // Bucket 5 is outside a 5% wave; no bucket yet = drawn (42) and handed back to be saved.
    let net = FakeNet::default().ok(MANIFEST_URL, manifest(json!({ "rollout": 5 }), b"x").as_bytes());
    let a = run(&ask(&dir, None), &net);
    assert_eq!(a.message, "SourClient 1.2.0 is rolling out gradually; this install is not in the current wave yet.");
    assert_eq!(a.drawn_bucket, None);
    let mut fresh = ask(&dir, None);
    fresh.bucket = -1;
    let a = run(&fresh, &net);
    assert_eq!((a.state, a.drawn_bucket), ("UP_TO_DATE", Some(42)));
    assert_eq!(net.count(INSTALLER_URL), 0);

    // A rollback to this same version is nothing to do; the bucket is never drawn for one.
    let net = FakeNet::default().ok(MANIFEST_URL, manifest(json!({ "version": "1.1.0", "rollback": true, "rollout": 0 }), b"x").as_bytes());
    let a = run(&fresh, &net);
    assert_eq!((a.state, a.message.as_str(), a.drawn_bucket), ("UP_TO_DATE", "SourClient 1.1.0 is the version you should be on.", None));
}

#[test]
fn the_full_installer_is_downloaded_verified_and_old_ones_pruned() {
    let dir = temp("full");
    let cache = dir.join("updates");
    fs::create_dir_all(cache.join("delta-1.0.0")).unwrap();
    fs::create_dir_all(cache.join("keep-me")).unwrap();
    fs::write(cache.join("SourClient-1.0.0.exe"), b"old").unwrap();
    let net = FakeNet::default().ok(MANIFEST_URL, manifest(json!({}), b"installer").as_bytes()).ok(INSTALLER_URL, b"installer");
    let a = run(&ask(&dir, None), &net);
    assert_eq!((a.state, a.message.as_str()), ("READY", "SourClient 1.2.0 is ready to install."));
    assert_eq!(a.installer, Some(cache.join("SourClient-1.2.0.exe")));
    assert_eq!(fs::read(cache.join("SourClient-1.2.0.exe")).unwrap(), b"installer");
    let mut left: Vec<String> = fs::read_dir(&cache).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    left.sort();
    assert_eq!(left, ["SourClient-1.2.0.exe", "keep-me"]);

    // The next start checks again: the verified file already in the cache is kept, never fetched twice.
    let net = FakeNet::default().ok(MANIFEST_URL, manifest(json!({}), b"installer").as_bytes());
    let a = run(&ask(&dir, None), &net);
    assert_eq!((a.state, a.installer.clone()), ("READY", Some(cache.join("SourClient-1.2.0.exe"))));
    assert_eq!(net.count(INSTALLER_URL), 0);
    // A cached file that no longer matches the signed hash is NOT trusted: fetched again.
    fs::write(cache.join("SourClient-1.2.0.exe"), b"corrupt").unwrap();
    let net = FakeNet::default().ok(MANIFEST_URL, manifest(json!({}), b"installer").as_bytes()).ok(INSTALLER_URL, b"installer");
    assert_eq!(run(&ask(&dir, None), &net).state, "READY");
    assert_eq!(net.count(INSTALLER_URL), 1);
    assert_eq!(fs::read(cache.join("SourClient-1.2.0.exe")).unwrap(), b"installer");
    fs::remove_file(cache.join("SourClient-1.2.0.exe")).unwrap();

    // Wrong bytes: discarded, FAILED, nothing offered.
    let net = FakeNet::default().ok(MANIFEST_URL, manifest(json!({}), b"installer").as_bytes()).ok(INSTALLER_URL, b"tampered");
    let a = run(&ask(&dir, None), &net);
    assert_eq!((a.state, a.message.as_str(), a.installer), ("FAILED", "Update download failed its checksum and was discarded.", None));
    assert!(!cache.join("SourClient-1.2.0.exe").exists());

    // The line drops: FAILED with the reason, no partial file left.
    let net = FakeNet::default().ok(MANIFEST_URL, manifest(json!({}), b"installer").as_bytes()).drop_line(INSTALLER_URL);
    let a = run(&ask(&dir, None), &net);
    assert_eq!(a.state, "FAILED");
    assert!(a.message.starts_with("Could not check for updates: connection reset"), "{}", a.message);
    assert!(!cache.join("SourClient-1.2.0.exe.part").exists());

    // The manifest itself unreachable.
    assert_eq!(run(&ask(&dir, None), &FakeNet::default().drop_line(MANIFEST_URL)).state, "FAILED");

    // A rollback says so.
    let net = FakeNet::default().ok(MANIFEST_URL, manifest(json!({ "version": "1.0.5", "rollback": true }), b"old").as_bytes()).ok(INSTALLER_URL, b"old");
    let a = run(&ask(&dir, None), &net);
    assert_eq!(a.message, "SourClient is rolling back to 1.0.5 \u{2014} this replaces 1.1.0, which had a problem.");
}

/// A dropped download used to restart from zero. The full installer's partial file now survives a
/// dropped line, and the next check asks only for the rest - still a FAILED check in between, never a fallback.
#[test]
fn a_dropped_installer_download_continues_on_the_next_check() {
    let dir = temp("resume-full");
    let cache = dir.join("updates");
    let body = b"installer-bytes-0123456789";
    let m = manifest(json!({}), body);
    let net = FakeNet::default().ranged().ok(MANIFEST_URL, m.as_bytes()).ok(INSTALLER_URL, body).cut_after(INSTALLER_URL, 10);
    let a = run(&ask(&dir, None), &net);
    assert_eq!(a.state, "FAILED");
    assert_eq!(fs::read(cache.join("SourClient-1.2.0.exe.part")).unwrap(), &body[..10], "the 10 bytes that arrived are kept");

    let net = FakeNet::default().ranged().ok(MANIFEST_URL, m.as_bytes()).ok(INSTALLER_URL, body);
    let a = run(&ask(&dir, None), &net);
    assert_eq!(a.state, "READY");
    assert_eq!(fs::read(cache.join("SourClient-1.2.0.exe")).unwrap(), body);
    assert_eq!(*net.resumed_from.borrow(), [format!("{INSTALLER_URL}@10")], "only the rest was asked for");

    // Kept bytes that were not this installer: one fresh download from byte 0, then READY.
    fs::remove_file(cache.join("SourClient-1.2.0.exe")).unwrap();
    fs::write(cache.join("SourClient-1.2.0.exe.part"), b"WRONGBYTES").unwrap();
    let net = FakeNet::default().ranged().ok(MANIFEST_URL, m.as_bytes()).ok(INSTALLER_URL, body);
    let a = run(&ask(&dir, None), &net);
    assert_eq!(a.state, "READY");
    assert_eq!(*net.resumed_from.borrow(), [format!("{INSTALLER_URL}@10"), format!("{INSTALLER_URL}@0")]);
    assert_eq!(fs::read(cache.join("SourClient-1.2.0.exe")).unwrap(), body);
}

/// The same for one big file of the changed-files route: its `.dl` is continued, not refetched.
#[test]
fn a_dropped_delta_file_continues_on_the_next_check() {
    let dir = temp("resume-delta");
    let (install, index, blobs) = delta_fixture(&dir);
    let jar_blob = blobs[2].0.clone();
    let net = delta_net(&index, &blobs).ranged().cut_after(&jar_blob, 4);
    let a = run(&ask(&dir, Some(install.clone())), &net);
    assert_eq!(a.state, "FAILED");
    assert_eq!(net.count(INSTALLER_URL), 0, "a dropped line must not fall back to the full installer");
    let staged = dir.join("updates/delta-1.2.0/PFiles64/SourClient");
    assert_eq!(fs::read(staged.join("app/launcher.jar.dl")).unwrap(), b"jar-");

    let net = delta_net(&index, &blobs).ranged();
    let a = run(&ask(&dir, Some(install.clone())), &net);
    assert_eq!(a.state, "READY");
    assert_eq!(fs::read(staged.join("app/launcher.jar")).unwrap(), b"jar-NEW!");
    assert!(net.resumed_from.borrow().contains(&format!("{jar_blob}@4")), "{:?}", net.resumed_from.borrow());
    assert_eq!(net.count(INSTALLER_URL), 0);
}

/// An install folder of three files, and the index of a release that changed one of them.
fn delta_fixture(dir: &Path) -> (PathBuf, String, Vec<(String, Vec<u8>)>) {
    let install = dir.join("install");
    fs::create_dir_all(install.join("app")).unwrap();
    fs::create_dir_all(install.join("runtime/bin")).unwrap();
    fs::write(install.join("SourClient.exe"), b"exe-same").unwrap();
    fs::write(install.join("runtime/bin/java.dll"), b"jvm-same").unwrap();
    fs::write(install.join("app/launcher.jar"), b"jar-OLD").unwrap();
    let files = [
        ("SourClient.exe", b"exe-same".to_vec()),
        ("runtime/bin/java.dll", b"jvm-same".to_vec()),
        ("app/launcher.jar", b"jar-NEW!".to_vec()),
    ];
    let msi = b"admin-msi".to_vec();
    let index = json!({
        "format": 1, "version": "1.2.0", "blobBase": BLOBS, "root": "PFiles64/SourClient", "fullSize": 1000,
        "msi": { "sha256": sha256_hex(&msi), "size": msi.len() },
        "files": files.iter().map(|(p, b)| json!({ "path": p, "sha256": sha256_hex(b), "size": b.len() })).collect::<Vec<_>>(),
    })
    .to_string();
    let mut blobs: Vec<(String, Vec<u8>)> = files.iter().map(|(_, b)| (format!("{BLOBS}{}", sha256_hex(b)), b.clone())).collect();
    blobs.push((format!("{BLOBS}{}", sha256_hex(&msi)), msi));
    (install, index, blobs)
}

fn delta_net(index: &str, blobs: &[(String, Vec<u8>)]) -> FakeNet {
    let m = manifest(json!({ "delta": DELTA_URL, "deltaSha256": sha256_hex(index.as_bytes()) }), b"installer");
    let mut net = FakeNet::default().ok(MANIFEST_URL, m.as_bytes()).ok(DELTA_URL, index.as_bytes()).ok(INSTALLER_URL, b"installer");
    for (u, b) in blobs {
        net = net.ok(u, b);
    }
    net
}

#[test]
fn the_delta_downloads_only_what_changed_and_resumes_after_a_drop() {
    let dir = temp("delta");
    let (install, index, blobs) = delta_fixture(&dir);
    let jar_blob = blobs[2].0.clone();
    let msi_blob = blobs[3].0.clone();

    // The changed jar's blob drops: FAILED (never the full installer); the reused files stay staged.
    let net = delta_net(&index, &blobs).drop_line(&jar_blob);
    let a = run(&ask(&dir, Some(install.clone())), &net);
    assert_eq!(a.state, "FAILED");
    assert_eq!(net.count(INSTALLER_URL), 0, "a dropped line must not fall back to 270 MB");
    let staged = dir.join("updates/delta-1.2.0/PFiles64/SourClient");
    assert_eq!(fs::read(staged.join("runtime/bin/java.dll")).unwrap(), b"jvm-same");
    assert!(!staged.join("app/launcher.jar.dl").exists());

    // Next try: only the jar and the MSI are fetched; the unchanged files come off the disk.
    let net = delta_net(&index, &blobs);
    let a = run(&ask(&dir, Some(install.clone())), &net);
    assert_eq!(a.state, "READY");
    let msi = dir.join("updates/delta-1.2.0/SourClient-1.2.0.msi");
    assert_eq!(a.installer, Some(msi.clone()));
    assert_eq!(fs::read(&msi).unwrap(), b"admin-msi");
    assert_eq!(fs::read(staged.join("app/launcher.jar")).unwrap(), b"jar-NEW!");
    assert_eq!((net.count(&jar_blob), net.count(&msi_blob), net.count(&blobs[0].0), net.count(INSTALLER_URL)), (1, 1, 0, 0));

    // Everything already staged: nothing fetched but the two JSONs.
    let net = delta_net(&index, &blobs);
    assert_eq!(run(&ask(&dir, Some(install.clone())), &net).state, "READY");
    assert_eq!(net.calls.borrow().len(), 2);
}

#[test]
fn a_missing_file_comes_back_only_from_this_versions_own_list() {
    let dir = temp("missing");
    let (_, index, blobs) = delta_fixture(&dir);
    let get = |rel: &str, version: &str, net: &FakeNet| {
        let to = dir.join("restored").join(version).join("launcher.jar");
        fetch_missing(rel, &to, version, MANIFEST_URL, net, "").map(|()| fs::read(&to).unwrap())
    };
    let net = delta_net(&index, &blobs);
    assert_eq!(get("app/launcher.jar", "1.2.0", &net).unwrap(), b"jar-NEW!");
    assert_eq!(net.count(INSTALLER_URL), 0);
    assert!(get("app/launcher.jar", "1.1.0", &net).is_err(), "another version's file is never used");
    assert!(get("app/other.jar", "1.2.0", &net).is_err());
    let forged = delta_net(&index, &blobs).ok(&blobs[2].0, b"jar-BAD!");
    fs::remove_dir_all(dir.join("restored")).unwrap();
    assert!(get("app/launcher.jar", "1.2.0", &forged).is_err(), "a wrong file is refused");
    assert!(!dir.join("restored/1.2.0/launcher.jar").exists());
}

/// Opt-in: SOUR_LIVE_RESTORE=1 fetches both core jars from the published release, as this version would.
#[cfg(windows)]
#[test]
fn live_restore_of_both_core_jars() {
    if std::env::var("SOUR_LIVE_RESTORE").ok().as_deref() != Some("1") {
        return;
    }
    let dir = temp("live-restore");
    let net = crate::http::Client::new().unwrap();
    for rel in ["bundled-mods/sour-forge-1.8.9/core/SourClient-1.8.9.jar", "bundled-mods/sour-fabric-1.21.11/core/SourClient-1.21.11.jar"] {
        let to = dir.join(Path::new(rel).file_name().unwrap());
        fetch_missing(rel, &to, crate::meinfo::VERSION, default_manifest(), &net, PUBLIC_KEY_B64).unwrap();
        assert!(fs::read(&to).unwrap().starts_with(b"PK"), "{rel}");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn an_unusable_delta_lands_on_the_full_installer() {
    let dir = temp("unusable");
    let (install, index, blobs) = delta_fixture(&dir);
    let stage_dir = dir.join("updates/delta-1.2.0");

    // The release never published a blob (4xx).
    let net = delta_net(&index, &blobs).status(&blobs[2].0, 404);
    let a = run(&ask(&dir, Some(install.clone())), &net);
    assert_eq!((a.state, net.count(INSTALLER_URL)), ("READY", 1));
    assert_eq!(a.installer, Some(dir.join("updates/SourClient-1.2.0.exe")));
    assert!(!stage_dir.exists(), "an unusable stage is removed");

    // A 5xx on a blob is the server having a bad minute: FAILED, not a 270 MB fallback.
    let net = delta_net(&index, &blobs).status(&blobs[2].0, 503);
    assert_eq!(run(&ask(&dir, Some(install.clone())), &net).state, "FAILED");

    // The index does not match its signed checksum. (Each case starts with no cached installer: a verified one
    // from the case before would be reused, and these cases are about reaching the full download.)
    let _ = fs::remove_file(dir.join("updates/SourClient-1.2.0.exe"));
    let net = delta_net(&index, &blobs).ok(DELTA_URL, b"{\"format\":1}");
    let a = run(&ask(&dir, Some(install.clone())), &net);
    assert_eq!((a.state, net.count(INSTALLER_URL)), ("READY", 1));

    // Not a packaged install: no delta attempted at all.
    let net = delta_net(&index, &blobs);
    assert_eq!(run(&ask(&dir, None), &net).state, "READY");
    assert_eq!(net.count(DELTA_URL), 0);

    // Too much differs (fullSize 10 against ~25 bytes to fetch).
    let _ = fs::remove_file(dir.join("updates/SourClient-1.2.0.exe"));
    let small = index.replace("\"fullSize\":1000", "\"fullSize\":10");
    let net = delta_net(&small, &blobs);
    assert_eq!(run(&ask(&dir, Some(install.clone())), &net).state, "READY");
    assert_eq!(net.count(INSTALLER_URL), 1);
}

#[test]
fn a_long_data_folder_is_refused_before_anything_is_fetched() {
    let dir = temp("long");
    let (install, index, blobs) = delta_fixture(&dir);
    let deep = dir.join("x".repeat(120)).join("y".repeat(100));
    let ix = parse_index(&index, "1.2.0").unwrap();
    let net = delta_net(&index, &blobs);
    let r = stage(&ix, &install, &deep, &net, &mut |_| {});
    assert_eq!(r, Err(StageError::Unusable("the data folder path is too long to stage an update in".into())));
    assert!(net.calls.borrow().is_empty());
}

#[test]
fn an_index_is_read_as_java_reads_it() {
    let dir = temp("index");
    let (_, index, _) = delta_fixture(&dir);
    let ix = parse_index(&index, "1.2.0").unwrap();
    assert_eq!((ix.root.as_str(), ix.files.len(), ix.full_size), ("PFiles64/SourClient", 3, 1000));
    let u = |s: &str| StageError::Unusable(s.into());
    assert_eq!(parse_index(&index, "1.3.0"), Err(u("update index is for 1.2.0, not 1.3.0")));
    assert_eq!(parse_index(&index.replace("\"format\":1", "\"format\":2"), "1.2.0"), Err(u("update index is a format this launcher does not read")));
    assert_eq!(parse_index(&index.replace(BLOBS, "https://no-slash"), "1.2.0"), Err(u("update index has no https blob location")));
    assert_eq!(parse_index(&index.replace("app/launcher.jar", "../evil.jar"), "1.2.0"), Err(u("update index has an unsafe path")));
    assert_eq!(parse_index(&index.replace("PFiles64/SourClient", "C:/x"), "1.2.0"), Err(u("update index has an unsafe root")));
    assert_eq!(parse_index("nope", "1.2.0"), Err(u("update index is not JSON")));
}

#[test]
fn the_ask_answers_in_the_shape_java_reads() {
    let a = Answer { state: "READY", message: "m".into(), info: None, installer: Some(PathBuf::from("C:\\x.msi")), drawn_bucket: Some(3) };
    assert_eq!(a.to_json(), json!({ "state": "READY", "message": "m", "info": null, "installer": "C:\\x.msi", "drawnBucket": 3 }));
    assert!(handle_ask(&json!({ "current": "1" }), &mut |_| {}).is_err());
}

/// The real, signed release manifest against the production key, over WinHTTP: one read-only GET.
/// `SOUR_UPDATE_LIVE=1 cargo test live_manifest -- --ignored`
#[test]
#[ignore]
fn live_manifest_verifies_with_the_production_key() {
    if std::env::var("SOUR_UPDATE_LIVE").ok().as_deref() != Some("1") {
        return;
    }
    let client = crate::http::Client::new().unwrap();
    let body = client.get_text("https://updates.sourclient.com/launcher/latest.json").unwrap();
    let info = parse_manifest(&body, PUBLIC_KEY_B64).unwrap();
    eprintln!("live manifest: {} rollout {} delta {}", info.version, info.rollout, info.delta.is_some());
    let mut tampered: Value = serde_json::from_str(&body).unwrap();
    tampered["version"] = json!("99.0.0");
    assert!(parse_manifest(&tampered.to_string(), PUBLIC_KEY_B64).is_err());
}

/// The real check end to end, staging the live release's delta against an app image on disk - downloads and
/// verifies only, never runs an installer. `SOUR_UPDATE_STAGE_LIVE=<app dir>;<current>;<cache dir>`.
#[test]
#[ignore]
fn live_delta_stages_against_an_app_image() {
    let Ok(spec) = std::env::var("SOUR_UPDATE_STAGE_LIVE") else {
        return;
    };
    let parts: Vec<&str> = spec.split(';').collect();
    let a = Ask {
        manifest_url: "https://updates.sourclient.com/launcher/latest.json".into(),
        current: parts[1].into(),
        bucket: 0,
        cache_dir: PathBuf::from(parts[2]),
        install_dir: Some(PathBuf::from(parts[0])),
    };
    let client = crate::http::Client::new().unwrap();
    let started = std::time::Instant::now();
    let answer = check(&a, &client, PUBLIC_KEY_B64, &mut || 0, &mut |l| eprintln!("{l}"));
    eprintln!("{} in {:?}: {} -> {:?}", answer.state, started.elapsed(), answer.message, answer.installer);
    assert_eq!(answer.state, "READY");
}

/// The real full-installer route from "version 0" into a scratch cache: downloads and verifies only, never runs
/// anything. Kill the process mid-download and run it again: the second run must log "continuing ... from N
/// bytes" and still end READY (the hash is checked over the joined file). `SOUR_UPDATE_FULL_LIVE=<cache dir>`.
#[test]
#[ignore]
fn live_full_installer_resumes_across_runs() {
    let Ok(cache) = std::env::var("SOUR_UPDATE_FULL_LIVE") else {
        return;
    };
    let a = Ask { manifest_url: "https://updates.sourclient.com/launcher/latest.json".into(), current: "0".into(), bucket: 0, cache_dir: PathBuf::from(cache), install_dir: None };
    fs::create_dir_all(&a.cache_dir).unwrap();
    let client = crate::http::Client::new().unwrap();
    let started = std::time::Instant::now();
    let answer = check(&a, &client, PUBLIC_KEY_B64, &mut || 0, &mut |l| eprintln!("{l}"));
    eprintln!("{} in {:?}: {} -> {:?}", answer.state, started.elapsed(), answer.message, answer.installer);
    assert_eq!(answer.state, "READY");
}

/// The delta route alone against a real app image (no full-installer fallback, so an unusable route costs
/// nothing). `SOUR_UPDATE_DELTA_LIVE=<app dir>;<cache dir>`.
#[test]
#[ignore]
fn live_delta_only() {
    let Ok(spec) = std::env::var("SOUR_UPDATE_DELTA_LIVE") else {
        return;
    };
    let parts: Vec<&str> = spec.split(';').collect();
    let client = crate::http::Client::new().unwrap();
    let info = parse_manifest(&client.get_text("https://updates.sourclient.com/launcher/latest.json").unwrap(), PUBLIC_KEY_B64).unwrap();
    let a = Ask { manifest_url: String::new(), current: "0".into(), bucket: 0, cache_dir: PathBuf::from(parts[1]), install_dir: Some(PathBuf::from(parts[0])) };
    fs::create_dir_all(&a.cache_dir).unwrap();
    let started = std::time::Instant::now();
    let r = stage_delta(&info, &a, &client, &mut |l| eprintln!("{l}"));
    eprintln!("delta {} in {:?}: {r:?}", info.version, started.elapsed());
}

/// The installer that brought the running version must not stay in <data>\updates forever.
#[test]
fn prune_installed_drops_this_and_older_keeps_newer_and_foreign() {
    let d = temp("prune-installed");
    for f in ["SourClient-1.1.16.msi", "SourClient-1.1.15.exe", "SourClient-1.1.17.msi", "SourClient-1.1.16.msi.part", "notes.txt"] {
        fs::write(d.join(f), b"x").unwrap();
    }
    for dir in ["delta-1.1.16", "delta-1.1.18", "other"] {
        fs::create_dir_all(d.join(dir).join("image")).unwrap();
    }
    assert_eq!(prune_installed(&d, "1.1.16"), 4);
    let mut left: Vec<String> = fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    left.sort();
    assert_eq!(left, ["SourClient-1.1.17.msi", "delta-1.1.18", "notes.txt", "other"]);
    assert_eq!(prune_installed(&d.join("missing"), "1.1.16"), 0);
    let _ = fs::remove_dir_all(&d);
}

/// The page hears about a newer version BEFORE the download, and only then.
#[test]
fn found_is_told_before_the_download_and_never_when_there_is_nothing_to_take() {
    let dir = temp("found");
    let net = FakeNet::default().ok(MANIFEST_URL, manifest(json!({}), b"installer").as_bytes()).ok(INSTALLER_URL, b"installer");
    let mut seen: Vec<(String, usize)> = Vec::new();
    let a = check_found(&ask(&dir, None), &net, "", &mut || 42, &mut |_| {}, &mut |info| seen.push((info.version.clone(), net.count(INSTALLER_URL))));
    assert_eq!(a.state, "READY");
    assert_eq!(seen, [("1.2.0".to_string(), 0)], "told once, with nothing downloaded yet");

    for extra in [json!({ "version": "1.1.0" }), json!({ "rollout": 5 })] {
        let net = FakeNet::default().ok(MANIFEST_URL, manifest(extra, b"x").as_bytes());
        let mut told = 0;
        let a = check_found(&ask(&dir, None), &net, "", &mut || 42, &mut |_| {}, &mut |_| told += 1);
        assert_eq!((a.state, told), ("UP_TO_DATE", 0));
    }
}

/// The address every new state.json is written with is the Windows one, on every system.
#[test]
fn each_system_reads_its_own_manifest_whatever_the_new_state_file_says() {
    let fresh: Value = serde_json::from_str(include_str!("../default-state.json")).unwrap();
    let written = &fresh["settings"]["launcherUpdateManifestUrl"];
    assert!(written.is_string());
    assert_eq!(manifest_url(written), DEFAULT_MANIFEST);
    assert_eq!(manifest_url(&Value::Null), DEFAULT_MANIFEST);
    assert_eq!(manifest_url(&json!(" ")), "", "blank = off");
    assert_eq!(manifest_url(&json!("https://example.com/launcher/latest.json")), "https://example.com/launcher/latest.json");
}
