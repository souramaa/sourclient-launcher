//! The install's per-launch facts and the core-mod ask, built on every Play, and the core-mod answer applied
//! (`apply_core_answer`). They read the registry and its seeding (registry.rs), Gold (meinfo.rs), the backend
//! URL, and the paths.
//!
//! `userDir` / `codeBase` come from `install::bundled_layout`; the core-mod pass resolves `bundled-mods` from them.

use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

/// Each RUN of characters outside [a-zA-Z0-9._-] becomes one `_`.
pub fn safe_name(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut in_run = false;
    for c in value.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
            out.push(c);
            in_run = false;
        } else if !in_run {
            out.push('_');
            in_run = true;
        }
    }
    out
}

/// Every character outside [a-zA-Z0-9._-] becomes `_` (no run collapsing).
fn optifine_safe(value: &str) -> String {
    value.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '_' }).collect()
}

/// On Windows forward slashes turned; a trailing separator dropped (not a root's).
fn java_path(raw: &str) -> String {
    let mut s = if cfg!(windows) { raw.replace('/', "\\") } else { raw.to_string() };
    while s.len() > 3 && (s.ends_with('\\') || s.ends_with('/')) {
        s.pop();
    }
    s
}

/// Absolute against `cwd`, with `.` and `..` resolved.
fn absolute(raw: &str, cwd: &Path) -> String {
    let p = PathBuf::from(java_path(raw));
    let p = if p.is_absolute() { p } else { cwd.join(p) };
    let mut out = PathBuf::new();
    for part in p.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out.display().to_string()
}

/// The loader name in canonical form ("vanilla" when none matches).
fn normalize_loader(value: &str) -> &'static str {
    let lower = value.to_lowercase();
    if lower.contains("neo") {
        "neoforge"
    } else if lower.contains("quilt") {
        "quilt"
    } else if lower.contains("fabric") {
        "fabric"
    } else if lower.contains("forge") {
        "forge"
    } else if lower.contains("any") {
        "any"
    } else {
        "vanilla"
    }
}

/// The vanilla game folder (Windows: `%APPDATA%\.minecraft`, else the home's).
pub(crate) fn shared_minecraft_dir() -> String {
    crate::install::vanilla_minecraft_dir().display().to_string()
}

/// `<userDir>\bundled-mods`, else beside the code base, else its parent's,
/// else the userDir one (absent).
fn bundled_mods_root(user_dir: &str, code_base: &str) -> String {
    let direct = PathBuf::from(user_dir).join("bundled-mods");
    if direct.is_dir() {
        return absolute(&direct.display().to_string(), Path::new(user_dir));
    }
    if !code_base.is_empty() {
        let base = PathBuf::from(code_base);
        for candidate in [Some(base.join("bundled-mods")), base.parent().map(|p| p.join("bundled-mods"))].into_iter().flatten() {
            if candidate.is_dir() {
                return candidate.display().to_string();
            }
        }
    }
    absolute(&direct.display().to_string(), Path::new(user_dir))
}

/// The active profile (the active id, else the first).
pub fn active_profile(state: &Value) -> Option<Value> {
    let profiles = state["profiles"].as_array()?;
    let active = text(&state["activeProfileId"]);
    profiles.iter().find(|p| text(&p["id"]) == active).or_else(|| profiles.first()).cloned()
}

/// The launch facts. Seeds the registry first (and saves it).
pub fn facts(app: &AppHandle) -> Value {
    let hub = app.state::<crate::state::StateHub>();
    let state = hub.get(&[]).unwrap_or(Value::Null);
    let Some(profile) = active_profile(&state) else {
        return json!({ "ok": false, "error": "No active profile selected." });
    };
    let settings = &state["settings"];
    let checked = settings["lowThreadPerfModsChecked"].as_bool().unwrap_or(false);
    let seed = crate::registry::Seed::here();
    let (rows, changed, latched) = crate::registry::seed(&state["coreMods"], checked, &seed);
    let mut changes = Vec::new();
    if changed {
        changes.push((vec!["coreMods".to_string()], crate::registry::rows_value(&rows)));
    }
    if latched {
        changes.push((vec!["settings".to_string(), "lowThreadPerfModsChecked".to_string()], Value::Bool(true)));
    }
    if !changes.is_empty() {
        if let Err(e) = tauri::async_runtime::block_on(crate::actions::set_many(app, changes)) {
            crate::slog!("[facts] registry seed not saved: {e}");
        }
    }

    let (user_dir, code_base) = crate::install::bundled_layout();
    let data_raw = text(&settings["dataDirectory"]);
    let data_dir = java_path(&data_raw);
    let data_abs = absolute(&data_raw, Path::new(&user_dir));
    let instance = PathBuf::from(&data_dir).join("instances").join(safe_name(&text(&profile["name"]))).display().to_string();
    let base_url = crate::exports::backend_base_url(settings);
    let game_version = text(&profile["gameVersion"]);
    let forge = normalize_loader(&text(&profile["modLoader"])) == "forge";
    let java_major = crate::java189::effective(&profile, Path::new(&instance));

    let mut extra_ids = Map::new();
    for row in &rows {
        if let Some(pin) = crate::registry::extra_pin(&row.id, seed.replay) {
            extra_ids.insert(row.id.clone(), json!(pin.forge_mod_id));
        }
    }
    let mut seeds = Map::new();
    for (id, name, body) in crate::registry::seed_configs() {
        seeds.insert(id.into(), json!({ "name": name, "body": body }));
    }
    let verify = settings["verifyFilesOnLaunch"].as_bool().unwrap_or(false);
    let core_ask = json!({
        "instance": instance,
        "dataDir": data_raw,
        "userDir": user_dir,
        "codeBase": code_base,
        "profile": { "name": profile["name"], "gameVersion": profile["gameVersion"], "modLoader": profile["modLoader"], "javaMajor": java_major },
        "registry": rows.iter().map(|r| r.to_value()).collect::<Vec<_>>(),
        "validationErrors": crate::registry::validate(&rows),
        "perfModsOff": false,
        // ReplayMod was Java 8 only: FML's ASM 5.0.3 wrote its interface lambdas as plain Methodrefs.
        // The modern-java jar now carries ASM 5.2, so nothing is skipped on Java 21.
        "extraJavaSkip": false,
        "extraModIds": extra_ids,
        "seedConfigs": seeds,
        "moreCullingId": crate::registry::MORE_CULLING_ID,
        "verifyAll": verify,
    });
    json!({
        "ok": true,
        "dataDir": data_dir,
        "dataDirAbs": data_abs,
        "gameRoot": PathBuf::from(&data_abs).join("minecraft").display().to_string(),
        "instance": instance,
        "bundledRoot": bundled_mods_root(&user_dir, &code_base),
        "sharedRoot": shared_minecraft_dir(),
        "fullCheck": verify,
        "gold": crate::meinfo::theme_gold(app),
        "baseUrl": base_url,
        "forge": forge,
        "optifine": {
            "accepted": settings["optifineAutoDownloadAccepted"].as_bool().unwrap_or(false),
            "manifestUrl": if forge && !base_url.is_empty() { format!("{base_url}/optifine/{}", optifine_safe(&game_version)) } else { String::new() },
        },
        "coreModsAsk": core_ask,
        "profileId": profile["id"],
    })
}

/// The deploy's descriptor fields into the registry, its lines to the progress and mod-loader.log,
/// and its error (a required core mod failed) as the launch's failure.
pub fn apply_core_answer(app: &AppHandle, answer: &Value, log: &dyn Fn(&str)) -> Result<(), String> {
    let hub = app.state::<crate::state::StateHub>();
    let updates = answer["updates"].as_array().cloned().unwrap_or_default();
    if !updates.is_empty() {
        let mut rows = crate::registry::parse_list(&hub.get(&["coreMods"]).unwrap_or(Value::Null));
        for update in &updates {
            let id = text(&update["id"]);
            for row in rows.iter_mut().filter(|r| r.id == id) {
                row.resolved_version = text(&update["resolvedVersion"]);
                row.checksum = text(&update["checksum"]);
                row.checksum_algorithm = text(&update["checksumAlgorithm"]);
                row.file_size_bytes = update["fileSizeBytes"].as_i64().unwrap_or(0);
                row.cache_path = text(&update["cachePath"]);
                row.install_path = text(&update["installPath"]);
            }
        }
        let save = crate::actions::set_many(app, vec![(vec!["coreMods".to_string()], crate::registry::rows_value(&rows))]);
        if let Err(e) = tauri::async_runtime::block_on(save) {
            crate::slog!("[facts] core-mod fields not saved: {e}");
        }
    }
    for line in answer["log"].as_array().into_iter().flatten() {
        log(&line_text(line));
    }
    let loader_lines: Vec<String> = answer["modLoaderLog"].as_array().into_iter().flatten().map(line_text).collect();
    let data_dir = hub.get(&["settings", "dataDirectory"]).map(|v| text(&v)).unwrap_or_default();
    crate::bsession::launcher_log(&data_dir, "mod-loader.log", &loader_lines);
    let error = text(&answer["error"]);
    if error.trim().is_empty() { Ok(()) } else { Err(error) }
}

/// A string as is, anything else as its JSON text.
fn line_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_paths_read_like_java() {
        assert_eq!(safe_name("Imported Lunar Profile #1"), "Imported_Lunar_Profile_1");
        assert_eq!(safe_name("a  /b"), "a_b");
        assert_eq!(optifine_safe("1.8.9 x/"), "1.8.9_x_");
        assert_eq!(normalize_loader("NeoForge"), "neoforge");
        assert_eq!(normalize_loader("Forge"), "forge");
        assert_eq!(normalize_loader(""), "vanilla");
        if cfg!(windows) {
            assert_eq!(java_path("C:/sc/data/"), "C:\\sc\\data");
            assert_eq!(java_path("C:\\"), "C:\\");
            assert_eq!(absolute("C:/sc/./data/../d2", Path::new("C:\\x")), "C:\\sc\\d2");
        }
    }

    #[test]
    fn the_active_profile_falls_back_to_the_first() {
        let state = json!({ "activeProfileId": "zz", "profiles": [{ "id": "a" }, { "id": "b" }] });
        assert_eq!(active_profile(&state).unwrap()["id"], "a");
        let state = json!({ "activeProfileId": "b", "profiles": [{ "id": "a" }, { "id": "b" }] });
        assert_eq!(active_profile(&state).unwrap()["id"], "b");
        assert!(active_profile(&json!({ "profiles": [] })).is_none());
    }
}
