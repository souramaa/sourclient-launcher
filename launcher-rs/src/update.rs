//! The launcher's self-update check.
//!
//! `shell_facts` decides whether a check runs at all (the auto-update setting, no manifest URL, a dev or
//! checkout launcher) and gathers its inputs; a rollout bucket is drawn when the install has none and saved to
//! the settings; apply.rs hands over to the installer. This file does the rest, in order: read the manifest,
//! check its signature, compare versions, apply the staged rollout, stage the changed-files-only route (the
//! delta) or download the full installer, verify, prune the cache.
//!
//! **The answer is final once a byte has been fetched.** A dropped connection is a FAILED check, never a
//! decline that fetches again and never a fall back to the full installer: that would hand a
//! 270 MB download to exactly the person on a bad line the delta exists for. Staged files are kept, so the
//! next check carries on from them. The only decline (`Err`) is a malformed ask, before anything is fetched.
//!
//! The signature is RSA-3072 / SHA256withRSA over the canonical text `signed_payload` builds, checked on Windows' own CNG
//! (CryptImportPublicKeyInfoEx2 + BCryptVerifySignature): no new crate, same choice as http.rs.

use serde_json::{json, Value};
use sha2::{Digest as _, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// The release-signing public key: an X.509 SubjectPublicKeyInfo, base64.
pub const PUBLIC_KEY_B64: &str = "MIIBojANBgkqhkiG9w0BAQEFAAOCAY8AMIIBigKCAYEAotYbrT8fhUifwNf0TwvW5PU4304g6DaiHSCFkSasVY3ZI3cKTzUglr6waBNeSgym6fIiTiHmau7t5oUxXsZJQJqL/rD4rj5hH0SSSHmyJnmc9zGGzYul882mDKcwkm3jtc3PLHlf1w7UfVMZ+jeFzBW4eVGkUb86flIUFXdd5C1fAAorGwAiJV3DlDYn6LhoqBgpfqI9ZIszbg95iwJozdABtQY54SGPN8c91/cWDedDSo9D1L+7wRXCAvfzmGnpoe6gNi06jMbQVnE+ZimxnrrFAXLZoVtAqqTiFMXK/D629XeeQsRMagRqxgq+cd9XzG6nWEBLpdjLV6Vm6al115z1Ipy6SBE2ZyZhO+pywxOzgMbhNmzf2WgqbOxi16V95Kp3GYD+6Y0GzPpsipfGyiLhZJB/aTf3mi84vtX/fCmcmxOpjUw/D24bt9G0XGu0zh3d0dAeV83krO8jHPw/nLjACrrcipwqwrPZ2NKczmQ40LW0qqf8BgNYBxqKeeHDAgMBAAE=";

/// Where a check reads the latest release: one signed manifest per platform, same key and same signed fields.
#[cfg(windows)]
const DEFAULT_MANIFEST: &str = "https://updates.sourclient.com/launcher/latest.json";
// A Mac leg of its own (tools/write-mac-manifest.mjs): a dmg. 404 there = no update offered.
#[cfg(target_os = "macos")]
const DEFAULT_MANIFEST: &str = "https://updates.sourclient.com/launcher/macos/latest.json";
#[cfg(not(any(windows, target_os = "macos")))]
const DEFAULT_MANIFEST: &str = "https://updates.sourclient.com/launcher/linux/latest.json";

/// The delta index format this launcher reads.
const FORMAT: i64 = 1;
/// The longest staged path: Windows Installer refuses a longer source path (error 1320).
const MAX_STAGED_PATH: usize = 240;
/// The delta is used only while it fetches at most this share of the full installer's size.
const WORTH_IT: f64 = 0.7;
/// The cache folder prefix of a staged delta (`delta-<version>`).
const DELTA_DIR_PREFIX: &str = "delta-";

/// What a signed manifest offers.
#[derive(Debug, Clone, PartialEq)]
pub struct Info {
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub notes: String,
    pub mandatory: bool,
    pub rollback: bool,
    pub rollout: i64,
    /// The delta pointer: (url, sha256).
    pub delta: Option<(String, String)>,
}

impl Info {
    fn to_json(&self) -> Value {
        json!({
            "version": self.version, "url": self.url, "sha256": self.sha256, "notes": self.notes,
            "mandatory": self.mandatory, "rollback": self.rollback, "rollout": self.rollout,
            "deltaUrl": self.delta.as_ref().map(|d| d.0.clone()), "deltaSha256": self.delta.as_ref().map(|d| d.1.clone()),
        })
    }
}

/// What a fetch can fail with: the server's own answer (a status) or the network.
#[derive(Debug)]
pub enum Fetch {
    Status(u32, String),
    Network(String),
}

impl Fetch {
    fn message(self) -> String {
        match self {
            Fetch::Status(_, m) | Fetch::Network(m) => m,
        }
    }
}

/// The network, so a test can be the server.
pub trait Net {
    fn text(&self, url: &str) -> Result<String, Fetch>;
    /// GET `url` into `target` (replacing it), with the HTTP client's retries.
    fn download(&self, url: &str, target: &Path) -> Result<(), Fetch>;
    /// GET `url` into `part`, CONTINUING whatever `part` already holds (HTTP Range), retrying a dropped line, and
    /// keeping the bytes on failure. `expected` = the final size when known. The caller checks the hash.
    /// The default (test fakes) has no ranges: it starts the file over.
    fn download_resume(&self, url: &str, part: &Path, _expected: Option<u64>) -> Result<(), Fetch> {
        let _ = fs::remove_file(part);
        self.download(url, part)
    }
}

impl Net for crate::http::Client {
    fn text(&self, url: &str) -> Result<String, Fetch> {
        self.get_text(url).map_err(Fetch::Network)
    }
    fn download(&self, url: &str, target: &Path) -> Result<(), Fetch> {
        self.download_status_to(url, target).map_err(|(m, status)| match status {
            Some(s) => Fetch::Status(s, m),
            None => Fetch::Network(m),
        })
    }
    fn download_resume(&self, url: &str, part: &Path, expected: Option<u64>) -> Result<(), Fetch> {
        self.download_resume_to(url, part, expected).map_err(|(m, status)| match status {
            Some(s) => Fetch::Status(s, m),
            None => Fetch::Network(m),
        })
    }
}

/// The check's inputs (from `shell_facts`).
pub struct Ask {
    pub manifest_url: String,
    pub current: String,
    /// The stored bucket; outside 0..=99 means none yet.
    pub bucket: i64,
    pub cache_dir: PathBuf,
    /// The installed app folder (`SourClient.exe`'s), or None when this is not a packaged install.
    pub install_dir: Option<PathBuf>,
}

/// The check's result, plus a freshly drawn bucket to save.
#[derive(Debug, PartialEq)]
pub struct Answer {
    pub state: &'static str,
    pub message: String,
    pub info: Option<Info>,
    pub installer: Option<PathBuf>,
    pub drawn_bucket: Option<i64>,
}

impl Answer {
    fn of(state: &'static str, message: String, info: Option<Info>, installer: Option<PathBuf>) -> Answer {
        Answer { state, message, info, installer, drawn_bucket: None }
    }
    pub fn to_json(&self) -> Value {
        json!({
            "state": self.state,
            "message": self.message,
            "info": self.info.as_ref().map(Info::to_json),
            "installer": self.installer.as_ref().map(|p| p.to_string_lossy().into_owned()),
            "drawnBucket": self.drawn_bucket,
        })
    }
}

/// The installer the last page check staged.
/// The verified installer and its SHA-256 at the moment it was verified. apply() hashes it again right before
/// it starts anything, so a file swapped in between (by another program running as this user) is refused rather
/// than handed to an admin prompt.
static READY_INSTALLER: std::sync::Mutex<Option<(PathBuf, String)>> = std::sync::Mutex::new(None);
/// A page check is running. A second one (the 90 s poll, a focus, a manual "Check for updates") while the first is
/// still downloading would delete the first one's `.part` and start the same download again. The running check
/// pushes its own answer, so a skipped one loses nothing.
static CHECKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Where to look. Absent = the shipped default; present-but-blank = off; any of OUR addresses = this system's own.
/// The last one matters: default-state.json writes the Windows address into every new state.json, so on a Mac or Linux
/// the saved value named the Windows installer, validly signed - and Linux would have put that .exe in the AppImage's
/// place.
fn manifest_url(saved: &Value) -> String {
    let url = match saved {
        Value::Null => return DEFAULT_MANIFEST.to_string(),
        v => v.as_str().unwrap_or("").trim(),
    };
    let ours = url.strip_prefix("https://updates.sourclient.com/launcher/");
    if matches!(ours, Some("latest.json" | "macos/latest.json" | "linux/latest.json")) { DEFAULT_MANIFEST } else { url }.to_string()
}

/// Whether to check at all, and the check's inputs. A dev build
/// is any exe not named `SourClient.exe` (cargo's `sourclient-launcher.exe`); a checkout is an exe with
/// `launcher-rs/Cargo.toml` and `.git` beside it (the repo-root launcher). Neither has an install for the updater to replace.
pub fn shell_facts(app: &tauri::AppHandle) -> Value {
    use tauri::Manager;
    let settings = app.state::<crate::state::StateHub>().get(&["settings"]).unwrap_or(Value::Null);
    let current = crate::meinfo::VERSION;
    let url = manifest_url(&settings["launcherUpdateManifestUrl"]);
    let exe = std::env::current_exe().ok();
    #[cfg(windows)]
    let packaged = exe.as_ref().filter(|e| e.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("SourClient.exe")));
    // Linux: the AppImage file itself is what an update replaces (its runtime sets $APPIMAGE); the exe inside
    // lives in a read-only mount. No AppImage = a dev or distro-packaged run, which has nothing to replace.
    #[cfg(not(any(windows, target_os = "macos")))]
    let packaged = apply::appimage();
    // macOS: the .app itself (macapp.rs). A cargo build is not in one.
    #[cfg(target_os = "macos")]
    let packaged = macapp::running();
    #[cfg(not(windows))]
    let packaged = packaged.as_ref();
    let checkout = exe.as_ref().and_then(|e| e.parent()).is_some_and(|d| d.join("launcher-rs").join("Cargo.toml").is_file() && d.join(".git").exists());
    let skip = if !settings["autoUpdateLauncher"].as_bool().unwrap_or(true) {
        Some("Auto-update is switched off.")
    } else if url.is_empty() {
        Some("No update source is configured for this launcher.")
    } else if packaged.is_none() || checkout {
        Some("Running from a dev checkout - the updater has nothing to replace.")
    } else {
        #[cfg(target_os = "macos")]
        let blocked = packaged.and_then(|b| macapp::blocked(b));
        #[cfg(not(target_os = "macos"))]
        let blocked = None;
        blocked
    };
    if let Some(message) = skip {
        return json!({ "current": current, "run": false, "message": message });
    }
    let data = settings["dataDirectory"].as_str().unwrap_or("");
    json!({
        "current": current,
        "run": true,
        "manifestUrl": url,
        "bucket": settings["updateBucket"].as_i64().unwrap_or(-1),
        "cacheDir": std::path::Path::new(data).join("updates").display().to_string(),
        // The changed-files route rebuilds an MSI image; an AppImage is one file, so it always takes the full one.
        "installDir": if cfg!(windows) { packaged.and_then(|e| e.parent()).map(|d| d.display().to_string()).unwrap_or_default() } else { String::new() },
    })
}

/// The update banner's two page actions (`shell.updateState` / `shell.applyUpdate`). The gates and the
/// check's inputs come from `shell_facts` (the auto-update
/// setting, the manifest URL, its own version, the dev-checkout rule, the bucket, the install folder).
pub async fn page(app: &tauri::AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    if std::env::var("SOUR_RUST_UPDATE").as_deref() != Ok("1") {
        return None;
    }
    let facts = shell_facts(app);
    Some(Ok(match action {
        "shell.updateState" => {
            use std::sync::atomic::Ordering;
            if CHECKING.swap(true, Ordering::SeqCst) {
                return Some(Ok(json!({ "ok": true, "busy": true }).to_string()));
            }
            let app = app.clone();
            let spawned = std::thread::Builder::new()
                .name("sour-update-check".into())
                .spawn(move || {
                    page_check(&app, &facts);
                    CHECKING.store(false, Ordering::SeqCst);
                });
            if spawned.is_err() {
                CHECKING.store(false, Ordering::SeqCst);
            }
            json!({ "ok": true }).to_string()
        }
        _ => {
            let Some((installer, sha)) = READY_INSTALLER.lock().unwrap().clone() else {
                return Some(Ok(json!({ "ok": false, "error": "There is no downloaded update to apply." }).to_string()));
            };
            let ask = json!({ "installer": installer.display().to_string(), "sha256": sha, "current": facts["current"] });
            let started = apply::handle_ask(&ask).map(|a| a["started"].as_bool() == Some(true)).unwrap_or(false);
            if !started {
                return Some(Ok(json!({ "ok": false, "error": "The installer could not be started." }).to_string()));
            }
            // Pressed Play with an update waiting: the relaunched launcher presses Play itself.
            if request["thenPlay"].as_bool() == Some(true) {
                let marker = crate::install::home().join(".sourclient").join("play-after-update");
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
                let _ = fs::write(marker, now.to_string());
            }
            json!({ "ok": true, "quitting": true }).to_string()
        }
    }))
}

/// The page check: check, keep a READY installer, push `{type: shell.update, ready, version?, notes?}`.
fn page_check(app: &tauri::AppHandle, facts: &Value) {
    use tauri::Manager;
    // The installer that brought THIS version in is still in <data>\updates (~214 MB):
    // prune_old_downloads only runs when the NEXT update downloads. Done here whether or not the check runs, so a
    // launcher with auto-update off still drops it.
    let settings = app.state::<crate::state::StateHub>().get(&["settings"]).unwrap_or(Value::Null);
    if let Some(data) = settings["dataDirectory"].as_str().filter(|d| !d.is_empty()) {
        let removed = prune_installed(&std::path::Path::new(data).join("updates"), crate::meinfo::VERSION);
        if removed > 0 {
            crate::slog!("[update] removed {removed} download(s) for this version or older");
        }
    }
    // Tell the page the moment the manifest names a newer version, before the download (~30 MB changed files, up to
    // ~270 MB installer / ~200 MB AppImage): the pill and "Check for updates" used to say nothing until it finished.
    let mut found = |info: &Info| {
        let push = json!({ "type": "shell.update", "ready": false, "downloading": true, "version": info.version, "notes": info.notes });
        app.state::<crate::PushQueue>().push(app, push);
    };
    let answer = if facts["run"].as_bool() == Some(true) {
        handle_ask_found(facts, &mut |_| {}, &mut found).unwrap_or_else(|e| json!({ "state": "FAILED", "message": e }))
    } else {
        json!({ "state": "DISABLED", "message": facts["message"] })
    };
    if let Some(bucket) = answer["drawnBucket"].as_i64() {
        // A freshly drawn bucket is saved, so this install keeps it.
        if let Err(e) = tauri::async_runtime::block_on(crate::actions::set(app, &["settings", "updateBucket"], json!(bucket))) {
            crate::slog!("[update] could not save the rollout bucket: {e}");
        }
    }
    let installer = answer["installer"].as_str().filter(|i| !i.is_empty()).map(PathBuf::from);
    let ready = answer["state"].as_str() == Some("READY") && installer.is_some();
    // Hashed here, straight after the check verified it: the hash apply() must see again.
    *READY_INSTALLER.lock().unwrap() = if ready {
        installer.and_then(|i| sha256_file(&i).ok().map(|h| (i, h)))
    } else {
        None
    };
    let mut body = serde_json::Map::new();
    body.insert("type".into(), json!("shell.update"));
    body.insert("ready".into(), json!(ready));
    if ready {
        body.insert("version".into(), json!(text(&answer["info"]["version"])));
        body.insert("notes".into(), json!(text(&answer["info"]["notes"])));
    }
    crate::slog!("[update] page check: {} ({})", text(&answer["state"]), text(&answer["message"]));
    app.state::<crate::PushQueue>().push(app, Value::Object(body));
}

pub fn handle_ask(ask: &Value, log: &mut dyn FnMut(String)) -> Result<Value, String> {
    handle_ask_found(ask, log, &mut |_| {})
}

/// `handle_ask`, plus `found`, called once the manifest names a newer version this install will take, before any download.
pub fn handle_ask_found(ask: &Value, log: &mut dyn FnMut(String), found: &mut dyn FnMut(&Info)) -> Result<Value, String> {
    let s = |k: &str| ask[k].as_str().unwrap_or("").trim().to_string();
    let parsed = Ask {
        manifest_url: s("manifestUrl"),
        current: s("current"),
        bucket: ask["bucket"].as_i64().unwrap_or(-1),
        cache_dir: PathBuf::from(s("cacheDir")),
        install_dir: Some(s("installDir")).filter(|d| !d.is_empty()).map(PathBuf::from),
    };
    if parsed.manifest_url.is_empty() || parsed.current.is_empty() || parsed.cache_dir.as_os_str().is_empty() {
        return Err("update.check needs manifestUrl, current and cacheDir".into());
    }
    let client = crate::http::Client::new().map_err(|e| format!("no HTTP client: {e}"))?;
    let answer = check_found(&parsed, &client, PUBLIC_KEY_B64, &mut draw_bucket, log, found);
    Ok(answer.to_json())
}

/// The check, from reading the manifest on.
pub fn check(ask: &Ask, net: &dyn Net, key: &str, draw: &mut dyn FnMut() -> i64, log: &mut dyn FnMut(String)) -> Answer {
    check_found(ask, net, key, draw, log, &mut |_| {})
}

/// `check`, plus `found` (see `handle_ask_found`).
pub fn check_found(ask: &Ask, net: &dyn Net, key: &str, draw: &mut dyn FnMut() -> i64, log: &mut dyn FnMut(String), found: &mut dyn FnMut(&Info)) -> Answer {
    match check_inner(ask, net, key, draw, log, found) {
        Ok(a) => a,
        Err(message) => Answer::of("FAILED", format!("Could not check for updates: {message}"), None, None),
    }
}

fn check_inner(ask: &Ask, net: &dyn Net, key: &str, draw: &mut dyn FnMut() -> i64, log: &mut dyn FnMut(String), found: &mut dyn FnMut(&Info)) -> Result<Answer, String> {
    let body = net.text(&ask.manifest_url).map_err(Fetch::message)?;
    let info = parse_manifest(&body, key)?;
    let current = &ask.current;
    let comparison = compare_versions(&info.version, current);
    let mut drawn = None;
    if info.rollback {
        if comparison.is_eq() {
            return Ok(Answer::of("UP_TO_DATE", format!("SourClient {current} is the version you should be on."), Some(info), None));
        }
    } else {
        if comparison.is_le() {
            return Ok(Answer::of("UP_TO_DATE", format!("SourClient {current} is the latest version."), Some(info), None));
        }
        let bucket = if (0..=99).contains(&ask.bucket) {
            ask.bucket
        } else {
            let b = draw();
            drawn = Some(b);
            b
        };
        if bucket >= info.rollout {
            let message = format!(
                "SourClient {} is rolling out gradually; this install is not in the current wave yet.",
                info.version
            );
            return Ok(Answer { drawn_bucket: drawn, ..Answer::of("UP_TO_DATE", message, Some(info), None) });
        }
    }
    let with_bucket = |a: Answer| Answer { drawn_bucket: drawn, ..a };
    found(&info);
    fs::create_dir_all(&ask.cache_dir).map_err(|e| format!("{}: {e}", ask.cache_dir.display()))?;
    if let Some(msi) = stage_delta(&info, ask, net, log)? {
        prune_old_downloads(&ask.cache_dir, &msi);
        let message = format!("SourClient {} is ready to install.", info.version);
        return Ok(with_bucket(Answer::of("READY", message, Some(info), Some(msi))));
    }
    let target = ask.cache_dir.join(safe_file_name(&info.version, &info.url));
    // An earlier check already downloaded and verified this exact installer (the update was offered and not
    // installed yet): hash it again and keep it rather than fetch it again. Every launcher start checks, so
    // without this a player who leaves the banner for a week downloads the full installer (~200 MB AppImage,
    // which has no changed-files route) on every start.
    if sha256_file(&target).is_ok_and(|h| h.eq_ignore_ascii_case(&info.sha256)) {
        log(format!("[update] {} already downloaded and verified - reusing it", target.display()));
    } else {
        // The `.part` is KEPT across a failed check (a drop used to restart the installer from byte 0, which
        // burns a capped data plan): the next check asks only for the rest. A network drop is still a FAILED check.
        let part = sibling(&target, ".part");
        let resumed = fs::metadata(&part).map(|m| m.len() > 0).unwrap_or(false);
        if resumed {
            log(format!("[update] continuing {} from {} bytes", part.display(), fs::metadata(&part).map(|m| m.len()).unwrap_or(0)));
        }
        net.download_resume(&info.url, &part, None).map_err(Fetch::message)?;
        // A resumed file is only as good as the bytes it continued. One wrong hash after a resume = those old
        // bytes were not this installer (a republished file under the same name): start over once, from 0.
        if resumed && !sha256_file(&part).is_ok_and(|h| h.eq_ignore_ascii_case(&info.sha256)) {
            log("[update] the continued download did not verify - downloading it again from the start".into());
            let _ = fs::remove_file(&part);
            net.download_resume(&info.url, &part, None).map_err(Fetch::message)?;
        }
        fs::rename(&part, &target).map_err(|e| format!("{}: {e}", target.display()))?;
    }
    let actual = sha256_file(&target).map_err(|e| format!("{}: {e}", target.display()))?;
    if !actual.eq_ignore_ascii_case(&info.sha256) {
        let _ = fs::remove_file(&target);
        return Ok(with_bucket(Answer::of("FAILED", "Update download failed its checksum and was discarded.".into(), Some(info), None)));
    }
    prune_old_downloads(&ask.cache_dir, &target);
    let message = if info.rollback {
        format!("SourClient is rolling back to {} \u{2014} this replaces {current}, which had a problem.", info.version)
    } else {
        format!("SourClient {} is ready to install.", info.version)
    };
    Ok(with_bucket(Answer::of("READY", message, Some(info), Some(target))))
}

/// A parsed JSON value as trimmed text (a non-string as its JSON); null/missing = "".
fn text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.trim().to_string(),
        other => other.to_string().trim().to_string(),
    }
}

/// Parse the manifest - its whole trust decision.
pub fn parse_manifest(body: &str, key: &str) -> Result<Info, String> {
    let map: Value = serde_json::from_str(body).map_err(|_| "update manifest was not a JSON object".to_string())?;
    if !map.is_object() {
        return Err("update manifest was not a JSON object".into());
    }
    let version = text(&map["version"]);
    let url = text(&map["url"]);
    let sha = text(&map["sha256"]);
    if version.is_empty() || url.is_empty() {
        return Err("update manifest is missing version or url".into());
    }
    if sha.is_empty() {
        return Err("update manifest has no sha256; refusing to download an unverifiable installer".into());
    }
    if !secure_url(&url) {
        return Err("update url must be https".into());
    }
    let rollback = map["rollback"] == Value::Bool(true);
    let rollout = rollout_of(&map["rollout"]);
    verify(key, &signed_payload(&version, &url, &sha, rollback, rollout), &text(&map["signature"]))?;
    let delta = delta_of(&map, &version, key);
    Ok(Info {
        version,
        url,
        sha256: sha,
        notes: text(&map["notes"]),
        mandatory: map["mandatory"] == Value::Bool(true),
        rollback,
        rollout,
        delta,
    })
}

/// https only - except a DEBUG build may also fetch from `http://127.0.0.1:<port>/`, so the whole update path
/// (download, sha256, signature, swap, reopen) can be run end to end against a local server. Off Windows the
/// client trusts only its bundled Mozilla roots, so a local https server cannot stand in.
/// Release builds compile the exception out; the signature is still checked either way.
fn secure_url(url: &str) -> bool {
    let u = url.to_lowercase();
    u.starts_with("https://") || (cfg!(debug_assertions) && u.starts_with("http://127.0.0.1:"))
}

/// The delta pointer: a malformed or unsigned one is DROPPED, the manifest still stands.
fn delta_of(map: &Value, version: &str, key: &str) -> Option<(String, String)> {
    let url = text(&map["delta"]);
    let sha = text(&map["deltaSha256"]);
    if url.is_empty() || sha.is_empty() || !url.to_lowercase().starts_with("https://") {
        return None;
    }
    if let Err(e) = verify(key, &signed_delta_payload(version, &url, &sha), &text(&map["deltaSignature"])) {
        slog!("[update] ignoring the delta pointer: {e}");
        return None;
    }
    Some((url, sha))
}

/// The canonical text the manifest's signature covers.
pub fn signed_payload(version: &str, url: &str, sha256: &str, rollback: bool, rollout: i64) -> Vec<u8> {
    format!(
        "sourclient-update-v2\n{}\n{}\n{}\n{}\n{}",
        version.trim(),
        url.trim(),
        sha256.trim().to_lowercase(),
        if rollback { "rollback" } else { "forward" },
        rollout
    )
    .into_bytes()
}

/// The canonical text the delta pointer's signature covers.
pub fn signed_delta_payload(version: &str, url: &str, sha256: &str) -> Vec<u8> {
    format!("sourclient-delta-v1\n{}\n{}\n{}", version.trim(), url.trim(), sha256.trim().to_lowercase()).into_bytes()
}

/// No key = not enforcing (a test build); otherwise a missing, unreadable or
/// wrong signature refuses the manifest.
fn verify(key: &str, payload: &[u8], signature_b64: &str) -> Result<(), String> {
    use base64::engine::{general_purpose::GeneralPurpose, general_purpose::GeneralPurposeConfig, DecodePaddingMode};
    use base64::Engine;
    let key = key.trim();
    if key.is_empty() {
        return Ok(());
    }
    if signature_b64.trim().is_empty() {
        return Err("update manifest is not signed; refusing to download an unverifiable installer".into());
    }
    // The standard base64 alphabet, padding accepted but not required.
    let engine = GeneralPurpose::new(&base64::alphabet::STANDARD, GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent));
    let sig = engine.decode(signature_b64.trim()).map_err(|_| "update manifest signature is not valid base64".to_string())?;
    let der = engine.decode(key).map_err(|e| format!("update manifest signature could not be checked: {e}"))?;
    let digest: [u8; 32] = Sha256::digest(payload).into();
    match rsa_sha256_verify(&der, &digest, &sig) {
        Ok(true) => Ok(()),
        Ok(false) => Err("update manifest signature does not match; refusing this installer".into()),
        Err(e) => Err(format!("update manifest signature could not be checked: {e}")),
    }
}

/// PKCS#1 v1.5 over a SHA-256 digest, against an X.509 SubjectPublicKeyInfo.
/// Ok(false) = a well-formed signature that does not match.
#[cfg(windows)]
fn rsa_sha256_verify(spki_der: &[u8], digest: &[u8; 32], sig: &[u8]) -> Result<bool, String> {
    use windows::Win32::Security::Cryptography::*;
    unsafe {
        let mut len = 0u32;
        CryptDecodeObjectEx(X509_ASN_ENCODING, X509_PUBLIC_KEY_INFO, spki_der, 0, None, None, &mut len).map_err(|e| format!("bad public key: {e}"))?;
        // u64s, so the CERT_PUBLIC_KEY_INFO at the front is aligned.
        let mut buf = vec![0u64; (len as usize).div_ceil(8)];
        CryptDecodeObjectEx(X509_ASN_ENCODING, X509_PUBLIC_KEY_INFO, spki_der, 0, None, Some(buf.as_mut_ptr().cast()), &mut len)
            .map_err(|e| format!("bad public key: {e}"))?;
        let mut key = BCRYPT_KEY_HANDLE::default();
        CryptImportPublicKeyInfoEx2(X509_ASN_ENCODING, buf.as_ptr().cast(), CRYPT_IMPORT_PUBLIC_KEY_FLAGS(0), None, &mut key)
            .map_err(|e| format!("public key not importable: {e}"))?;
        let padding = BCRYPT_PKCS1_PADDING_INFO { pszAlgId: BCRYPT_SHA256_ALGORITHM };
        let st = BCryptVerifySignature(key, Some((&padding as *const BCRYPT_PKCS1_PADDING_INFO).cast()), digest, sig, BCRYPT_PAD_PKCS1);
        let _ = BCryptDestroyKey(key);
        // STATUS_INVALID_SIGNATURE (0xC000A000) and a wrong-length signature (STATUS_INVALID_PARAMETER) are both "no".
        Ok(st.is_ok())
    }
}

/// Off Windows: RustCrypto's `rsa`, same contract (a malformed key is Err, a non-matching signature is Ok(false)).
#[cfg(not(windows))]
fn rsa_sha256_verify(spki_der: &[u8], digest: &[u8; 32], sig: &[u8]) -> Result<bool, String> {
    use rsa::pkcs8::DecodePublicKey;
    let key = rsa::RsaPublicKey::from_public_key_der(spki_der).map_err(|e| format!("bad public key: {e}"))?;
    Ok(key.verify(rsa::Pkcs1v15Sign::new::<Sha256>(), digest, sig).is_ok())
}

/// The rollout bucket's draw: 0-99 from the system RNG.
fn draw_bucket() -> i64 {
    #[cfg(windows)]
    {
        use windows::Win32::Security::Cryptography::*;
        let mut b = [0u8; 4];
        if unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_ok() {
            return (u32::from_le_bytes(b) % 100) as i64;
        }
    }
    #[cfg(not(windows))]
    {
        let mut b = [0u8; 4];
        if getrandom::getrandom(&mut b).is_ok() {
            return (u32::from_le_bytes(b) % 100) as i64;
        }
    }
    (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0) % 100) as i64
}

/// The rollout percentage: absent or unreadable = 100 (a typo must not strand everybody), clamped to 0-100.
pub fn rollout_of(raw: &Value) -> i64 {
    let value = match raw {
        Value::Null => return 100,
        Value::Number(n) => n.as_f64().unwrap_or(100.0),
        other => match text(other).parse::<f64>() {
            Ok(v) => v,
            Err(_) => return 100,
        },
    };
    if value.is_nan() {
        return 0; // NaN rounds to 0
    }
    // Round half up.
    (value + 0.5).floor().clamp(0.0, 100.0) as i64
}

/// Dotted numeric, non-numeric segments are 0, so `1.2.0-beta` is never newer than `1.2.0`.
pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let split = |s: &str| -> Vec<i32> { s.trim().split(['.', '-', '+']).map(|p| p.trim().parse::<i32>().unwrap_or(0)).collect() };
    let (x, y) = (split(a), split(b));
    for i in 0..x.len().max(y.len()) {
        let (p, q) = (x.get(i).copied().unwrap_or(0), y.get(i).copied().unwrap_or(0));
        if p != q {
            return p.cmp(&q);
        }
    }
    std::cmp::Ordering::Equal
}

/// Every char outside `[A-Za-z0-9._-]` becomes `_`.
fn sanitize(version: &str) -> String {
    version.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '_' }).collect()
}

/// The download's file name: the manifest never chooses a path.
fn safe_file_name(version: &str, url: &str) -> String {
    let lower = url.to_lowercase();
    let ext = if lower.ends_with(".msi") {
        ".msi"
    } else if lower.ends_with(".appimage") {
        ".AppImage"
    } else if lower.ends_with(".dmg") {
        ".dmg"
    } else {
        ".exe"
    };
    format!("SourClient-{}{ext}", sanitize(version))
}

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(suffix);
    path.with_file_name(name)
}

/* ------------------------------------------------------------------ the delta (UpdateDelta) */

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub path: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, PartialEq)]
pub struct Index {
    pub version: String,
    pub blob_base: String,
    pub root: String,
    pub msi: Entry,
    pub full_size: i64,
    pub files: Vec<Entry>,
}

/// Why the delta route stopped.
#[derive(Debug, PartialEq)]
pub enum StageError {
    /// This route cannot work here: the full installer is used.
    Unusable(String),
    /// The network or the disk: the check FAILS and staged files stay for the next try.
    Failed(String),
}

#[derive(Debug, PartialEq)]
pub struct Staged {
    pub msi: PathBuf,
    pub downloaded_bytes: u64,
    pub downloaded_files: usize,
    pub reused_files: usize,
}

/// Stage the delta: the staged MSI, None for "use the full installer", Err = FAILED.
fn stage_delta(info: &Info, ask: &Ask, net: &dyn Net, log: &mut dyn FnMut(String)) -> Result<Option<PathBuf>, String> {
    let (Some((delta_url, delta_sha)), false) = (&info.delta, info.rollback) else {
        return Ok(None);
    };
    let Some(install_dir) = &ask.install_dir else {
        return Ok(None);
    };
    let stage_dir = ask.cache_dir.join(format!("{DELTA_DIR_PREFIX}{}", sanitize(&info.version)));
    let staged = net.text(delta_url).map_err(Fetch::message).and_then(|body| {
        if !sha256_hex(body.as_bytes()).eq_ignore_ascii_case(delta_sha) {
            return Ok(Err(StageError::Unusable("update index failed its checksum".into())));
        }
        let index = match parse_index(&body, &info.version) {
            Ok(i) => i,
            Err(e) => return Ok(Err(e)),
        };
        Ok(stage(&index, install_dir, &stage_dir, net, log))
    })?;
    match staged {
        Ok(s) => {
            slog!("[update] delta {}: fetched {} file(s), {} bytes; reused {}", info.version, s.downloaded_files, s.downloaded_bytes, s.reused_files);
            Ok(Some(s.msi))
        }
        Err(StageError::Unusable(why)) => {
            slog!("[update] delta unavailable, using the full installer: {why}");
            let _ = fs::remove_dir_all(&stage_dir);
            Ok(None)
        }
        Err(StageError::Failed(why)) => Err(why),
    }
}

/// `UpdateDelta.parse`.
/// One file this version was installed with, fetched again because it is missing from the install folder:
/// the signed manifest names the index, the index names the file's hash. Only while this version is the published one.
pub fn fetch_missing(rel: &str, target: &Path, version: &str, manifest: &str, net: &dyn Net, key: &str) -> Result<(), String> {
    let info = parse_manifest(&net.text(manifest).map_err(Fetch::message)?, key)?;
    if info.version != version {
        return Err(format!("the published version is {}, this is {version}", info.version));
    }
    let (url, sha) = info.delta.ok_or("this version has no file list")?;
    let body = net.text(&url).map_err(Fetch::message)?;
    if !sha256_hex(body.as_bytes()).eq_ignore_ascii_case(&sha) {
        return Err("the file list failed its checksum".into());
    }
    let why = |e: StageError| match e {
        StageError::Unusable(m) | StageError::Failed(m) => m,
    };
    let index = parse_index(&body, version).map_err(why)?;
    let file = index.files.iter().find(|f| f.path == rel).ok_or("the file list does not name it")?;
    download(&index, file, target, net).map_err(why)
}

pub fn default_manifest() -> &'static str {
    DEFAULT_MANIFEST
}

pub fn parse_index(body: &str, expected_version: &str) -> Result<Index, StageError> {
    let u = |m: &str| StageError::Unusable(m.to_string());
    let map: Value = serde_json::from_str(body).map_err(|_| u("update index is not JSON"))?;
    if !map.is_object() {
        return Err(u("update index is not a JSON object"));
    }
    // Any number whose integer part is FORMAT: 1.0 and 1.9 both read as 1.
    if map["format"].as_f64().map(|f| f.trunc() as i64) != Some(FORMAT) {
        return Err(u("update index is a format this launcher does not read"));
    }
    let version = text(&map["version"]);
    if version != expected_version {
        return Err(StageError::Unusable(format!("update index is for {version}, not {expected_version}")));
    }
    let blob_base = text(&map["blobBase"]);
    if !blob_base.to_lowercase().starts_with("https://") || !blob_base.ends_with('/') {
        return Err(u("update index has no https blob location"));
    }
    let root = text(&map["root"]);
    if !safe_relative(&root) {
        return Err(u("update index has an unsafe root"));
    }
    if !map["msi"].is_object() {
        return Err(u("update index names no installer"));
    }
    let msi = entry(&map["msi"], false)?;
    let raw = map["files"].as_array().filter(|a| !a.is_empty()).ok_or_else(|| u("update index lists no files"))?;
    let mut files = Vec::with_capacity(raw.len());
    for f in raw {
        if !f.is_object() {
            return Err(u("update index has a malformed file entry"));
        }
        files.push(entry(f, true)?);
    }
    let full_size = map["fullSize"].as_f64().map(|f| f as i64).unwrap_or(0);
    Ok(Index { version, blob_base, root, msi, full_size, files })
}

fn entry(map: &Value, needs_path: bool) -> Result<Entry, StageError> {
    let path = text(&map["path"]);
    let sha = text(&map["sha256"]).to_lowercase();
    let size = map["size"].as_f64().map(|f| f as i64).unwrap_or(-1);
    if needs_path && !safe_relative(&path) {
        return Err(StageError::Unusable("update index has an unsafe path".into()));
    }
    if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) || size < 0 {
        return Err(StageError::Unusable("update index has an entry with no checksum or size".into()));
    }
    Ok(Entry { path, sha256: sha, size: size as u64 })
}

/// A forward-slash relative path with no empty, `.` or `..` part, no drive and no backslash.
pub fn safe_relative(path: &str) -> bool {
    if path.trim().is_empty() || path.starts_with('/') || path.contains('\\') || path.contains(':') {
        return false;
    }
    path.split('/').all(|p| !p.is_empty() && p != "." && p != "..")
}

fn join_rel(base: &Path, rel: &str) -> PathBuf {
    rel.split('/').fold(base.to_path_buf(), |p, part| p.join(part))
}

/// Build the admin image under `stage_dir` from the install folder plus downloads.
pub fn stage(index: &Index, install_dir: &Path, stage_dir: &Path, net: &dyn Net, log: &mut dyn FnMut(String)) -> Result<Staged, StageError> {
    let io = |p: &Path, e: std::io::Error| StageError::Failed(format!("{}: {e}", p.display()));
    let stage_root = std::path::absolute(stage_dir).map_err(|e| io(stage_dir, e))?;
    let files_root = join_rel(&stage_root, &index.root);
    let msi_target = stage_root.join(format!("SourClient-{}.msi", sanitize(&index.version)));

    let mut targets = Vec::with_capacity(index.files.len());
    for file in &index.files {
        let target = join_rel(&files_root, &file.path);
        // Length in UTF-16 units, as Windows counts a path.
        if target.to_string_lossy().encode_utf16().count() > MAX_STAGED_PATH {
            return Err(StageError::Unusable("the data folder path is too long to stage an update in".into()));
        }
        targets.push(target);
    }
    let mut missing = vec![];
    let mut reused = 0;
    for (i, file) in index.files.iter().enumerate() {
        if matches(&targets[i], file).map_err(|e| io(&targets[i], e))? {
            reused += 1;
            continue;
        }
        if copy_if_matches(&join_rel(install_dir, &file.path), &targets[i], file).map_err(|e| io(&targets[i], e))? {
            reused += 1;
        } else {
            missing.push(i);
        }
    }
    let msi_staged = matches(&msi_target, &index.msi).map_err(|e| io(&msi_target, e))?;
    let to_download: u64 = if msi_staged { 0 } else { index.msi.size } + missing.iter().map(|&i| index.files[i].size).sum::<u64>();
    if index.full_size > 0 && to_download as f64 > index.full_size as f64 * WORTH_IT {
        return Err(StageError::Unusable(format!("this install differs too much from the new version ({to_download} bytes to fetch)")));
    }
    if to_download > 0 {
        log(format!("Downloading update {} ({} MB)...", index.version, to_download / 1024 / 1024));
    }
    for &i in &missing {
        download(index, &index.files[i], &targets[i], net)?;
    }
    if !msi_staged {
        download(index, &index.msi, &msi_target, net)?;
    }
    Ok(Staged { msi: msi_target, downloaded_bytes: to_download, downloaded_files: missing.len() + usize::from(!msi_staged), reused_files: reused })
}

fn download(index: &Index, file: &Entry, target: &Path, net: &dyn Net) -> Result<(), StageError> {
    let io = |p: &Path, e: std::io::Error| StageError::Failed(format!("{}: {e}", p.display()));
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| io(parent, e))?;
    }
    // The `.dl` is KEPT on a network fault and continued next time (HTTP Range) - only finished files used to
    // survive a drop, so a big file (an ~24 MB mod jar, the ~25 MB MSI) cut at 90% started again from 0.
    let part = sibling(target, ".dl");
    let url = format!("{}{}", index.blob_base, file.sha256);
    let fetch = |net: &dyn Net| match net.download_resume(&url, &part, Some(file.size)) {
        Ok(()) => Ok(()),
        Err(Fetch::Status(status, msg)) => {
            let _ = fs::remove_file(&part);
            if (400..500).contains(&status) {
                // The release never published this file. Asking again will not change that.
                return Err(StageError::Unusable(format!("a file of this update is not on the server (HTTP {status})")));
            }
            Err(StageError::Failed(msg))
        }
        Err(Fetch::Network(msg)) => Err(StageError::Failed(msg)),
    };
    let resumed = fs::metadata(&part).map(|m| m.len() > 0).unwrap_or(false);
    fetch(net)?;
    if !matches(&part, file).map_err(|e| io(&part, e))? {
        let _ = fs::remove_file(&part);
        if !resumed {
            return Err(StageError::Unusable("a downloaded update file failed its checksum".into()));
        }
        // The kept bytes were not this file: one fresh try before giving up on the route.
        fetch(net)?;
        if !matches(&part, file).map_err(|e| io(&part, e))? {
            let _ = fs::remove_file(&part);
            return Err(StageError::Unusable("a downloaded update file failed its checksum".into()));
        }
    }
    fs::rename(&part, target).map_err(|e| io(target, e))
}

fn matches(file: &Path, expected: &Entry) -> std::io::Result<bool> {
    match fs::metadata(file) {
        Ok(m) if m.is_file() && m.len() == expected.size => Ok(sha256_file(file)? == expected.sha256),
        _ => Ok(false),
    }
}

/// One pass: hash the installed file while copying it, keep the copy only when it is the right file. A locked
/// or vanished installed file is just a file to download instead.
fn copy_if_matches(source: &Path, target: &Path, expected: &Entry) -> std::io::Result<bool> {
    match fs::metadata(source) {
        Ok(m) if m.is_file() && m.len() == expected.size => {}
        _ => return Ok(false),
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    let part = sibling(target, ".cp");
    let copied = (|| -> std::io::Result<String> {
        let mut input = fs::File::open(source)?;
        let mut out = fs::File::create(&part)?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 1 << 16];
        loop {
            let n = input.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            out.write_all(&buf[..n])?;
        }
        Ok(hex(&hasher.finalize()))
    })();
    match copied {
        Ok(sha) if sha == expected.sha256 => {
            fs::rename(&part, target)?;
            Ok(true)
        }
        _ => {
            let _ = fs::remove_file(&part);
            Ok(false)
        }
    }
}

/// Keep the installer just verified (or the delta folder it sits in); drop old installers
/// and old `delta-*` folders. Anything else that is a folder is left alone; a locked leftover goes next time.
pub fn prune_old_downloads(dir: &Path, keep: &Path) {
    let Ok(read) = fs::read_dir(dir) else {
        return;
    };
    let mut children: Vec<PathBuf> = read.filter_map(|e| e.ok().map(|e| e.path())).collect();
    children.sort_by_key(|p| p.to_string_lossy().into_owned());
    for p in children {
        if p == keep || keep.starts_with(&p) {
            continue;
        }
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(DELTA_DIR_PREFIX)) {
                let _ = fs::remove_dir_all(&p);
            }
            continue;
        }
        let _ = fs::remove_file(&p);
    }
}

/// Drop what an update to `current` (or an older one) left behind: `SourClient-<v>.msi|.exe`, its `.part`, and
/// `delta-<v>` folders, for every `<v>` not newer than `current`. A download for a NEWER version is kept (an update
/// that is ready but not yet installed). Anything else in the folder is not ours to judge and stays. Returns how
/// many entries went; a locked one is left for next time.
pub fn prune_installed(dir: &Path, current: &str) -> usize {
    let Ok(read) = fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0;
    for p in read.filter_map(|e| e.ok().map(|e| e.path())) {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let version = if p.is_dir() {
            name.strip_prefix(DELTA_DIR_PREFIX).map(str::to_string)
        } else {
            let base = name.strip_suffix(".part").unwrap_or(&name);
            let lower = base.to_ascii_lowercase();
            let ext = [".msi", ".exe", ".appimage", ".dmg"].into_iter().find(|e| lower.ends_with(e));
            if let Some(ext) = ext {
                base.strip_prefix("SourClient-").map(|v| v[..v.len() - ext.len()].to_string())
            } else {
                None
            }
        };
        let Some(version) = version.filter(|v| !v.is_empty()) else {
            continue;
        };
        if compare_versions(&version, current) == std::cmp::Ordering::Greater {
            continue;
        }
        let gone = if p.is_dir() { fs::remove_dir_all(&p) } else { fs::remove_file(&p) };
        if gone.is_ok() {
            removed += 1;
        }
    }
    removed
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

pub(crate) fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut input = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

pub mod apply;
#[cfg(target_os = "macos")]
pub mod macapp;

#[cfg(test)]
mod tests;
