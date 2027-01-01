//! The Profiles page's own actions: `profiles.data`, `profiles.icons`, `profiles.select`, `profiles.save`,
//! `profiles.create`, `profiles.delete`, `profiles.setIcon`, `profiles.clearIcon`, `profiles.openFolder`,
//! `profiles.openModsFolder`.
//!
//! The mods half of the page is profmods.rs; after a change the mods are rescanned there. For `profiles.data`
//! the Mojang version list is refreshed in the background (`manifest_refresh`) and the page gets a
//! `profiles.versions` push when it changed.
//!
//! The profile list is written as ONE change of the whole `profiles` array plus `activeProfileId`.

use crate::state::StateHub;
use base64::Engine;
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

/// The version a new profile starts on.
pub(crate) const CLIENT_VERSION: &str = "1.8.9";
/// The loaders the page offers.
const LOADERS: [&str; 3] = ["Forge", "Fabric", "Vanilla"];
/// The versions Forge can be installed for, newest first.
pub(crate) const FORGE_VERSIONS: [&str; 3] = ["1.20.1", "1.12.2", "1.8.9"];
/// Dev-only Forge ports: not yet ready for players, and the installer does not carry their Sour jars. Offered (and
/// named in the version notes) only to a developer account or where `~/.sourclient/dev-features.txt` names the
/// version - the same gate as `DEV_FABRIC_VERSIONS`. `version.rs` can still install them.
pub(crate) const DEV_FORGE_VERSIONS: [&str; 2] = ["1.20.1", "1.12.2"];

/// `FORGE_VERSIONS` without each dev-only one the active account or this machine may not use.
pub(crate) fn forge_versions(state: &Value) -> Vec<&'static str> {
    if cfg!(test) {
        return forge_versions_with(|_| false);
    }
    let uuid = crate::accounts::active_account(&state["accounts"], &text(&state["activeAccountId"])).map(|a| text(&a["uuid"])).unwrap_or_default();
    forge_versions_with(|v| crate::meinfo::beta_allows(&uuid, v) || crate::registry::dev_feature(&crate::install::user_home(), v))
}

fn forge_versions_with(dev: impl Fn(&str) -> bool) -> Vec<&'static str> {
    FORGE_VERSIONS.iter().copied().filter(|v| !DEV_FORGE_VERSIONS.contains(v) || dev(v)).collect()
}
/// The versions Fabric can be installed for.
pub(crate) const FABRIC_VERSIONS: [&str; 1] = ["1.21.11"];
/// Beta Fabric versions: offered only to an account the backend let in (`meinfo::beta_allows`), or where `~/.sourclient/dev-features.txt` has a line
/// naming the version. `version.rs` can install them; only the picker hides them.
pub(crate) const DEV_FABRIC_VERSIONS: [&str; 1] = ["26.3"];

/// Not a game version but a beta FEATURE: the 1.8.9 Vulkan Renderer setting, shown in game only to
/// an account on this beta list (or owner/developer/admin). Kept on the same backend list as the versions, so the
/// admin page's Beta Versions card gives it out the same way. Its backend "jar" is the Vulkan library itself, handed to
/// the game as `<instance>/sourclient/vulkan-beta.jar` (`betajar::export_vulkan_beta`).
pub(crate) const VULKAN_189_BETA: &str = "1.8.9-vulkan";
/// The 1.21.11 beta: 1.21.11 itself is public, so its testers have their own list. They launch 1.21.11 with
/// the backend's beta jar in place of the installer's (`betajar::ensure_modern_beta`).
pub(crate) const MODERN_BETA: &str = "1.21.11-beta";

/// `FABRIC_VERSIONS`, plus each beta one the active account or this machine may use.
fn fabric_versions(state: &Value) -> Vec<&'static str> {
    // Tests never read the real home or the session's beta answers: either would change their answers.
    if cfg!(test) {
        return fabric_versions_with(|_| false);
    }
    let uuid = crate::accounts::active_account(&state["accounts"], &text(&state["activeAccountId"])).map(|a| text(&a["uuid"])).unwrap_or_default();
    fabric_versions_with(|v| crate::meinfo::beta_allows(&uuid, v) || crate::registry::dev_feature(&crate::install::user_home(), v))
}

fn fabric_versions_with(dev: impl Fn(&str) -> bool) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = FABRIC_VERSIONS.to_vec();
    out.extend(DEV_FABRIC_VERSIONS.iter().copied().filter(|v| dev(v)));
    out
}
/// Vanilla releases older than this are not offered.
const OLDEST_OFFERED_RELEASE_TIME: &str = "2014-09-02";
/// The largest profile icon accepted.
const ICON_MAX_BYTES: u64 = 256 * 1024;

const ACTIONS: [&str; 11] = [
    "profiles.data",
    "profiles.icons",
    "profiles.select",
    "profiles.save",
    "profiles.create",
    "profiles.delete",
    "profiles.setIcon",
    "profiles.clearIcon",
    "profiles.openFolder",
    "profiles.openModsFolder",
    "profiles.openLogsFolder",
];

pub fn enabled() -> bool {
    std::env::var("SOUR_RUST_PROFILES").map(|v| v == "1").unwrap_or(false)
}

/// What an action did: its answer, the state it leaves (when it changed any), what should start after.
#[derive(Debug, Default)]
pub(crate) struct Outcome {
    pub reply: Value,
    /// `(profiles, activeProfileId)` when either changed.
    pub state: Option<(Value, String)>,
    pub rescan_mods: bool,
    pub refresh_versions: bool,
    /// A folder to open (`profiles.openFolder` / `openModsFolder`).
    pub open: Option<PathBuf>,
    /// A file to show selected in Explorer (`profiles.openLogsFolder`: the newest game log, so a player sending it
    /// to support does not have to guess between `latest.log` and the `launcher-<stamp>.log` that holds everything).
    pub reveal: Option<PathBuf>,
    /// `profiles.delete`: the removed profile's folder, for `handle` to send to the Recycle Bin. None when another
    /// profile still maps to the same folder (names that differ only in characters `safe` drops).
    pub trash: Option<PathBuf>,
    /// A toast beside the answer.
    pub notice: Option<String>,
}

pub async fn handle(app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    if !enabled() || !ACTIONS.contains(&action) {
        return None;
    }
    let state = app.state::<StateHub>().get(&[]).unwrap_or(Value::Null);
    if !state.is_object() {
        return Some(Err("500: state.json not loaded yet".into()));
    }
    if action == "profiles.delete" {
        let profiles = state["profiles"].as_array().cloned().unwrap_or_default();
        if let Some(i) = active_index(&profiles, &text(&state["activeProfileId"])) {
            let folder = instance_path(&text(&state["settings"]["dataDirectory"]), &profiles[i]);
            if crate::play::instance_in_use(&folder) {
                return Some(Ok(json!({ "error": "Close the game this profile is running first." }).to_string()));
            }
        }
    }
    let out = run(action, request, &state, &new_uuid);
    if let Some((profiles, active)) = out.state.clone() {
        let changes = vec![(vec!["profiles".to_string()], profiles), (vec!["activeProfileId".to_string()], Value::from(active))];
        if let Err(e) = crate::actions::set_many(app, changes).await {
            return Some(Err(e));
        }
    }
    if let Some(message) = &out.notice {
        app.state::<crate::PushQueue>().push(app, json!({ "type": "toast", "message": message }));
    }
    if let Some(file) = &out.reveal {
        if let Err(e) = crate::shots::reveal(file) {
            app.state::<crate::PushQueue>().push(app, json!({ "type": "toast", "message": format!("Couldn’t open the folder: {e}") }));
        }
    }
    if let Some(dir) = &out.open {
        let message = fs::create_dir_all(dir).map_err(|e| java_io(&e, dir)).and_then(|_| open_folder(dir));
        if let Err(e) = message {
            app.state::<crate::PushQueue>().push(app, json!({ "type": "toast", "message": format!("Couldn’t open the folder: {e}") }));
        }
    }
    if let Some(folder) = out.trash.clone() {
        let keep = request["keepScreenshots"].as_bool().unwrap_or(true);
        let minecraft = Some(crate::install::vanilla_minecraft_dir());
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            if let Err(e) = trash_instance(&folder, keep, minecraft.as_deref()) {
                slog!("[profiles] delete {}: {e}", folder.display());
                app.state::<crate::PushQueue>().push(&app, json!({ "type": "toast", "message": e }));
            }
        });
    }
    if out.rescan_mods {
        crate::profmods::scan_later(app);
    }
    if out.refresh_versions {
        refresh_versions_later(app.clone());
    }
    Some(Ok(out.reply.to_string()))
}

/// Fetch the version manifest off the action (the page already has its answer), save `cachedVersions`, and push
/// `profiles.versions` when the list changed.
fn refresh_versions_later(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<StateHub>().get(&[]).unwrap_or(Value::Null);
        let now = now_ms();
        let refreshed = tauri::async_runtime::spawn_blocking(move || {
            manifest_refresh(&state, now, &|| crate::http::Client::new()?.get_text(VERSION_MANIFEST_URL))
        })
        .await;
        let (changes, changed) = refreshed.unwrap_or_else(|e| (vec![], {
            slog!("[profiles] version list refresh stopped: {e}");
            false
        }));
        if changed {
            let count = changes.iter().find(|(p, _)| p[0] == "cachedVersions").and_then(|(_, v)| v.as_array().map(|a| a.len()));
            slog!("[profiles] Mojang version list: {} entries", count.unwrap_or(0));
        }
        if let Err(e) = crate::actions::set_many(&app, changes).await {
            slog!("[profiles] could not save the version list: {e}");
        }
        // Beta access is pushed on its own (meinfo::remember_entitlements); this push is for the version list.
        if changed {
            push_versions(&app);
        }
    });
}

/// The `profiles.versions` push: the page redraws its loader/version menus from `data`.
pub(crate) fn push_versions(app: &AppHandle) {
    let state = app.state::<StateHub>().get(&[]).unwrap_or(Value::Null);
    let mut payload = data(&state);
    payload.insert("type".into(), json!("profiles.versions"));
    app.state::<crate::PushQueue>().push(app, Value::Object(payload));
}

/// Mojang's version manifest.
const VERSION_MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
/// How long a fetched version list is trusted.
const MANIFEST_TTL_MS: i64 = 6 * 60 * 60 * 1000;

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// The version-list refresh on a copy of the state: the patches to make, and whether the list changed
/// (what decides the page push). A failed fetch, an unreadable answer or an empty list
/// change nothing: last week's list beats a picker that empties itself because the wifi dropped. Inside the
/// six hours nothing is fetched at all.
pub(crate) fn manifest_refresh(state: &Value, now: i64, fetch: &dyn Fn() -> Result<String, String>) -> (Vec<(Vec<String>, Value)>, bool) {
    let cached = state["cachedVersions"].as_array().cloned().unwrap_or_default();
    let last = state["lastManifestRefresh"].as_i64().unwrap_or(0);
    if !cached.is_empty() && now - last < MANIFEST_TTL_MS {
        return (vec![], false);
    }
    let root: Value = match fetch().and_then(|body| serde_json::from_str::<Value>(&body).map_err(|e| e.to_string())) {
        Ok(v) if v.is_object() => v,
        Ok(_) => return (vec![], false),
        Err(e) => {
            slog!("[profiles] Mojang version list not fetched: {e}");
            return (vec![], false);
        }
    };
    // A missing key is "", any other value its text.
    let field = |e: &Value, k: &str| match &e[k] {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    let versions: Vec<Value> = root["versions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e.is_object())
        .map(|e| json!({ "id": field(e, "id"), "type": field(e, "type"), "releaseTime": field(e, "releaseTime"), "metadataUrl": field(e, "url") }))
        .collect();
    if versions.is_empty() {
        return (vec![], false);
    }
    let mut changes = vec![(vec!["lastManifestRefresh".to_string()], Value::from(now))];
    let same = cached.len() == versions.len() && cached.iter().zip(&versions).all(|(a, b)| a["id"] == b["id"]);
    if !same {
        changes.push((vec!["cachedVersions".to_string()], Value::Array(versions)));
    }
    (changes, !same)
}

#[cfg(windows)]
pub(crate) fn open_folder(dir: &Path) -> Result<(), String> {
    crate::shots::win::open(&dir.to_string_lossy())
}

#[cfg(not(windows))]
pub(crate) fn open_folder(dir: &Path) -> Result<(), String> {
    crate::unixdesk::open_folder(&dir.to_string_lossy())
}

/// The action itself, on a copy of the state: no Tauri, so the tests drive it.
pub(crate) fn run(action: &str, request: &Value, state: &Value, new_id: &dyn Fn() -> String) -> Outcome {
    let mut profiles: Vec<Value> = state["profiles"].as_array().cloned().unwrap_or_default();
    let mut active_id = text(&state["activeProfileId"]);
    let data_dir = text(&state["settings"]["dataDirectory"]);
    let mut out = Outcome::default();
    let mut changed = false;
    let mut reply = Map::new();
    match action {
        "profiles.data" => {
            out.rescan_mods = true;
            out.refresh_versions = true;
        }
        "profiles.icons" => {
            let mut icons = Map::new();
            for p in &profiles {
                if let Some(icon) = icon_data_uri(&data_dir, p) {
                    icons.insert(text(&p["id"]), Value::from(icon));
                }
            }
            out.reply = json!({ "icons": icons });
            return out;
        }
        "profiles.select" => {
            let id = text_or(request, "id", "");
            if profiles.iter().any(|p| text(&p["id"]) == id) {
                active_id = id;
                changed = true;
            }
            out.rescan_mods = true;
        }
        "profiles.save" => {
            if let Some(i) = active_index(&profiles, &active_id) {
                let folder = instance_path(&data_dir, &profiles[i]);
                let note = save(&mut profiles, i, request, state, &data_dir);
                if folder.is_dir() && !same_path(&folder, &instance_path(&data_dir, &profiles[i])) {
                    if let Some(p) = profiles.iter().find(|p| same_path(&instance_path(&data_dir, p), &folder)) {
                        out.notice = Some(format!("Both profiles used one folder. Its worlds and mods stay with “{}”.", profile_name(p)));
                    }
                }
                active_id = text(&profiles[i]["id"]);
                changed = true;
                if let Some(note) = note {
                    reply.insert("error".into(), Value::from(note));
                }
            }
            out.rescan_mods = true;
        }
        "profiles.create" => {
            // Never another profile's name: the folder comes from it, so two would share their worlds and mods.
            let wanted = java_trim(&text(&request["name"])).to_string();
            let name = free_import_name("", if wanted.is_empty() { "New Profile" } else { &wanted }, &profiles);
            let mut profile = new_profile(&new_id(), &name);
            // Settings > Game > Default memory: the -Xmx a new profile starts with (the 1 GB floor stays).
            profile["maxRamMb"] = Value::from(crate::settings::default_ram_mb(&state["settings"]));
            active_id = text(&profile["id"]);
            profiles.push(profile);
            changed = true;
            out.rescan_mods = true;
        }
        "profiles.delete" => {
            out.rescan_mods = true;
            match active_index(&profiles, &active_id) {
                Some(i) if profiles.len() > 1 => {
                    let removed = text(&profiles[i]["id"]);
                    let folder = instance_path(&data_dir, &profiles[i]);
                    profiles.retain(|p| text(&p["id"]) != removed);
                    let shared = profiles.iter().any(|p| lower_path(&instance_path(&data_dir, p)) == lower_path(&folder));
                    if !data_dir.is_empty() && !shared {
                        out.trash = Some(folder);
                    }
                    if active_id == removed {
                        active_id = text(&profiles[0]["id"]);
                    }
                    changed = true;
                }
                _ => {
                    reply.insert("error".into(), Value::from("This is your only profile. Create another one first."));
                }
            }
        }
        "profiles.setIcon" => {
            let id = text_or(request, "id", "");
            let Some(p) = profiles.iter().find(|p| text(&p["id"]) == id) else {
                out.reply = json!({ "error": "That profile no longer exists." });
                return out;
            };
            let raw = text_or(request, "data", "");
            let error = match base64::engine::general_purpose::STANDARD.decode(raw.as_bytes()) {
                Err(_) => Some("Couldn’t save the picture."),
                Ok(png) if png.len() < 8 || png.len() as u64 > ICON_MAX_BYTES || png[0] != 0x89 || png[1] != b'P' => Some("That picture couldn’t be used."),
                Ok(png) => {
                    let file = icon_path(&data_dir, p);
                    let wrote = file.parent().map(fs::create_dir_all).unwrap_or(Ok(())).and_then(|_| fs::write(&file, &png));
                    wrote.err().map(|_| "Couldn’t save the picture.")
                }
            };
            if let Some(e) = error {
                out.reply = json!({ "error": e });
                return out;
            }
        }
        "profiles.clearIcon" => {
            let id = text_or(request, "id", "");
            if let Some(p) = profiles.iter().find(|p| text(&p["id"]) == id) {
                let _ = fs::remove_file(icon_path(&data_dir, p));
            }
        }
        "profiles.openFolder" | "profiles.openModsFolder" => {
            if let Some(i) = active_index(&profiles, &active_id) {
                let dir = instance_path(&data_dir, &profiles[i]);
                out.open = Some(if action == "profiles.openModsFolder" { dir.join("mods") } else { dir });
            }
            out.reply = json!({ "ok": true });
            return out;
        }
        "profiles.openLogsFolder" => {
            if let Some(i) = active_index(&profiles, &active_id) {
                let logs = instance_path(&data_dir, &profiles[i]).join("logs");
                // A launch that stops before the game starts writes no game log: its reason is in the launcher's own
                // log. `launcher: true` (the failed-launch toast) goes straight there.
                let game_log = if request["launcher"].as_bool() == Some(true) { None } else { newest_log(&logs) };
                match game_log.or_else(|| crate::log::marked().map(|(path, _)| path)) {
                    Some(file) => out.reveal = Some(file),
                    None => out.open = Some(logs),
                }
            }
            out.reply = json!({ "ok": true });
            return out;
        }
        _ => {}
    }
    let mut after = state.clone();
    after["profiles"] = Value::from(profiles.clone());
    after["activeProfileId"] = Value::from(active_id.clone());
    for (k, v) in data(&after) {
        reply.insert(k, v);
    }
    out.reply = Value::Object(reply);
    if changed {
        out.state = Some((Value::from(profiles), active_id));
    }
    out
}

/// `profiles.save` on `profiles[i]`. Returns the note shown to the player, if any.
fn save(profiles: &mut [Value], i: usize, request: &Value, state: &Value, data_dir: &str) -> Option<String> {
    let mut note: Option<String> = None;
    let name = java_trim(&text(&request["name"])).to_string();
    let new_name = if name.is_empty() { "New Profile".to_string() } else { name };
    let old_name = profile_name(&profiles[i]);
    if new_name != old_name {
        let others: Vec<PathBuf> = profiles.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, p)| instance_path(data_dir, p)).collect();
        match move_for_rename(data_dir, &old_name, &new_name, &others) {
            Ok(true) => {
                profiles[i]["name"] = Value::from(new_name.clone());
                // Never played = just made as "New Profile": hours under that name are an earlier profile's
                if profiles[i]["lastPlayedAt"].as_i64().unwrap_or(0) > 0 && !profiles.iter().any(|p| profile_name(p) == old_name) {
                    crate::playtime::rename_profile(data_dir, &old_name, &new_name);
                }
            }
            Ok(false) => {
                note = Some(format!("Another profile already uses the name \"{new_name}\" or its folder. Pick another name."))
            }
            Err(e) if e == GAME_OPEN => note = Some(e),
            Err(e) => note = Some(format!("The name wasn’t changed because the profile’s folder couldn’t be renamed. Close anything that uses it and try again. ({e})")),
        }
    }
    let loader = text(&request["loader"]);
    if !java_blank(&loader) {
        profiles[i]["modLoader"] = Value::from(loader);
    }
    let mut version = text(&request["version"]);
    if !java_blank(&version) {
        let loader = profile_loader(&profiles[i]);
        let allowed = versions_for(state, &loader);
        if !allowed.is_empty() && !allowed.contains(&version) {
            let fallback = if allowed.iter().any(|v| v == CLIENT_VERSION) { CLIENT_VERSION.to_string() } else { allowed[0].clone() };
            let prefix = note.map(|n| format!("{n} ")).unwrap_or_default();
            note = Some(format!("{prefix}{loader} doesn’t run {version} \u{2014} kept this profile on {fallback}."));
            version = fallback;
        }
        let before = profile_version(&profiles[i]);
        if !java_blank(&before) && before != version {
            // Key binds and the pack list are stored differently by 1.8.9 and 1.13+: convert them.
            let instance = instance_path(data_dir, &profiles[i]);
            if let Err(e) = crate::importconv::convert_instance_options(&instance, &version) {
                let prefix = note.map(|n| format!("{n} ")).unwrap_or_default();
                note = Some(format!("{prefix}Your key binds couldn’t be converted to {version} ({e})."));
            }
        }
        profiles[i]["gameVersion"] = Value::from(version);
    }
    // "Copy keybinds" in the New profile dialog: the profile to copy them from.
    if let Some(from) = profiles.iter().find(|p| p["id"].is_string() && p["id"] == request["keysFrom"]) {
        if let Err(e) = crate::importconv::stage_keys(&instance_path(data_dir, from), &instance_path(data_dir, &profiles[i])) {
            let prefix = note.map(|n| format!("{n} ")).unwrap_or_default();
            note = Some(format!("{prefix}The keybinds couldn’t be copied ({e})."));
        }
    }
    let ram = snap_ram(number(&request["ramMb"], max_ram(&profiles[i])));
    profiles[i]["minRamMb"] = Value::from(ram);
    profiles[i]["maxRamMb"] = Value::from(ram);
    profiles[i]["fullscreen"] = Value::from(request["fullscreen"] == Value::Bool(true));
    profiles[i]["extraJavaArgs"] = Value::from(java_trim(&text(&request["jvmArgs"])).to_string());
    if request.get("gcCapMb").is_some() {
        // "Clean up memory at" (1.21.11's ZGC only): 0 = automatic (5/6 of Memory, at most 1.5 GB), stored only when set.
        let cap = number(&request["gcCapMb"], 0).max(0);
        let p = profiles[i].as_object_mut().expect("a profile is an object");
        if cap > 0 {
            p.insert("gcCapMb".into(), Value::from(cap));
        } else {
            p.remove("gcCapMb");
        }
    }
    if request.get("javaMajor").is_some() {
        let j = number(&request["javaMajor"], 0);
        let j = if crate::java189::applies(&profiles[i]) {
            // 1.8.9: the switch is Java 21 on/off, stored only where it differs from the default
            // (Java 21, or Java 8 while the profile has its own mods) - so a mod added later still moves it.
            let instance = instance_dir(data_dir, &profile_name(&profiles[i]));
            crate::java189::stored_for_switch(j == 17 || j == 21 || j == 25, &instance).unwrap_or(0)
        } else if j == 17 {
            21
        } else if j == 25 || j == 21 {
            j
        } else {
            0
        };
        let p = profiles[i].as_object_mut().expect("a profile is an object");
        // javaMajor is stored only when it is set.
        if j > 0 {
            p.insert("javaMajor".into(), Value::from(j));
        } else {
            p.remove("javaMajor");
        }
    }
    note
}

const GAME_OPEN: &str = "Close the game before you rename this profile.";

/// Ok(false) = the new name's folder belongs to another profile (`others`), also when it isn't on disk yet. A folder no
/// profile uses is kept beside it as `<name>_old`: refusing there meant a profile could never get an earlier name back.
/// A folder another profile also uses stays where it is.
fn move_for_rename(data_dir: &str, old: &str, new: &str, others: &[PathBuf]) -> Result<bool, String> {
    let base = Path::new(data_dir).join("instances");
    let from = base.join(crate::launch::safe(old));
    let to = base.join(crate::launch::safe(new));
    // WindowsPath.equals ignores case.
    if same_path(&from, &to) {
        return Ok(true);
    }
    // On a Mac "PvP" and "pvp" are the same folder: that is this profile's own, not one in the way.
    let own = same_dir(&from, &to);
    if !own && others.iter().any(|o| same_path(o, &to) || same_dir(o, &to)) {
        return Ok(false);
    }
    if !from.is_dir() || others.iter().any(|o| same_path(o, &from)) {
        return Ok(true);
    }
    if crate::play::instance_in_use(&from) {
        return Err(GAME_OPEN.into());
    }
    let mut aside = None;
    if to.exists() && !own {
        if crate::play::instance_in_use(&to) {
            return Err(GAME_OPEN.into());
        }
        let name = crate::launch::safe(new);
        let free = (1..).map(|n| base.join(if n == 1 { format!("{name}_old") } else { format!("{name}_old_{n}") }));
        let kept = free.into_iter().find(|p| !p.exists() && !others.iter().any(|o| same_path(o, p))).expect("an unused name");
        move_logged(&to, &kept)?;
        aside = Some(kept);
    }
    if let Err(e) = move_logged(&from, &to) {
        if let Some(kept) = aside {
            let _ = move_logged(&kept, &to);
        }
        return Err(e);
    }
    Ok(true)
}

fn move_logged(from: &Path, to: &Path) -> Result<(), String> {
    let done = fs::rename(from, to).map_err(|e| io_reason(&e));
    let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    crate::log::line(&format!("profile folder {} -> {}: {}", name(from), name(to), done.as_ref().err().map_or("moved", |e| e.as_str())));
    done
}

/// Two spellings of one folder on disk. Windows needs no look: `same_path` ignores case there.
fn same_dir(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        matches!((fs::metadata(a), fs::metadata(b)), (Ok(x), Ok(y)) if (x.dev(), x.ino()) == (y.dev(), y.ino()))
    }
    #[cfg(not(unix))]
    {
        same_path(a, b)
    }
}

fn same_path(a: &Path, b: &Path) -> bool {
    if cfg!(windows) {
        a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
    } else {
        a == b
    }
}

/// An io::Error's text: the OS's sentence, without Rust's "(os error N)".
fn io_reason(e: &std::io::Error) -> String {
    let t = e.to_string();
    match t.rfind(" (os error ") {
        Some(i) => t[..i].to_string(),
        None => t,
    }
}

fn java_io(e: &std::io::Error, path: &Path) -> String {
    format!("{}: {}", path.display(), io_reason(e))
}

/// A new profile with every field at its default, as state.json stores it.
pub(crate) fn new_profile(id: &str, name: &str) -> Value {
    json!({
        "id": id, "name": name, "gameVersion": CLIENT_VERSION, "modLoader": suggest_loader(CLIENT_VERSION),
        "minRamMb": 1024, "maxRamMb": 4096, "fullscreen": false, "javaPath": "java", "modpackId": "",
        "extraJavaArgs": "", "performancePreset": "Balanced", "lastPlayedAt": 0, "notes": "",
        "preferredAccountId": "", "customGameDirectory": "", "autoConnectServer": "", "windowResolution": "Auto",
        "customBuildId": "",
    })
}

fn suggest_loader(version: &str) -> &'static str {
    if version.starts_with("1.8") {
        "Forge"
    } else {
        "Vanilla"
    }
}

fn instance_dir(data_dir: &str, name: &str) -> PathBuf {
    Path::new(&crate::launch::jpath(data_dir)).join("instances").join(crate::launch::safe(name))
}

/// The "Run on Java 21" switch as the page shows it: on 1.8.9 what the next launch really uses (21 or 0).
fn java_shown(data_dir: &str, p: &Value) -> i64 {
    if crate::java189::applies(p) {
        crate::java189::effective(p, &instance_dir(data_dir, &profile_name(p)))
    } else {
        number(&p["javaMajor"], 0)
    }
}

/// How many of the player's own mods a 1.8.9 profile holds (the page says why it starts on Java 8).
fn java189_own_mods(data_dir: &str, p: &Value) -> usize {
    if crate::java189::applies(p) { crate::java189::own_mods(&instance_dir(data_dir, &profile_name(p))).len() } else { 0 }
}

/// The `profiles.data` answer for this state.
pub(crate) fn data(state: &Value) -> Map<String, Value> {
    let profiles: Vec<Value> = state["profiles"].as_array().cloned().unwrap_or_default();
    let data_dir = text(&state["settings"]["dataDirectory"]);
    let active = active_index(&profiles, &text(&state["activeProfileId"])).map(|i| &profiles[i]);
    let mut out = Map::new();
    let rows: Vec<Value> = profiles
        .iter()
        .map(|p| {
            let mut row = json!({
                "id": text(&p["id"]), "name": profile_name(p), "version": profile_version(p), "loader": profile_loader(p),
                "active": active.map(|a| text(&a["id"]) == text(&p["id"])).unwrap_or(false),
            });
            if let Some(icon) = icon_data_uri(&data_dir, p) {
                row["icon"] = Value::from(icon);
            }
            row
        })
        .collect();
    out.insert("profiles".into(), Value::from(rows));
    if let Some(a) = active {
        out.insert(
            "selected".into(),
            json!({
                "id": text(&a["id"]), "name": profile_name(a), "version": profile_version(a), "loader": profile_loader(a),
                "ramMb": max_ram(a), "fullscreen": a["fullscreen"] == Value::Bool(true), "jvmArgs": text(&a["extraJavaArgs"]),
                "javaMajor": java_shown(&data_dir, a),
                "ownMods": java189_own_mods(&data_dir, a),
                "gcCapMb": a["gcCapMb"].as_i64().unwrap_or(0),
            }),
        );
    }
    let mut by_loader: Vec<(&str, Vec<String>)> = vec![];
    for loader in LOADERS {
        let legal = versions_for(state, loader);
        let mut menu: Vec<String> = picker_versions(state, loader).iter().filter(|v| legal.contains(v)).cloned().collect();
        for held in &profiles {
            let v = profile_version(held);
            if normalize_loader(&profile_loader(held)) == normalize_loader(loader) && !java_blank(&v) && !menu.contains(&v) {
                menu.push(v);
            }
        }
        by_loader.push((loader, menu));
    }
    let offered: Vec<String> = active
        .and_then(|a| by_loader.iter().find(|(l, _)| normalize_loader(l) == normalize_loader(&profile_loader(a))))
        .map(|(_, m)| m.clone())
        .unwrap_or_default();
    out.insert("versions".into(), json!(offered));
    let mut map = Map::new();
    for (l, m) in &by_loader {
        map.insert(l.to_string(), json!(m));
    }
    out.insert("versionsByLoader".into(), Value::Object(map));
    out.insert("versionLocked".into(), Value::from(offered.len() < 2));
    out.insert("versionNote".into(), Value::from(version_note(&forge_versions(state))));
    let loaders: Vec<&str> = by_loader
        .iter()
        .filter(|(l, m)| !m.is_empty() || active.map(|a| profile_loader(a).eq_ignore_ascii_case(l)).unwrap_or(false))
        .map(|(l, _)| *l)
        .collect();
    out.insert("loaders".into(), json!(loaders));
    out.insert("ramMin".into(), Value::from(1024));
    out.insert("ramMax".into(), Value::from(32768));
    // The PC's real RAM. The page used to show ramMax (the slider's fixed 32 GB cap) as "Your PC has 32 GB" on every
    // PC. 0 = unknown, and the page then says nothing about it.
    out.insert("systemRamMb".into(), Value::from(crate::launch::total_ram_mb()));
    out.insert("ramStep".into(), Value::from(256));
    out.insert("canDelete".into(), Value::from(profiles.len() > 1));
    out
}

/// The note under the version picker: which versions Forge and Fabric run on.
fn version_note(forge_versions: &[&str]) -> String {
    let one = forge_versions.len() == 1;
    let forge = format!(
        "Forge runs on {}{} \u{2014} {} SourClient’s mod is built for. Switch the loader to Vanilla to pick another version.",
        forge_versions.join(", "),
        if one { " only" } else { "" },
        if one { "that is the version" } else { "those are the versions" }
    );
    let fabric = format!("Fabric runs on {}{}", FABRIC_VERSIONS.join(", "), if FABRIC_VERSIONS.len() == 1 { " only." } else { "." });
    format!("{forge} {fabric}")
}

/// A loader name, normalised to its lower-case id.
pub(crate) fn normalize_loader(value: &str) -> &'static str {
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

/// The versions the picker offers for a modded loader (none for vanilla).
fn picker_versions(state: &Value, loader: &str) -> Vec<String> {
    match normalize_loader(loader) {
        "forge" => vec![CLIENT_VERSION.to_string()],
        "fabric" => fabric_versions(state).iter().map(|v| v.to_string()).collect(),
        _ => vec![],
    }
}

/// Every version a loader may use. The beta Fabric versions (`DEV_FABRIC_VERSIONS`) are gated in
/// `fabric_versions`, the dev-only Forge ports (`DEV_FORGE_VERSIONS`) in `forge_versions`.
fn versions_for(state: &Value, loader: &str) -> Vec<String> {
    match normalize_loader(loader) {
        "fabric" => return fabric_versions(state).iter().map(|v| v.to_string()).collect(),
        "vanilla" => {}
        _ => return forge_versions(state).iter().map(|v| v.to_string()).collect(),
    }
    let mut offered: Vec<String> = vec![];
    for e in state["cachedVersions"].as_array().into_iter().flatten() {
        let id = text(&e["id"]);
        if text(&e["type"]) != "release" || java_blank(&id) || text(&e["releaseTime"]).as_str() < OLDEST_OFFERED_RELEASE_TIME {
            continue;
        }
        offered.push(id);
    }
    for v in FORGE_VERSIONS.iter().chain(FABRIC_VERSIONS.iter()) {
        if !offered.iter().any(|o| o == v) {
            offered.push(v.to_string());
        }
    }
    let mut seen = std::collections::HashSet::new();
    offered.retain(|v| seen.insert(v.clone()));
    offered
}

/// The log a player should send: the newest `launcher-*.log` (the game's whole stdout + stderr, run.rs `start`),
/// else `latest.log`, else nothing (a profile that never ran). Newest by modified time, not by name, so a clock
/// change or a hand-copied file cannot pick an old one.
pub(crate) fn newest_log(logs: &Path) -> Option<PathBuf> {
    let newest = fs::read_dir(logs).ok()?.flatten().filter_map(|e| {
        let name = e.file_name().to_string_lossy().to_string();
        if !(name.starts_with("launcher-") && name.ends_with(".log")) {
            return None;
        }
        let modified = e.metadata().ok()?.modified().ok()?;
        Some((modified, e.path()))
    }).max_by_key(|(t, _)| *t).map(|(_, p)| p);
    newest.or_else(|| Some(logs.join("latest.log")).filter(|p| p.is_file()))
}

/// The active profile: the active id, else the first profile.
fn active_index(profiles: &[Value], active_id: &str) -> Option<usize> {
    profiles.iter().position(|p| text(&p["id"]) == active_id).or(if profiles.is_empty() { None } else { Some(0) })
}

/// The instance's own folders, the shared-folder links (their lines to launch.log), then `sourclient/...` unless
/// the folder vanished under us (a rename mid-way).
pub(crate) fn ensure_base_folders(data_dir: &str, profile: &Value) -> Result<PathBuf, String> {
    let base = instance_path(data_dir, profile);
    for sub in ["mods", "mods-disabled", "logs", "crash-reports", "screenshots"] {
        let dir = base.join(sub);
        fs::create_dir_all(&dir).map_err(|e| java_io(&e, &dir))?;
    }
    let lines = crate::shared::ensure_all(&base, Path::new(&crate::lfacts::shared_minecraft_dir()), now_ms());
    crate::bsession::launcher_log(data_dir, "launch.log", &lines);
    if !base.is_dir() {
        return Ok(base);
    }
    for sub in [&["sourclient"][..], &["sourclient", "core-mods", "managed"], &["sourclient", "cosmetics"]] {
        let dir = sub.iter().fold(base.clone(), |p, s| p.join(s));
        fs::create_dir_all(&dir).map_err(|e| java_io(&e, &dir))?;
    }
    Ok(base)
}

/// The import's name, moved on to "name 2", "name 3"... until it is free: no profile has it, no profile's folder
/// has its folder name (`safe` folds "A B" and "A_B" together), and no folder of that name is on disk. Before
/// this an import named like an existing profile (typed by hand, or a leftover `Imported_Lunar_Profile_1` folder
/// whose profile had gone) was made in THAT profile's folder and copied options.txt, optionsof.txt, servers.dat
/// and the HUD layout over it - a player's profile "wiped by an import".
pub(crate) fn free_import_name(data_dir: &str, name: &str, profiles: &[Value]) -> String {
    let folder = |n: &str| crate::launch::safe(n).to_lowercase();
    let names: Vec<String> = profiles.iter().map(|p| profile_name(p).trim().to_lowercase()).collect();
    let folders: Vec<String> = profiles.iter().map(|p| folder(&profile_name(p))).collect();
    let free = |n: &str| {
        !names.contains(&n.trim().to_lowercase())
            && !folders.contains(&folder(n))
            && (data_dir.trim().is_empty() || !instance_dir(data_dir, n).exists())
    };
    if free(name) {
        return name.to_string();
    }
    (2..10_000).map(|i| format!("{name} {i}")).find(|n| free(n)).unwrap_or_else(|| format!("{name} {}", now_ms()))
}

/// An import's new profile: a fresh 1.8.9 profile, made active and saved, its folders made; the answer carries
/// the instance for the copy that follows.
/// The version and loader an import makes its profile on: `wanted` when it is one Sour ships and this account may
/// run (1.8.9 Forge, 1.21.11 Fabric, the 26.3 beta where allowed), else 1.8.9. The flag says `wanted` was refused.
pub(crate) fn import_target(state: &Value, wanted: &str) -> (String, &'static str, bool) {
    let w = wanted.trim();
    if w.is_empty() || w == CLIENT_VERSION {
        return (CLIENT_VERSION.into(), "Forge", false);
    }
    if fabric_versions(state).contains(&w) {
        return (w.into(), "Fabric", false);
    }
    (CLIENT_VERSION.into(), "Forge", true)
}

/// The versions an import may target, for the page: 1.8.9 first.
pub(crate) fn import_targets(state: &Value) -> Vec<String> {
    let mut out = vec![CLIENT_VERSION.to_string()];
    out.extend(fabric_versions(state).iter().map(|v| v.to_string()));
    out
}

/// `target`: the (version, loader) the import picked; None keeps `new_profile`'s 1.8.9 Forge (the modpack import).
pub(crate) async fn create_imported_profile(app: &AppHandle, name: &str, target: Option<(&str, &str)>) -> Result<Value, String> {
    let state = app.state::<StateHub>().get(&[]).unwrap_or(Value::Null);
    let mut profiles = state["profiles"].as_array().cloned().unwrap_or_default();
    let data_dir = text(&state["settings"]["dataDirectory"]);
    let name = free_import_name(&data_dir, name, &profiles);
    let mut profile = new_profile(&new_uuid(), &name);
    if let Some((version, loader)) = target {
        profile["gameVersion"] = json!(version);
        profile["modLoader"] = json!(loader);
    }
    profile["extraJavaArgs"] = json!("");
    let id = text(&profile["id"]);
    profiles.push(profile.clone());
    let changes = vec![(vec!["profiles".to_string()], Value::Array(profiles)), (vec!["activeProfileId".to_string()], Value::from(id))];
    crate::actions::set_many(app, changes).await?;
    let mut response = Map::new();
    let instance = match ensure_base_folders(&data_dir, &profile) {
        Ok(base) => base,
        Err(e) => {
            response.insert("importError".into(), json!(format!("Import failed: {e}")));
            instance_path(&data_dir, &profile)
        }
    };
    response.insert("importInstance".into(), json!(instance.display().to_string()));
    response.insert("importProfile".into(), json!(text(&profile["name"])));
    crate::profmods::scan_later(app);
    response.insert("ok".into(), json!(true));
    let after = app.state::<StateHub>().get(&[]).unwrap_or(Value::Null);
    response.extend(data(&after));
    Ok(Value::Object(response))
}

fn lower_path(p: &Path) -> String {
    p.to_string_lossy().to_lowercase()
}

/// A junction or symlink: removing it removes the link alone, never what it points at.
fn is_link(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    meta.file_type().is_symlink()
}

/// Take every link out of `dir` (instances junction `resourcepacks`, `saves`, `shaderpacks`... into the real
/// `.minecraft`), never walking into one. Errors when a link will not go: the folder must not be deleted then.
fn unlink_all(dir: &Path) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| java_io(&e, dir))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).map_err(|e| java_io(&e, &path))?;
        if is_link(&meta) {
            // A directory junction/symlink goes with remove_dir, a file symlink with remove_file.
            fs::remove_dir(&path).or_else(|_| fs::remove_file(&path)).map_err(|e| java_io(&e, &path))?;
        } else if meta.is_dir() {
            unlink_all(&path)?;
        }
    }
    Ok(())
}

/// Any link left anywhere under `dir` - the last check before the folder goes.
fn has_link(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else { return false };
    entries.flatten().any(|e| match fs::symlink_metadata(e.path()) {
        Ok(m) if is_link(&m) => true,
        Ok(m) if m.is_dir() => has_link(&e.path()),
        _ => false,
    })
}

/// Move the profile's own screenshots into `.minecraft\screenshots` (the Screenshots page already lists it),
/// renaming on a clash. Plain files only: a linked screenshots folder was unlinked, its pictures never left.
fn keep_screenshots(folder: &Path, minecraft: &Path) -> Result<usize, String> {
    let from = folder.join("screenshots");
    let Ok(entries) = fs::read_dir(&from) else { return Ok(0) };
    let to = minecraft.join("screenshots");
    let mut moved = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if !fs::symlink_metadata(&path).map(|m| m.is_file()).unwrap_or(false) {
            continue;
        }
        fs::create_dir_all(&to).map_err(|e| java_io(&e, &to))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let (stem, ext) = match name.rfind('.') {
            Some(i) if i > 0 => (name[..i].to_string(), name[i..].to_string()),
            _ => (name.clone(), String::new()),
        };
        let mut target = to.join(&name);
        let mut n = 2;
        while target.exists() {
            target = to.join(format!("{stem} ({n}){ext}"));
            n += 1;
        }
        if fs::rename(&path, &target).is_err() {
            fs::copy(&path, &target).map_err(|e| java_io(&e, &path))?;
            fs::remove_file(&path).map_err(|e| java_io(&e, &path))?;
        }
        moved += 1;
    }
    Ok(moved)
}

/// `profiles.delete`'s files: unlink the shared folders, keep the screenshots when asked, then the Recycle Bin.
/// Every refusal leaves the folder where it is and says why.
fn trash_instance(folder: &Path, keep: bool, minecraft: Option<&Path>) -> Result<(), String> {
    if !folder.is_dir() {
        return Ok(());
    }
    if fs::symlink_metadata(folder).map(|m| is_link(&m)).unwrap_or(true) {
        return Err("The profile was removed. Its folder is a link and was kept.".into());
    }
    unlink_all(folder).map_err(|e| format!("The profile was removed, but its folder was kept: {e}"))?;
    if has_link(folder) {
        return Err("The profile was removed. Its folder links elsewhere and was kept.".into());
    }
    if keep {
        if let Some(mc) = minecraft {
            keep_screenshots(folder, mc)
                .map_err(|e| format!("The profile was removed, but its folder was kept (screenshots couldn’t be moved: {e})."))?;
        }
    }
    recycle(folder)
}

#[cfg(windows)]
fn recycle(folder: &Path) -> Result<(), String> {
    crate::shots::win::com_init();
    crate::shots::win::recycle(&folder.to_string_lossy()).map_err(|e| match e {
        crate::shots::RecycleError::NoBin => "The profile was removed. The folder was kept because its drive has no Recycle Bin.".to_string(),
        crate::shots::RecycleError::Refused => {
            "The profile was removed. Windows couldn’t move its folder to the Recycle Bin. A file in it may be open.".to_string()
        }
    })
}

#[cfg(not(windows))]
fn recycle(folder: &Path) -> Result<(), String> {
    fs::remove_dir_all(folder).map_err(|e| java_io(&e, folder))
}

pub(crate) fn instance_path(data_dir: &str, profile: &Value) -> PathBuf {
    Path::new(data_dir).join("instances").join(crate::launch::safe(&profile_name(profile)))
}

fn icon_path(data_dir: &str, profile: &Value) -> PathBuf {
    instance_path(data_dir, profile).join("sourclient-icon.png")
}

fn icon_data_uri(data_dir: &str, profile: &Value) -> Option<String> {
    let file = icon_path(data_dir, profile);
    let meta = fs::metadata(&file).ok()?;
    if !meta.is_file() || meta.len() > ICON_MAX_BYTES {
        return None;
    }
    let bytes = fs::read(&file).ok()?;
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

/// A name can belong to two profiles (before 1.2.17 the New profile dialog allowed it); an id cannot.
pub(crate) fn by_id<'a>(state: &'a Value, id: &str) -> Option<&'a Value> {
    state["profiles"].as_array()?.iter().find(|p| !id.is_empty() && text(&p["id"]) == id)
}

/// `Profile.getName` / `getGameVersion` / `getModLoader` / `getMaxRamMb`.
pub(crate) fn profile_name(p: &Value) -> String {
    let n = text(&p["name"]);
    if java_blank(&n) {
        "New Profile".into()
    } else {
        n
    }
}

pub(crate) fn profile_version(p: &Value) -> String {
    let v = text(&p["gameVersion"]);
    if java_blank(&v) {
        CLIENT_VERSION.into()
    } else {
        v
    }
}

pub(crate) fn profile_loader(p: &Value) -> String {
    let l = text(&p["modLoader"]);
    if java_blank(&l) {
        "Vanilla".into()
    } else {
        l
    }
}

fn max_ram(p: &Value) -> i64 {
    let m = p["maxRamMb"].as_i64().unwrap_or(0);
    if m <= 0 {
        4096
    } else {
        m
    }
}

fn snap_ram(mb: i64) -> i64 {
    let clamped = mb.clamp(512, 32768);
    ((clamped / 256) * 256).max(512)
}

/// A number's integer value, else the text (trimmed) parsed as a double, else `fallback`.
fn number(value: &Value, fallback: i64) -> i64 {
    if let Some(n) = value.as_i64() {
        return n as i32 as i64;
    }
    if let Some(f) = value.as_f64() {
        return f as i32 as i64;
    }
    let t = match value {
        Value::String(s) => s.clone(),
        _ => return fallback,
    };
    let t = java_trim(&t);
    // Only "Infinity" and "NaN" are accepted as words; Rust's parser alone would also take "inf" / "nan" in any case.
    let word = t.trim_start_matches(['+', '-']);
    if word.chars().any(|c| c.is_ascii_alphabetic() && c != 'e' && c != 'E') && word != "Infinity" && word != "NaN" {
        return fallback;
    }
    t.parse::<f64>().map(|f| f as i32 as i64).unwrap_or(fallback)
}

/// A JSON value as text, "" for null; a whole float keeps its ".0".
fn text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) if n.is_f64() => {
            let f = n.as_f64().unwrap_or(0.0);
            if f.fract() == 0.0 && f.abs() < 1e7 {
                format!("{f:.1}")
            } else {
                f.to_string()
            }
        }
        other => other.to_string(),
    }
}

/// `key` as text, `fallback` when absent; an explicit null reads "null".
fn text_or(request: &Value, key: &str, fallback: &str) -> String {
    match request.get(key) {
        None => fallback.to_string(),
        Some(Value::Null) => "null".to_string(),
        Some(v) => text(v),
    }
}

/// Trim every char <= U+0020 off both ends.
fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// Blank: every char is whitespace, not counting the non-breaking spaces.
fn java_blank(s: &str) -> bool {
    s.chars().all(|c| {
        matches!(c, '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | '\u{1c}'..='\u{1f}')
            || (c.is_whitespace() && !matches!(c, '\u{a0}' | '\u{2007}' | '\u{202f}' | '\u{85}'))
    })
}

/// A random (v4) UUID in its usual lower-case hex form.
pub(crate) fn new_uuid() -> String {
    let mut b = [0u8; 16];
    #[cfg(windows)]
    {
        if let Ok(g) = unsafe { windows::Win32::System::Com::CoCreateGuid() } {
            b[..4].copy_from_slice(&g.data1.to_be_bytes());
            b[4..6].copy_from_slice(&g.data2.to_be_bytes());
            b[6..8].copy_from_slice(&g.data3.to_be_bytes());
            b[8..].copy_from_slice(&g.data4);
        }
    }
    if b == [0u8; 16] {
        // No COM GUID (not Windows, or it failed): the clock and the process, hashed twice.
        use std::hash::{BuildHasher, Hasher};
        for half in 0..2 {
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
            h.write_u32(std::process::id());
            b[half * 8..half * 8 + 8].copy_from_slice(&h.finish().to_be_bytes());
        }
    }
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sour-profiles-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// An import never lands in a folder that is already someone's: same name, same folder spelling, or a
    /// leftover folder on disk with no profile.
    #[test]
    fn an_import_never_reuses_a_profiles_folder() {
        let root = temp("importname");
        let data = root.to_string_lossy().to_string();
        let profiles = vec![json!({ "id": "a", "name": "PvP Main" })];
        assert_eq!(free_import_name(&data, "pvp main", &profiles), "pvp main 2", "same name, other case");
        assert_eq!(free_import_name(&data, "PvP_Main", &profiles), "PvP_Main 2", "same folder, other spelling");
        fs::create_dir_all(root.join("instances").join("Imported_Lunar_Profile_1").join("mods")).unwrap();
        assert_eq!(free_import_name(&data, "Imported Lunar Profile 1", &profiles), "Imported Lunar Profile 1 2", "leftover folder");
        assert_eq!(free_import_name(&data, "Fresh", &profiles), "Fresh");
        let _ = fs::remove_dir_all(&root);
    }

    /// The newest launcher-*.log wins by mtime; latest.log only when there is none; nothing for an empty folder.
    #[test]
    fn newest_log_picks_the_launcher_log() {
        let logs = temp("logs");
        assert_eq!(newest_log(&logs), None, "never ran");
        fs::write(logs.join("latest.log"), b"x").unwrap();
        assert_eq!(newest_log(&logs), Some(logs.join("latest.log")));
        fs::write(logs.join("launcher-20261123-120000.log"), b"new").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        // Older name, newer file: mtime decides, not the name.
        fs::write(logs.join("launcher-20261101-000000.log"), b"newer").unwrap();
        assert_eq!(newest_log(&logs), Some(logs.join("launcher-20261101-000000.log")));
        assert_eq!(newest_log(&logs.join("missing")), None);
        let _ = fs::remove_dir_all(&logs);
    }

    /// macOS and Linux let a folder move while the game is in it (the running game lost its worlds and settings).
    #[test]
    fn a_profile_whose_game_is_open_is_not_moved() {
        let data = std::env::temp_dir().join(format!("sour-rename-open-{}", std::process::id()));
        let dir = data.to_string_lossy().into_owned();
        let old = data.join("instances").join("Old_one");
        fs::create_dir_all(&old).unwrap();
        fs::create_dir_all(data.join("stats")).unwrap();
        let marker = data.join("stats").join("pending-1-1.tsv");
        // this test's own process stands in for the game
        fs::write(&marker, format!("{}\t{}\tOld one\t1.8.9\t{}\tacc\r\n", now_ms(), std::process::id(), old.display())).unwrap();
        assert_eq!(move_for_rename(&dir, "Old one", "New", &[]), Err(GAME_OPEN.to_string()));
        assert!(old.is_dir() && !data.join("instances").join("New").exists());
        fs::remove_file(&marker).unwrap();
        assert_eq!(move_for_rename(&dir, "Old one", "New", &[]), Ok(true));
        assert!(!old.exists());
        let _ = fs::remove_dir_all(&data);
    }

    /// Delete's folder half: a junction inside goes, what it points at stays; screenshots move with clash names;
    /// and a profile sharing the folder keeps it.
    #[cfg(windows)]
    #[test]
    fn delete_unlinks_and_keeps_screenshots() {
        let root = temp("trash");
        let real = root.join("real-saves");
        fs::create_dir_all(real.join("World1")).unwrap();
        fs::write(real.join("World1").join("level.dat"), b"x").unwrap();
        let inst = root.join("data").join("instances").join("Gone");
        fs::create_dir_all(inst.join("screenshots")).unwrap();
        fs::write(inst.join("screenshots").join("a.png"), b"new").unwrap();
        let link = inst.join("saves");
        let made = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J", &link.to_string_lossy(), &real.to_string_lossy()])
            .output()
            .unwrap();
        assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
        assert!(has_link(&inst));
        let mc = root.join("mc");
        fs::create_dir_all(mc.join("screenshots")).unwrap();
        fs::write(mc.join("screenshots").join("a.png"), b"old").unwrap();

        unlink_all(&inst).unwrap();
        assert!(!link.exists() && !has_link(&inst));
        assert!(real.join("World1").join("level.dat").is_file(), "the junction’s target must survive");
        assert_eq!(keep_screenshots(&inst, &mc).unwrap(), 1);
        assert_eq!(fs::read(mc.join("screenshots").join("a.png")).unwrap(), b"old");
        assert_eq!(fs::read(mc.join("screenshots").join("a (2).png")).unwrap(), b"new");

        let mut s = state(&root.join("data"));
        s["profiles"] = json!([{ "id": "a", "name": "Gone" }, { "id": "b", "name": "Kept" }]);
        s["activeProfileId"] = json!("a");
        assert_eq!(run("profiles.delete", &json!({}), &s, &|| "x".into()).trash, Some(inst.clone()));
        s["profiles"][1]["name"] = json!("gone");
        assert_eq!(run("profiles.delete", &json!({}), &s, &|| "x".into()).trash, None, "same folder, other profile");
        let _ = fs::remove_dir_all(&root);
    }

    fn state(dir: &Path) -> Value {
        json!({
            "settings": { "dataDirectory": dir.to_string_lossy() },
            "activeProfileId": "b",
            "cachedVersions": [
                { "id": "1.21.11", "type": "release", "releaseTime": "2025-12-01T00:00:00+00:00" },
                { "id": "25w01a", "type": "snapshot", "releaseTime": "2025-01-01T00:00:00+00:00" },
                { "id": "1.8.9", "type": "release", "releaseTime": "2015-12-09T00:00:00+00:00" },
                { "id": "1.7.10", "type": "release", "releaseTime": "2014-06-26T00:00:00+00:00" }],
            "profiles": [new_profile("a", "g"), { "id": "b", "name": "Modern", "gameVersion": "1.21.11", "modLoader": "Fabric", "maxRamMb": 6144, "lastPlayedAt": 77 }],
        })
    }

    fn id() -> String {
        "new-id".into()
    }

    const MANIFEST: &str = r#"{"latest":{"release":"1.21.11"},"versions":[
        {"id":"1.21.11","type":"release","url":"https://m/1.21.11.json","releaseTime":"2025-12-01T00:00:00+00:00"},
        {"id":"1.8.9","type":"release","url":"https://m/1.8.9.json","releaseTime":"2015-12-09T00:00:00+00:00"}]}"#;

    #[test]
    fn the_version_list_is_fetched_only_when_stale_and_patched_only_when_it_changed() {
        let fetched = std::cell::Cell::new(0);
        let fetch = || {
            fetched.set(fetched.get() + 1);
            Ok(MANIFEST.to_string())
        };
        let mut s = json!({ "cachedVersions": [{ "id": "1.8.9" }], "lastManifestRefresh": 1000 });
        // Inside the six hours: nothing fetched, nothing patched.
        assert_eq!(manifest_refresh(&s, 1000 + MANIFEST_TTL_MS - 1, &fetch), (vec![], false));
        assert_eq!(fetched.get(), 0);
        // Stale: fetched, both patched, Mojang's "url" stored as "metadataUrl".
        let (changes, changed) = manifest_refresh(&s, 1000 + MANIFEST_TTL_MS, &fetch);
        assert!(changed);
        assert_eq!(changes[0], (vec!["lastManifestRefresh".to_string()], json!(1000 + MANIFEST_TTL_MS)));
        assert_eq!(changes[1].1[1], json!({ "id": "1.8.9", "type": "release", "releaseTime": "2015-12-09T00:00:00+00:00", "metadataUrl": "https://m/1.8.9.json" }));
        // Same ids again: the time moves, the list is not rewritten and nothing is pushed.
        s["cachedVersions"] = changes[1].1.clone();
        let (changes, changed) = manifest_refresh(&s, 2 * MANIFEST_TTL_MS + 1000, &fetch);
        assert!(!changed);
        assert_eq!(changes.len(), 1);
        // An empty cache is fetched whatever the time says.
        assert!(manifest_refresh(&json!({ "lastManifestRefresh": 5 }), 5, &fetch).1);
    }

    #[test]
    fn a_failed_or_empty_version_list_keeps_the_cache() {
        let s = json!({ "cachedVersions": [{ "id": "1.8.9" }], "lastManifestRefresh": 0 });
        let now = MANIFEST_TTL_MS * 10;
        assert_eq!(manifest_refresh(&s, now, &|| Err("offline".into())), (vec![], false));
        assert_eq!(manifest_refresh(&s, now, &|| Ok("<html>".into())), (vec![], false));
        assert_eq!(manifest_refresh(&s, now, &|| Ok("[]".into())), (vec![], false));
        assert_eq!(manifest_refresh(&s, now, &|| Ok(r#"{"versions":[]}"#.into())), (vec![], false));
    }

    #[test]
    fn data_matches_the_java_page() {
        let dir = temp("data");
        let d = data(&state(&dir));
        assert_eq!(d["selected"], json!({ "id": "b", "name": "Modern", "version": "1.21.11", "loader": "Fabric", "ramMb": 6144, "fullscreen": false, "jvmArgs": "", "javaMajor": 0, "ownMods": 0, "gcCapMb": 0 }));
        assert_eq!(d["versions"], json!(["1.21.11"]));
        assert_eq!(d["versionsByLoader"]["Vanilla"], json!([]), "Vanilla isn’t offered by the picker and no profile holds it");
        assert_eq!(d["versionsByLoader"]["Forge"], json!(["1.8.9"]));
        assert_eq!(d["loaders"], json!(["Forge", "Fabric"]));
        assert_eq!(d["versionLocked"], json!(true));
        assert!(d["versionNote"].as_str().unwrap().starts_with("Forge runs on 1.8.9 only \u{2014} that is the version"));
        assert_eq!(versions_for(&state(&dir), "Vanilla"), vec!["1.21.11", "1.8.9", "1.20.1", "1.12.2"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fabric_263_is_offered_only_where_dev_features_names_it() {
        assert_eq!(fabric_versions_with(|_| false), vec!["1.21.11"]);
        assert_eq!(fabric_versions_with(|v| v == "26.3"), vec!["1.21.11", "26.3"]);
        assert_eq!(fabric_versions(&json!({})), vec!["1.21.11"]);
    }

    #[test]
    fn forge_1201_and_1122_are_offered_only_where_dev_features_names_them() {
        assert_eq!(forge_versions_with(|_| false), vec!["1.8.9"]);
        assert_eq!(forge_versions_with(|v| v == "1.12.2"), vec!["1.12.2", "1.8.9"]);
        assert_eq!(forge_versions(&json!({})), vec!["1.8.9"]);
        assert!(version_note(&["1.20.1", "1.12.2", "1.8.9"]).starts_with("Forge runs on 1.20.1, 1.12.2, 1.8.9 \u{2014} those are the versions"));
    }

    #[test]
    fn save_renames_the_folder_snaps_ram_and_refuses_an_illegal_pair() {
        let dir = temp("save");
        fs::create_dir_all(dir.join("instances/Modern/saves")).unwrap();
        let s = state(&dir);
        fs::create_dir_all(dir.join("stats")).unwrap();
        let log = dir.join("stats/playtime.tsv");
        fs::write(&log, "1\t2\tModern\t1.8.9\t\tu\n").unwrap();
        let out = run("profiles.save", &json!({ "name": " Modern 2 ", "loader": "Forge", "version": "1.21.11", "ramMb": 5000.7, "fullscreen": true, "jvmArgs": " -Xss2m ", "javaMajor": 17 }), &s, &id);
        assert_eq!(out.reply["error"], json!("Forge doesn’t run 1.21.11 \u{2014} kept this profile on 1.8.9."));
        assert!(fs::read_to_string(&log).unwrap().starts_with("1\t2\tModern 2\t"), "its hours went with the name");
        let (profiles, active) = out.state.unwrap();
        let p = &profiles[1];
        assert_eq!((p["name"].as_str(), p["modLoader"].as_str(), p["gameVersion"].as_str()), (Some("Modern 2"), Some("Forge"), Some("1.8.9")));
        assert_eq!((p["minRamMb"].as_i64(), p["maxRamMb"].as_i64(), p["fullscreen"].as_bool(), p["javaMajor"].as_i64()), (Some(4864), Some(4864), Some(true), None));
        // 1.8.9 + "Java 21 on" with no own mods is the default (java189.rs), so nothing is stored - a mod added
        // later still moves it to Java 8. Off, it is stored as an explicit 8.
        let off = run("profiles.save", &json!({ "name": "Modern 2", "loader": "Forge", "version": "1.8.9", "javaMajor": 0 }), &{ let mut s2 = s.clone(); s2["profiles"] = profiles.clone(); s2 }, &id);
        assert_eq!(off.state.unwrap().0[1]["javaMajor"].as_i64(), Some(8));
        assert_eq!((p["extraJavaArgs"].as_str(), p["lastPlayedAt"].as_i64(), active.as_str()), (Some("-Xss2m"), Some(77), "b"));
        assert!(dir.join("instances/Modern_2/saves").is_dir() && !dir.join("instances/Modern").exists(), "the folder went with the name");
        // Onto another profile's folder: the name is kept.
        fs::create_dir_all(dir.join("instances/g")).unwrap();
        let mut s2 = s.clone();
        s2["profiles"] = profiles;
        let out = run("profiles.save", &json!({ "name": "g" }), &s2, &id);
        assert!(out.reply["error"].as_str().unwrap().starts_with("Another profile already uses the name \"g\""));
        assert!(dir.join("instances/Modern_2/saves").is_dir() && dir.join("instances/g").is_dir());
        // Back to its first name while a leftover folder has it: the rename works and the leftover is kept beside it.
        fs::create_dir_all(dir.join("instances/Modern")).unwrap();
        fs::write(dir.join("instances/Modern/options.txt"), "left").unwrap();
        fs::create_dir_all(dir.join("instances/Modern_old")).unwrap();
        let out = run("profiles.save", &json!({ "name": "Modern" }), &s2, &id);
        assert!(out.reply.get("error").is_none(), "{:?}", out.reply);
        assert_eq!(out.state.unwrap().0[1]["name"], json!("Modern"));
        assert!(dir.join("instances/Modern/saves").is_dir() && !dir.join("instances/Modern_2").exists());
        assert_eq!(fs::read_to_string(dir.join("instances/Modern_old_2/options.txt")).unwrap(), "left");
        // "." and "_." are one folder: a live profile's folder is never moved aside.
        assert_eq!(move_for_rename(&dir.to_string_lossy(), "Modern", ".", &[]), Ok(true));
        fs::create_dir_all(dir.join("instances/B")).unwrap();
        let dot = instance_path(&dir.to_string_lossy(), &json!({ "name": "." }));
        assert_eq!(move_for_rename(&dir.to_string_lossy(), "B", "_.", &[dot.clone()]), Ok(false));
        assert!(dot.join("saves").is_dir());
        let _ = fs::remove_dir_all(&dir);
    }

    /// Moving a profile between 1.8.9 and 1.21.11 converts its key binds and pack list, keeps the old
    /// file beside it, and leaves a same-era save alone.
    #[test]
    fn a_version_change_converts_the_options_file() {
        let dir = temp("vchange");
        let inst = dir.join("instances/Modern");
        fs::create_dir_all(&inst).unwrap();
        let modern = "version:4671\nkey_key.sprint:key.keyboard.r\nresourcePacks:[\"vanilla\",\"file/A.zip\"]\nlang:de_de\n";
        fs::write(inst.join("options.txt"), modern).unwrap();
        let s = state(&dir);
        // same version: untouched
        run("profiles.save", &json!({ "name": "Modern", "loader": "Fabric", "version": "1.21.11" }), &s, &id);
        assert_eq!(fs::read_to_string(inst.join("options.txt")).unwrap(), modern);
        // to 1.8.9 (Forge): numbers, bare pack names, en_US-style case, old file kept
        let out = run("profiles.save", &json!({ "name": "Modern", "loader": "Forge", "version": "1.8.9" }), &s, &id);
        assert!(out.reply.get("error").is_none(), "{:?}", out.reply);
        let now = fs::read_to_string(inst.join("options.txt")).unwrap();
        assert!(now.contains("key_key.sprint:19") && now.contains("resourcePacks:[\"A.zip\"]") && now.contains("lang:de_DE"), "{now}");
        assert_eq!(fs::read_to_string(inst.join("options.txt.before-1.8.9")).unwrap(), modern);
        // and back
        let mut s2 = s.clone();
        s2["profiles"] = out.state.unwrap().0;
        run("profiles.save", &json!({ "name": "Modern", "loader": "Fabric", "version": "1.21.11" }), &s2, &id);
        let back = fs::read_to_string(inst.join("options.txt")).unwrap();
        assert!(back.contains("key_key.sprint:key.keyboard.r") && back.contains("file/A.zip") && back.contains("lang:de_de"), "{back}");
        let _ = fs::remove_dir_all(&dir);
    }

    /// "Modern" to "modern": on a Mac both spell one folder on disk, which is the profile's own and not one in the way.
    #[test]
    fn a_case_only_rename_keeps_the_folder() {
        let dir = temp("caseonly");
        let base = dir.join("instances");
        fs::create_dir_all(base.join("Modern")).unwrap();
        fs::write(base.join("Modern/options.txt"), "x").unwrap();
        assert_eq!(move_for_rename(&dir.to_string_lossy(), "Modern", "modern", &[]), Ok(true));
        assert_eq!(fs::read_to_string(base.join("modern/options.txt")).unwrap(), "x");
        assert_eq!(fs::read_dir(&base).unwrap().count(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    /// Two profiles of one name shared a folder: 26.3 started on 1.8.9's Java, and a rename took the other's worlds.
    #[test]
    fn profiles_never_come_to_share_a_folder() {
        let dir = temp("dupes");
        let base = dir.join("instances");
        let mut s = state(&dir);
        // Made: a free name, also against a folder name that only looks different.
        let made = |s: &Value, name: &str| run("profiles.create", &json!({ "name": name }), s, &id).state.unwrap().0[2]["name"].clone();
        assert_eq!((made(&s, " Modern "), made(&s, "PvP"), made(&s, "")), (json!("Modern 2"), json!("PvP"), json!("New Profile")));
        s["profiles"][0]["name"] = json!("A B");
        assert_eq!(made(&s, "A_B"), json!("A_B 2"));
        // Renamed to a name whose folder isn't on disk yet: still refused.
        let out = run("profiles.save", &json!({ "name": "A B" }), &s, &id);
        assert!(out.reply["error"].as_str().unwrap().starts_with("Another profile already uses the name"), "{:?}", out.reply);
        // Two from an older launcher: the folder stays with the one that isn't renamed, and the player is told.
        s["profiles"][0]["name"] = json!("Modern");
        fs::create_dir_all(base.join("Modern/saves/World")).unwrap();
        let out = run("profiles.save", &json!({ "name": "Fabric" }), &s, &id);
        assert!(out.reply.get("error").is_none() && out.notice.is_some_and(|n| n.contains("“Modern”")));
        let after = out.state.unwrap().0;
        assert_eq!((after[0]["name"].as_str(), after[1]["name"].as_str()), (Some("Modern"), Some("Fabric")));
        assert!(base.join("Modern/saves/World").is_dir() && !base.join("Fabric").exists());
        // The launch's lookup tells them apart.
        assert_eq!((by_id(&s, "b").unwrap()["gameVersion"].as_str(), by_id(&s, "").is_none()), (Some("1.21.11"), true));
        // An only user of a folder still takes it along, without a notice.
        s["profiles"] = after;
        fs::create_dir_all(base.join("Fabric/saves")).unwrap();
        let out = run("profiles.save", &json!({ "name": "Fabric 2" }), &s, &id);
        assert!(out.notice.is_none() && base.join("Fabric_2/saves").is_dir());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn create_delete_select_and_the_last_profile_guard() {
        let dir = temp("cds");
        let s = state(&dir);
        let out = run("profiles.create", &json!({}), &s, &id);
        let (profiles, active) = out.state.unwrap();
        assert_eq!((profiles.as_array().unwrap().len(), active.as_str()), (3, "new-id"));
        assert_eq!(profiles[2], new_profile("new-id", "New Profile"));
        let out = run("profiles.delete", &json!({}), &s, &id);
        let (profiles, active) = out.state.unwrap();
        assert_eq!((profiles.as_array().unwrap().len(), active.as_str()), (1, "a"));
        let mut one = s.clone();
        one["profiles"] = profiles;
        one["activeProfileId"] = json!("a");
        let out = run("profiles.delete", &json!({}), &one, &id);
        assert!(out.state.is_none() && out.reply["error"] == json!("This is your only profile. Create another one first.") && out.reply["canDelete"] == json!(false));
        let out = run("profiles.select", &json!({ "id": "a" }), &s, &id);
        assert_eq!(out.state.unwrap().1, "a");
        assert!(run("profiles.select", &json!({ "id": "zz" }), &s, &id).state.is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn icons_are_png_checked_and_listed() {
        let dir = temp("icons");
        let s = state(&dir);
        let png = [0x89u8, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0];
        let b64 = base64::engine::general_purpose::STANDARD.encode(png);
        assert_eq!(run("profiles.setIcon", &json!({ "id": "zz", "data": b64 }), &s, &id).reply, json!({ "error": "That profile no longer exists." }));
        assert_eq!(run("profiles.setIcon", &json!({ "id": "a", "data": "!!" }), &s, &id).reply, json!({ "error": "Couldn’t save the picture." }));
        assert_eq!(run("profiles.setIcon", &json!({ "id": "a", "data": "aGVsbG8gd29ybGQ=" }), &s, &id).reply, json!({ "error": "That picture couldn’t be used." }));
        let out = run("profiles.setIcon", &json!({ "id": "a", "data": b64 }), &s, &id);
        assert_eq!(out.reply["profiles"][0]["icon"], json!(format!("data:image/png;base64,{b64}")));
        assert!(out.state.is_none());
        assert_eq!(run("profiles.icons", &json!({}), &s, &id).reply["icons"]["a"], json!(format!("data:image/png;base64,{b64}")));
        run("profiles.clearIcon", &json!({ "id": "a" }), &s, &id);
        assert_eq!(run("profiles.icons", &json!({}), &s, &id).reply, json!({ "icons": {} }));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn numbers_read_as_java_reads_them() {
        assert_eq!((number(&json!(5000.9), 1), number(&json!("4096"), 1), number(&json!(" 12.5 "), 1), number(&json!(true), 7), number(&Value::Null, 7)), (5000, 4096, 12, 7, 7));
        assert_eq!((snap_ram(100), snap_ram(40000), snap_ram(4100)), (512, 32768, 4096));
        assert_eq!((text(&json!(1.0)), text(&json!(3)), text(&json!(true))), ("1.0".to_string(), "3".to_string(), "true".to_string()));
        assert_eq!((number(&json!("inf"), 9), number(&json!("Infinity"), 9), number(&json!("1e3"), 9)), (9, i32::MAX as i64, 1000));
        let u = new_uuid();
        assert!(u.len() == 36 && u.as_bytes()[14] == b'4' && u != new_uuid(), "{u}");
    }

    /// Runs only with SOUR_PARITY_PROFILES=<cases.json>. Each case runs
    /// one action on a seed state + data folder and writes reply.json and state.json (the state it leaves).
    #[test]
    fn parity_profiles() {
        let Ok(cases) = std::env::var("SOUR_PARITY_PROFILES") else { return };
        let cases: Vec<Value> = serde_json::from_str(&fs::read_to_string(cases).unwrap()).unwrap();
        for case in &cases {
            let out = Path::new(case["out"].as_str().unwrap());
            let mut state: Value = serde_json::from_str(&fs::read_to_string(out.join("home/.sourclient/state.json")).unwrap()).unwrap();
            let o = run(case["action"].as_str().unwrap(), &case["request"], &state, &|| "NEW-ID".to_string());
            if let Some((profiles, active)) = o.state {
                state["profiles"] = profiles;
                state["activeProfileId"] = Value::from(active);
            }
            fs::write(out.join("reply.json"), serde_json::to_string_pretty(&o.reply).unwrap()).unwrap();
            let after = json!({ "profiles": state["profiles"], "activeProfileId": state["activeProfileId"],
                "rescanMods": o.rescan_mods, "refreshVersions": o.refresh_versions, "open": o.open.map(|p| p.to_string_lossy().to_string()) });
            fs::write(out.join("after.json"), serde_json::to_string_pretty(&after).unwrap()).unwrap();
        }
        println!("PARITY ok");
    }
}
