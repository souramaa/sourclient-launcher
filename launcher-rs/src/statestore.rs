//! Loading `state.json`: create it on a fresh install and apply the load-time migrations.
//!
//! Lenient on purpose. Existing files are complete and already normalized, so the only differences a load
//! makes are the one-shot migrations below. So this keeps every key it finds and fills in only what is
//! absent, rather than re-typing every field (re-typing would be one more place for a field to be dropped).
//!
//! `default-state.json` is the default state template: ids, the data directory and the core-mod registry are
//! filled in here.

use serde_json::{json, Map, Value};
use std::path::Path;

const TEMPLATE: &str = include_str!("default-state.json");

fn template() -> Value {
    serde_json::from_str(TEMPLATE).expect("default-state.json is valid JSON")
}

fn data_dir_default(home: &Path) -> String {
    // The home folder + "/SourClientData" - a backslash home, a forward slash join, as existing installs store it.
    format!("{}/SourClientData", home.display())
}

/// The default state, then the same load migrations a second start would apply.
pub fn default_state(home: &Path, new_id: &dyn Fn() -> String, core_mods: Value) -> Value {
    let mut state = template();
    state["settings"]["dataDirectory"] = Value::from(data_dir_default(home));
    if let Some(profiles) = state["profiles"].as_array_mut() {
        for p in profiles.iter_mut() {
            p["id"] = Value::from(new_id());
        }
    }
    state["activeProfileId"] = state["profiles"][0]["id"].clone();
    state["coreMods"] = core_mods;
    normalize(&mut state, home, new_id, &|| Value::Array(Vec::new()));
    state
}

fn is_blank(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::String(s) => s.trim().is_empty(),
        _ => false,
    }
}

fn truthy(v: &Value, fallback: bool) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::String(s) if !s.trim().is_empty() => s.trim().eq_ignore_ascii_case("true"),
        _ => fallback,
    }
}

fn has_id(v: &Value) -> bool {
    v.is_object() && !is_blank(&v["id"]) && !v["id"].as_str().map(str::is_empty).unwrap_or(false)
}

/// Absent keys of `from` copied into `into` (an object, made one if it was not).
fn fill(into: &mut Value, from: &Value) {
    if !into.is_object() {
        *into = Value::Object(Map::new());
    }
    let (Some(target), Some(source)) = (into.as_object_mut(), from.as_object()) else { return };
    for (k, v) in source {
        if !target.contains_key(k) {
            target.insert(k.clone(), v.clone());
        }
    }
}

/// The accepted launch-action values.
fn launch_action(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "keep_open" => Some("keep_open"),
        "minimize" => Some("minimize"),
        "close" => Some("close"),
        "tray" => Some("tray"),
        _ => None,
    }
}

/// The load migrations, in place. True when anything changed (the file is then re-saved, e.g. for the
/// developer-credential scrub and the token migration).
pub fn normalize(state: &mut Value, home: &Path, new_id: &dyn Fn() -> String, core_defaults: &dyn Fn() -> Value) -> bool {
    let before = state.clone();
    let tpl = template();
    // A state with no profiles is replaced by the default state - accounts and all are lost. A non-object
    // file is the same ("unparsable -> defaults").
    let profiles_ok = state.is_object()
        && state["profiles"].as_array().map(|l| l.iter().any(has_id)).unwrap_or(false);
    if !profiles_ok {
        *state = default_state(home, new_id, core_defaults());
        return true;
    }
    let root = state.as_object_mut().unwrap();
    // The retired developer credential is dropped.
    root.remove("developerUsername");
    root.remove("developerPassword");

    // --- settings ---
    let raw_settings = root.get("settings").cloned().unwrap_or(Value::Null);
    let mut s = if raw_settings.is_object() { raw_settings.clone() } else { json!({}) };
    s.as_object_mut().unwrap().remove("developerUsername");
    s.as_object_mut().unwrap().remove("developerPassword");
    // keepLauncherOpen / closeOnLaunch / launchAction, folded into one launch action.
    let action = s.get("launchAction").and_then(Value::as_str).and_then(launch_action);
    let legacy_close = s.get("closeOnLaunch").cloned();
    let keep = s.get("keepLauncherOpen").cloned();
    let action = match action {
        Some(a) => a,
        None if keep.is_some() => if truthy(keep.as_ref().unwrap(), true) { "keep_open" } else { "minimize" },
        None => if legacy_close.map(|v| truthy(&v, false)).unwrap_or(false) { "close" } else { "minimize" },
    };
    s.as_object_mut().unwrap().remove("closeOnLaunch");
    s["launchAction"] = Value::from(action);
    s["keepLauncherOpen"] = Value::from(action == "keep_open");
    // Older files never stored the flag but were force-migrated already (accentName landed on Zest).
    if s.get("zestAccentMigrated").is_none() {
        let zest = s.get("accentName").and_then(Value::as_str).map(|a| a.eq_ignore_ascii_case("Zest")).unwrap_or(false);
        s["zestAccentMigrated"] = Value::from(zest);
    }
    fill(&mut s, &tpl["settings"]);
    if is_blank(&s["dataDirectory"]) {
        s["dataDirectory"] = Value::from(data_dir_default(home));
    }
    // Auto-update and the collapsed rail ship ON: one-shot markers, after which the user's choice stands.
    if !truthy(&s["autoUpdateDefaultApplied"], false) {
        s["autoUpdateLauncher"] = Value::Bool(true);
        s["autoUpdateDefaultApplied"] = Value::Bool(true);
    }
    if !truthy(&s["sidebarCompactDefaultApplied"], false) {
        s["sidebarCompact"] = Value::Bool(true);
        s["sidebarCompactDefaultApplied"] = Value::Bool(true);
    }
    // OptiFine is fetched at runtime, so the consent flag is on for everyone.
    s["optifineAutoDownloadAccepted"] = Value::Bool(true);
    root.insert("settings".into(), s);

    // --- cosmetics ---
    let mut c = root.get("cosmetics").cloned().unwrap_or(Value::Null);
    fill(&mut c, &tpl["cosmetics"]);
    if is_blank(&c["accentHex"]) {
        c["accentHex"] = Value::from("#087815");
    }
    root.insert("cosmetics".into(), c);

    // --- lists: blank ids dropped ---
    let list = |root: &Map<String, Value>, key: &str| -> Vec<Value> {
        root.get(key).and_then(Value::as_array).cloned().unwrap_or_default()
    };
    let mut accounts: Vec<Value> = list(root, "accounts").into_iter().filter(has_id).collect();
    for a in accounts.iter_mut() {
        // Tokens are DPAPI-wrapped at rest; a plaintext one is wrapped now.
        for field in ["accessToken", "refreshToken"] {
            if let Some(t) = a[field].as_str() {
                if !t.is_empty() && !t.starts_with(crate::dpapi::MARKER) {
                    let sealed = crate::dpapi::protect(t);
                    // Never written to disk in the clear: if the lock failed, the token is
                    // dropped and the account signs in again, rather than sitting in state.json as plain text.
                    if crate::dpapi::is_sealed(&sealed) {
                        a[field] = Value::from(sealed);
                    } else {
                        crate::slog!("[accounts] could not encrypt a stored {field}; dropped it (sign in again)");
                        a[field] = Value::from("");
                    }
                }
            }
        }
    }
    // Absent fields get their defaults (Account / Profile).
    let account_defaults = json!({ "displayName": "Unnamed Account", "email": "", "type": "Local", "remembered": false,
        "note": "", "uuid": "", "xuid": "", "accessToken": "", "refreshToken": "", "accessTokenExpiresAt": 0,
        "minecraftOwned": false, "authFlow": "" });
    for a in accounts.iter_mut() {
        fill(a, &account_defaults);
    }
    root.insert("accounts".into(), Value::Array(accounts));
    let profile_defaults = json!({ "name": "", "gameVersion": "1.8.9", "modLoader": "Vanilla", "minRamMb": 1024, "maxRamMb": 4096,
        "fullscreen": false, "javaPath": "java", "modpackId": "", "extraJavaArgs": "", "performancePreset": "Balanced",
        "lastPlayedAt": 0, "notes": "", "preferredAccountId": "", "customGameDirectory": "", "autoConnectServer": "",
        "windowResolution": "Auto", "customBuildId": "" });
    let mut profiles: Vec<Value> = list(root, "profiles").into_iter().filter(has_id).collect();
    for p in profiles.iter_mut() {
        fill(p, &profile_defaults);
    }
    root.insert("profiles".into(), Value::Array(profiles));
    let mut core: Vec<Value> = list(root, "coreMods").into_iter().filter(has_id).collect();
    if core.is_empty() {
        core = core_defaults().as_array().cloned().unwrap_or_default();
    }
    root.insert("coreMods".into(), Value::Array(core));
    let versions: Vec<Value> = list(root, "cachedVersions").into_iter().filter(has_id).collect();
    root.insert("cachedVersions".into(), Value::Array(versions));
    let mut hud: Vec<Value> = list(root, "hudElements").into_iter().filter(Value::is_object).collect();
    if hud.is_empty() {
        hud = tpl["hudElements"].as_array().cloned().unwrap_or_default().into_iter().take(4).collect();
    }
    root.insert("hudElements".into(), Value::Array(hud));

    for (k, v) in [
        ("activeAccountId", Value::from("")),
        ("activeProfileId", Value::from("")),
        ("latestRelease", Value::from("")),
        ("latestSnapshot", Value::from("")),
        ("lastManifestRefresh", Value::from(0)),
    ] {
        if root.get(k).map(Value::is_null).unwrap_or(true) {
            root.insert(k.into(), v);
        }
    }
    *state != before
}

/// What `StateHub::open` holds: the file as found, normalized, and written back when
/// that changed anything (or when there was no file at all).
/// The file parsed, or None. A read is tried three times: on Windows an antivirus scan or a second launcher
/// (the old one still closing during an update) can hold it for a moment.
fn read_state(file: &Path) -> Option<Value> {
    for attempt in 0..3 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
        let parsed = std::fs::read_to_string(file)
            .ok()
            .map(|t| t.trim_start_matches('\u{feff}').to_string())
            .and_then(|t| serde_json::from_str::<Value>(&t).ok());
        if parsed.is_some() || !file.exists() {
            return parsed;
        }
    }
    None
}

/// A state with at least one real profile - what is worth keeping a copy of, and worth restoring.
fn has_profiles(v: &Value) -> bool {
    v.is_object() && v["profiles"].as_array().map(|l| l.iter().any(has_id)).unwrap_or(false)
}

fn backup_file(file: &Path) -> std::path::PathBuf {
    file.with_file_name("state.json.bak")
}

/// Keep the file a load could not use, beside it, before anything is written over it.
fn set_aside(file: &Path, why: &str) {
    let aside = file.with_file_name(format!("state.json.{why}-{}", chrono::Utc::now().timestamp_millis()));
    match std::fs::copy(file, &aside) {
        Ok(_) => crate::slog!("[state] kept the old state.json as {}", aside.display()),
        Err(e) => crate::slog!("[state] could not keep the old state.json ({e})"),
    }
}

pub fn load(file: &Path, home: &Path) -> Value {
    let mut found = read_state(file);
    let core_defaults = || crate::registry::rows_value(&crate::registry::default_registry(crate::registry::Seed::here().replay));
    let new_id = || crate::profiles::new_uuid();
    // PROFILES WIPED: an unreadable or profile-less state.json used to become the
    // default state, and the next save - an import, a setting, a sign-in refresh - wrote that over the real
    // file: every profile and account gone. Now the last good copy (state.json.bak, written on every good load)
    // is used instead, and the bad file is kept beside it either way.
    if found.as_ref().map(|v| !has_profiles(v)).unwrap_or(file.exists()) {
        let why = if found.is_some() { "noprofiles" } else { "unreadable" };
        set_aside(file, why);
        match read_state(&backup_file(file)).filter(has_profiles) {
            Some(good) => {
                crate::slog!("[state] state.json {why} - restored the last good copy (state.json.bak)");
                found = Some(good);
                if let Ok(text) = serde_json::to_string(found.as_ref().unwrap()) {
                    let _ = crate::state::write_atomic(file, &text);
                }
            }
            None => crate::slog!("[state] state.json {why} and no good backup"),
        }
    }
    if let Some(v) = found.as_ref().filter(|v| has_profiles(v)) {
        if let Ok(text) = serde_json::to_string(v) {
            let _ = std::fs::write(backup_file(file), text);
        }
    }
    let (state, write) = match found {
        None if file.exists() => {
            // Defaults WITHOUT saving over an unreadable file (it is kept aside above, because the next save will
            // write over it).
            crate::slog!("[state] state.json unreadable - running on defaults, leaving the file alone");
            (default_state(home, &new_id, core_defaults()), false)
        }
        None => {
            crate::slog!("[state] no state.json - created the default state");
            (default_state(home, &new_id, core_defaults()), true)
        }
        Some(mut v) => {
            let changed = normalize(&mut v, home, &new_id, &core_defaults);
            if changed {
                crate::slog!("[state] state.json migrated on load");
            }
            (v, changed)
        }
    };
    if write {
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match serde_json::to_string(&state) {
            Ok(text) => {
                if let Err(e) = crate::state::write_atomic(file, &text) {
                    crate::slog!("[state] state.json not written: {e}");
                }
            }
            Err(e) => crate::slog!("[state] state.json not serialized: {e}"),
        }
    }
    state
}

/// Once per install (stamp file), take `--accessToken` values out
/// of `logs/launches` and `logs/error-reports` in place. Best-effort; never blocks start-up.
pub fn scrub_historic_tokens(data_dir: &Path) {
    let logs = data_dir.join("logs");
    let stamp = logs.join(".tokens-scrubbed");
    if stamp.exists() {
        return;
    }
    let _ = std::fs::create_dir_all(&logs);
    let mut cleaned = 0usize;
    for sub in ["launches", "error-reports"] {
        let Ok(entries) = std::fs::read_dir(logs.join(sub)) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            // Non-UTF-8 or locked: left exactly as found.
            let Ok(body) = std::fs::read_to_string(&path) else { continue };
            let safe = scrub_tokens(&body);
            if safe != body && std::fs::write(&path, safe).is_ok() {
                cleaned += 1;
            }
        }
    }
    if cleaned > 0 {
        crate::slog!("[state] Removed session tokens from {cleaned} older log file(s) written before the 2026-08-18 fix.");
    }
    let when = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    let _ = std::fs::write(&stamp, format!("scrubbed {when} (files cleaned: {cleaned})"));
}

/// `(--accessToken[=\s]+)(\S+)` -> `$1<redacted>`.
pub fn scrub_tokens(text: &str) -> String {
    const KEY: &str = "--accessToken";
    if !text.contains(KEY) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(KEY) {
        let after = &rest[at + KEY.len()..];
        let sep_len = after.len() - after.trim_start_matches(|c: char| c == '=' || c.is_whitespace()).len();
        let value = &after[sep_len..];
        let value_len = value.find(char::is_whitespace).unwrap_or(value.len());
        if sep_len == 0 || value_len == 0 {
            out.push_str(&rest[..at + KEY.len()]);
            rest = after;
            continue;
        }
        out.push_str(&rest[..at + KEY.len() + sep_len]);
        out.push_str("<redacted>");
        rest = &value[value_len..];
    }
    out.push_str(rest);
    out
}

/// A fresh install's settings, for other modules' tests (settings.rs holds its reset to these).
#[cfg(test)]
pub(crate) fn fresh_settings_for_test() -> Value {
    let n = std::cell::Cell::new(0);
    let ids = move || {
        n.set(n.get() + 1);
        format!("id{}", n.get())
    };
    default_state(Path::new("C:\\Users\\x"), &ids, serde_json::json!([]))["settings"].clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn ids() -> impl Fn() -> String {
        let n = Cell::new(0);
        move || {
            n.set(n.get() + 1);
            format!("id{}", n.get())
        }
    }

    fn core() -> Value {
        json!([{ "id": "sourclient-core-game-side" }])
    }

    #[test]
    fn a_fresh_install_gets_javas_default_state_after_its_second_start() {
        let s = default_state(Path::new("C:\\Users\\x"), &ids(), core());
        assert_eq!(s["settings"]["dataDirectory"], "C:\\Users\\x/SourClientData");
        assert_eq!(s["profiles"].as_array().unwrap().len(), 2);
        assert_eq!(s["profiles"][0]["name"], "Sour Client 1.8.9");
        assert_eq!(s["activeProfileId"], "id1");
        assert_eq!(s["profiles"][1]["id"], "id2");
        assert_eq!(s["hudElements"].as_array().unwrap().len(), 9);
        assert_eq!(s["settings"]["autoUpdateLauncher"], true);
        assert_eq!(s["settings"]["sidebarCompact"], true);
        assert_eq!(s["settings"]["launchAction"], "minimize");
        assert_eq!(s["settings"]["optifineAutoDownloadAccepted"], true);
        assert_eq!(s["coreMods"], core());
        // A second load changes nothing (no rewrite loop).
        let mut again = s.clone();
        assert!(!normalize(&mut again, Path::new("C:\\Users\\x"), &ids(), &core));
    }

    #[test]
    fn an_old_file_is_migrated_and_keeps_what_it_had() {
        let mut s = json!({
            "developerUsername": "admin", "developerPassword": "password",
            "settings": { "closeOnLaunch": true, "accentName": "zest", "sidebarCompact": false, "uiScale": 125 },
            "accounts": [{ "id": "", "displayName": "gone" }, { "id": "a1", "accessToken": "" }],
            "profiles": [{ "id": "p1", "name": "Mine" }, { "id": "", "name": "dropped" }],
            "hudElements": [],
            "activeProfileId": "p1"
        });
        assert!(normalize(&mut s, Path::new("/h"), &ids(), &core));
        assert!(s.get("developerUsername").is_none() && s.get("developerPassword").is_none());
        let set = &s["settings"];
        assert_eq!(set["launchAction"], "close");
        assert!(set.get("closeOnLaunch").is_none());
        assert_eq!(set["keepLauncherOpen"], false);
        assert_eq!(set["zestAccentMigrated"], true);
        assert_eq!(set["sidebarCompact"], true, "one-shot collapsed rail");
        assert_eq!(set["uiScale"], 125, "the user's value survives");
        assert_eq!(set["themeName"], "Sour Dark", "absent keys filled");
        assert_eq!(s["accounts"].as_array().unwrap().len(), 1);
        assert_eq!(s["profiles"].as_array().unwrap().len(), 1);
        assert_eq!(s["hudElements"].as_array().unwrap().len(), 4);
        assert_eq!(s["coreMods"], core());
        assert_eq!(s["cosmetics"]["accentHex"], "#087815");
        assert_eq!(s["activeProfileId"], "p1");
        // What a load fills in.
        assert_eq!(s["profiles"][0]["modLoader"], "Vanilla");
        assert_eq!(s["profiles"][0]["performancePreset"], "Balanced");
        assert_eq!(s["profiles"][0]["windowResolution"], "Auto");
        assert_eq!(s["accounts"][0]["displayName"], "Unnamed Account");
        assert_eq!(s["accounts"][0]["type"], "Local");
    }

    #[test]
    fn a_users_own_choice_stands_after_the_one_shots() {
        let mut s = json!({ "settings": { "autoUpdateDefaultApplied": true, "autoUpdateLauncher": false,
            "sidebarCompactDefaultApplied": true, "sidebarCompact": false, "launchAction": "tray" },
            "profiles": [{ "id": "p" }] });
        normalize(&mut s, Path::new("/h"), &ids(), &core);
        assert_eq!(s["settings"]["autoUpdateLauncher"], false);
        assert_eq!(s["settings"]["sidebarCompact"], false);
        assert_eq!(s["settings"]["launchAction"], "tray");
    }

    #[test]
    fn no_profiles_is_the_default_state_like_java() {
        let mut s = json!({ "profiles": [], "accounts": [{ "id": "a" }] });
        assert!(normalize(&mut s, Path::new("/h"), &ids(), &core));
        assert_eq!(s["profiles"].as_array().unwrap().len(), 2);
        assert_eq!(s["accounts"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn plaintext_tokens_are_wrapped() {
        let mut s = json!({ "profiles": [{ "id": "p" }], "accounts": [{ "id": "a", "accessToken": "plain", "refreshToken": "" }] });
        normalize(&mut s, Path::new("/h"), &ids(), &core);
        let t = s["accounts"][0]["accessToken"].as_str().unwrap();
        if cfg!(windows) {
            assert!(t.starts_with(crate::dpapi::MARKER));
            assert_eq!(crate::dpapi::reveal(t), "plain");
        }
        assert_eq!(s["accounts"][0]["refreshToken"], "");
    }

    #[test]
    fn load_creates_the_file_once_and_then_leaves_it_alone() {
        let home = std::env::temp_dir().join(format!("sour-state-{}", std::process::id()));
        let file = home.join(".sourclient/state.json");
        let _ = std::fs::remove_dir_all(&home);
        let first = load(&file, &home);
        assert!(file.exists(), "a fresh install gets a state.json");
        assert!(first["coreMods"].as_array().map(|l| l.len() >= 4).unwrap_or(false), "the registry is seeded");
        let written = std::fs::read_to_string(&file).unwrap();
        let second = load(&file, &home);
        assert_eq!(first, second, "the same state comes back");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), written, "and nothing is rewritten");
        let asides = || {
            std::fs::read_dir(home.join(".sourclient")).unwrap().flatten()
                .filter(|e| e.file_name().to_string_lossy().starts_with("state.json.unreadable-")).count()
        };
        // A broken file with a good backup: the backup comes back (profiles kept), the broken file is kept aside.
        std::fs::write(&file, "{ not json").unwrap();
        let restored = load(&file, &home);
        assert_eq!(restored, second, "the last good state comes back");
        assert!(serde_json::from_str::<Value>(&std::fs::read_to_string(&file).unwrap()).is_ok(), "and is written back");
        assert_eq!(asides(), 1, "the broken file is kept beside it");
        // A file that lost its profiles: same.
        std::fs::write(&file, r#"{"profiles":[],"accounts":[]}"#).unwrap();
        assert_eq!(load(&file, &home), second);
        // No backup: defaults in memory, the file left alone (and a copy kept, since the next save writes over it).
        std::fs::remove_file(home.join(".sourclient/state.json.bak")).unwrap();
        std::fs::write(&file, "{ not json").unwrap();
        let broken = load(&file, &home);
        assert_eq!(broken["profiles"].as_array().unwrap().len(), 2);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ not json", "an unreadable file is not overwritten");
        assert_eq!(asides(), 2);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn tokens_come_out_of_old_logs() {
        assert_eq!(scrub_tokens("a --accessToken eyJ.x b"), "a --accessToken <redacted> b");
        assert_eq!(scrub_tokens("--accessToken=abc\n--accessToken  def"), "--accessToken=<redacted>\n--accessToken  <redacted>");
        assert_eq!(scrub_tokens("--accessToken"), "--accessToken");
        assert_eq!(scrub_tokens("nothing here"), "nothing here");
    }

    #[test]
    fn the_scrub_runs_once() {
        let dir = std::env::temp_dir().join(format!("sour-scrub-{}", std::process::id()));
        let launches = dir.join("logs/launches");
        std::fs::create_dir_all(&launches).unwrap();
        std::fs::write(launches.join("launch-1.log"), "java --accessToken SECRET --version 1.8.9").unwrap();
        scrub_historic_tokens(&dir);
        assert_eq!(std::fs::read_to_string(launches.join("launch-1.log")).unwrap(), "java --accessToken <redacted> --version 1.8.9");
        assert!(dir.join("logs/.tokens-scrubbed").exists());
        std::fs::write(launches.join("launch-2.log"), "--accessToken LATER").unwrap();
        scrub_historic_tokens(&dir);
        assert_eq!(std::fs::read_to_string(launches.join("launch-2.log")).unwrap(), "--accessToken LATER", "stamped: not walked again");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
