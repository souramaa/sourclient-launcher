//! The installed-mods half of the mod browser: `mods.installed` and `mods.install`.
//!
//! **Folders** are the same ones `profiles.toggleMod` / `removeMod` / `refreshMods` (profmods.rs) work on:
//! `<instance>/mods` (on) and `<instance>/mods-disabled` (off), top level only, `*.jar`. The managed jars named
//! in `sourclient/core-mods/runtime-lock.json` are Sour Client's own (the Profiles page hides them; this page
//! shows them): the Sour Client core jar is source `core` (always on); every other registry jar is source
//! `bundled`. A bundled mod the player may switch (1.21.11's perf mods, 1.8.9's extras) carries
//! `toggle: "perf:<id>"` / `"extra:<id>"` - the path `profiles.toggleMod` routes to the registry switch - and
//! its `enabled` is that switch (`state.coreMods[].enabled`), not where the file sits. A switched-off one has no
//! jar until the next launch prunes or deploys it, so it gets a row of its own (`key` = its toggle, `file`
//! null). Libraries are `bundled` with `toggle` null: they follow whatever needs them.
//!
//! **Knowing what a jar is:** every jar is hashed (SHA-1) and looked up with Modrinth `POST /v2/version_files`, so
//! a jar dropped in by hand still gets its name, icon and author. Answers are cached per instance in
//! `<instance>/sourclient/mods-index.json` (hash per file name + size + mtime, and what each hash is), so the list
//! works offline and only new files cost a request. A hash Modrinth does not know is re-asked after a day.
//! Network trouble never fails the list: unknown rows simply read as "Added from a file".
//!
//! **Install** takes the asked version (or the newest release for the profile's game version + loader, else the
//! newest of any channel), then every `required` dependency the same way, recursively, skipping projects already
//! present (core jars included - Sodium Extra does not pull a second Sodium on 1.21.11). A project already
//! installed at another version is replaced and its old jar moved to `<instance>/mods-backups/<yyyy-mm-dd>/`.
//! Each jar is fetched to `.part`, its SHA-1 checked against Modrinth's, then renamed into `mods/`.
//! Pushes: `mods.progress {op, profileId, done, total, current}` and `mods.installed {profileId, rows}`.
//!
//! **Updates:** `mods.checkUpdates` asks Modrinth's `POST /v2/version_files/update` once per channel group (a
//! release jar is offered releases only; a beta jar releases + betas; an alpha jar anything), never for a pinned
//! project, a core/bundled jar or a file of unknown origin. What it finds is kept in the index by the jar's
//! SHA-1, so `update` on a row survives a restart and vanishes the moment the file changes. `mods.update` /
//! `mods.updateAll` / `mods.rollback` all go through `install` with an exact version id (deps, `.part` + verify,
//! old jar to `mods-backups/<date>/`). A rollback PINS the project by default (`pin: false` = the Versions
//! dialog's "Keep this version" unticked: switch without pinning), or the next auto-update would undo it.
//! Pins are kept by Modrinth project id (they survive the file name changing), by file name otherwise.
//!
//! **Icons** are cached under `%LOCALAPPDATA%\SourClient\mod-icons` (`SOUR_MOD_ICONS` overrides), named by a
//! hash of their URL, and the row's `iconUrl` becomes a `file:///` URL (bridge.js turns it into an asset URL; the
//! asset scope covers `$HOME`, which is why they are not under a data dir that may live on another drive). An
//! icon that cannot be fetched keeps its CDN URL.
//!
//! **Policy** (`mods.policy.get/.set`): `{updates: auto|ask|off, fix, backup}`, default `{auto, true, true}`.
//! The global default lives in `<dataDir>/mods-policy.json`; a profile's overrides in its mods index (`policy`,
//! only the keys it sets; null clears one). `backup: false` deletes a replaced jar instead of keeping it.
//!
//! **The Play-time pass** (`play_pass`, the `game.prepare` step `"mods"`, which a launch runs right before the
//! game files): `auto` checks and applies updates, `ask` checks and pushes `mods.updates` for the page's dialog,
//! `off` does nothing. With `fix` on it then repairs, recording every change for `mods.fixReport` and
//! `mods.undoFixes` (which moves the files back):
//!   1. two jars of one project -> keep the newer, move the other to backups;
//!   2. a jar made for another loader (a Forge jar in a Fabric profile), or for another `1.x` line, -> turned
//!      off (moved to `mods-disabled`), with the reason - a 1.21.10 jar in a 1.21.11 profile is left alone,
//!      since most of those run;
//!   3. a required dependency switched off -> turned back on; missing -> installed.
//! Before updates (so they see the jar as it was), two more, both on with `fix`:
//!   - **damaged**: a jar whose bytes changed under the same name since the last look, from a version Modrinth
//!     knows to a hash it does not, is moved to Backups and that exact version downloaded again;
//!   - **crash**: a crash report (or a Fabric "Incompatible mods" / "Mod resolution failed" latest.log) newer
//!     than the last pass is read and the first stack frame that lives in a player's jar names the mod - by the
//!     class's own entry in the jar, or by the mod id Mixin writes into merged method names
//!     (`handler$zza000$modid$...`). That mod is updated when Modrinth has something newer for it, else turned
//!     off. Sour Client's own jars are never blamed this way (their frames are skipped).
//! It never stops a launch: anything that fails (offline, Modrinth down) becomes a log line and Play goes on.
//! `mods.diagnose` runs the fixes now, without updates.
//!
//! **CurseForge** (through the backend proxy, `curseforge.rs`): a project is `cf:<id>` in the index and planner,
//! its files are reshaped to Modrinth's version shape (`curseforge::as_version`), so choose / plan / install /
//! update / rollback / fix are shared. Differences: the download URL is asked for right before the fetch (only
//! `*.forgecdn.net`); an author's "no third-party downloads" makes `mods.install` answer
//! `{needsBrowser, url, fileName, sha1, title}` before anything is written, and `mods.pickUpDownload {profileId,
//! fileName, sha1}` then copies that file out of Downloads; a jar Modrinth does not know is identified by
//! CurseForge fingerprint (asked again on every list: CurseForge's terms forbid saving or caching their data, so
//! the index keeps only an installed jar's project + file ids, and everything else lives in memory for at most 10
//! minutes, `CF_MEMORY_MS`; their icons are never cached on disk); update checks use `latestFile` from
//! `POST /curseforge/mods` (a bigger file id = newer); loaders / deps for fix come from the index entry. A
//! bundled Sour Client mod is matched by Modrinth id, and a CurseForge dependency on one by its title (`name_key`:
//! "Fabric API" == "Fabric API (library)" == `perf12111-fabric-api`), so a CurseForge mod needing Fabric API does
//! not install a second copy beside ours.
//!
//! **Not yet:** incompatible-dependency checks, crash blame on a
//! Forge 1.8.9 loader failure (only Fabric's resolution errors are read from latest.log).

use crate::http::{sha1_file, Client};
use crate::state::StateHub;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;
use tauri::{AppHandle, Manager};

const API: &str = "https://api.modrinth.com/v2";
const CF: &str = crate::curseforge::PREFIX;
/// An install error that is really "open this page": `NEEDS_BROWSER` + `{url, fileName, sha1, title}`.
const NEEDS_BROWSER: &str = "needsBrowser:";
/// `present` entries for a bundled mod's `name_key` (CurseForge dependencies are matched by title).
pub(crate) const NAME: &str = "name:";
const RECHECK_UNKNOWN_MS: i64 = 24 * 3600 * 1000;
/// One install at a time: two would race on the same mods folder and index.
static INSTALL: Mutex<()> = Mutex::new(());

pub async fn handle(app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    if !matches!(
        action,
        "mods.installed" | "mods.install" | "mods.checkUpdates" | "mods.update" | "mods.updateAll" | "mods.rollback" | "mods.pin"
            | "mods.pickUpDownload" | "mods.policy.get" | "mods.policy.set" | "mods.diagnose" | "mods.fixReport" | "mods.undoFixes"
    ) {
        return None;
    }
    let state = app.state::<StateHub>().get(&[]).unwrap_or(Value::Null);
    let (request, action, app2) = (request.clone(), action.to_string(), app.clone());
    let answer = tauri::async_runtime::spawn_blocking(move || {
        let push = |v: Value| app2.state::<crate::PushQueue>().push(&app2, v);
        let cf = crate::curseforge::Link::for_app(&app2);
        answer(&action, &request, &state, &push, cf)
    })
    .await
    .unwrap_or_else(|e| Err(format!("mods: the worker stopped: {e}")));
    if let Err(e) = &answer {
        slog!("[mods] {e}");
    }
    Some(answer.map(|v| v.to_string()))
}

fn answer(action: &str, request: &Value, state: &Value, push: &dyn Fn(Value), cf: crate::curseforge::Link) -> Result<Value, String> {
    let profile_id = s(request, "profileId");
    let data_dir = PathBuf::from(s(&state["settings"], "dataDirectory"));
    if action.starts_with("mods.policy.") && profile_id.is_empty() {
        if action == "mods.policy.set" {
            set_policy(&global_policy_path(&data_dir), request, false)?;
        }
        return Ok(Value::Object(global_policy(&data_dir)));
    }
    let profile = find_profile(state, &profile_id)?;
    let instance = instance_dir(state, profile);
    // An install that moves a default 1.8.9 profile onto Java 8 says so (java189.rs).
    // `had_own` is read AFTER taking the INSTALL lock: read before it, two installs started close together both
    // saw an empty mods folder and both said "moved to Java 8", the second one when it already was.
    let own_now = || !crate::java189::own_mods(&instance).is_empty();
    let tell_java8 = |had_own: bool| {
        if let Some(notice) = crate::java189::moved_notice(profile, &instance, had_own) {
            push(notice);
        }
    };
    let client = client()?;
    let api = Modrinth { client: &client, cf };
    let bundled = bundled(state, profile);
    let listed = |push_it: bool| -> Vec<Value> {
        let mut rows = list(&api, &instance, &bundled);
        let t0 = std::time::Instant::now();
        localize_icons(&api, &mut rows, &icons_dir());
        crate::timing::took(&format!("mods {}: icons", instance.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()), t0);
        if push_it {
            push(json!({ "type": "mods.installed", "profileId": profile_id, "rows": rows }));
        }
        rows
    };
    let progress = |op: &'static str| {
        let profile_id = profile_id.clone();
        move |done: usize, total: usize, current: &str| {
            push(json!({ "type": "mods.progress", "op": op, "profileId": profile_id, "done": done, "total": total, "current": current }))
        }
    };
    match action {
        "mods.installed" => {
            // Two steps: CurseForge answers are never kept on disk (see CF_MEMORY_MS), so every first list after
            // a start asks CurseForge again, ~0.7-0.9 s that held the page's mod counts back. What the disk already says
            // is pushed straight away (`partial`), and the full rows are the answer once CurseForge has replied.
            let early = |mut rows: Vec<Value>| {
                localize_icons_offline(&mut rows, &icons_dir());
                push(json!({ "type": "mods.installed", "profileId": profile_id, "rows": rows, "partial": true }));
            };
            let mut rows = list_with(&api, &instance, &bundled, Some(&early));
            localize_icons(&api, &mut rows, &icons_dir());
            Ok(Value::from(rows))
        }
        "mods.checkUpdates" => {
            let target = crate::modrinth::profile_target(state, &profile_id)?;
            let items = check_updates(&api, &instance, &target, &bundled)?;
            push(json!({ "type": "mods.updates", "profileId": profile_id, "items": items }));
            listed(true);
            Ok(Value::from(items))
        }
        "mods.update" | "mods.updateAll" => {
            let target = crate::modrinth::profile_target(state, &profile_id)?;
            let keys: Option<Vec<String>> = (action == "mods.update").then(|| request["keys"].as_array().into_iter().flatten().filter_map(|k| k.as_str().map(str::to_string)).collect());
            let _one = INSTALL.lock().unwrap_or_else(|p| p.into_inner());
            let (written, failed) = update(&api, &instance, &bundled, &target, keys.as_deref(), &progress("update"));
            let rows = listed(true);
            let updated: Vec<Value> = rows.into_iter().filter(|r| written.contains(&s(r, "file"))).collect();
            Ok(json!({ "updated": updated, "failed": failed }))
        }
        "mods.rollback" => {
            let target = crate::modrinth::profile_target(state, &profile_id)?;
            let (key, version) = (s(request, "key"), s(request, "versionId"));
            let _one = INSTALL.lock().unwrap_or_else(|p| p.into_inner());
            // The Versions dialog's "Keep this version" box: ticked (the default) pins, unticked leaves it unpinned.
            let keep = request["pin"].as_bool().unwrap_or(true);
            let written = rollback(&api, &instance, &bundled, &target, &key, &version, keep, &progress("rollback"))?;
            let rows = listed(true);
            Ok(Value::from(rows.into_iter().filter(|r| written.contains(&s(r, "file"))).collect::<Vec<_>>()))
        }
        "mods.policy.get" | "mods.policy.set" => {
            if action == "mods.policy.set" {
                let mut index = load_index(&instance);
                let mut own = index["policy"].as_object().cloned().unwrap_or_default();
                apply_policy(&mut own, request, true)?;
                index["policy"] = Value::Object(own);
                save_index(&instance, &index);
            }
            Ok(profile_policy(&data_dir, &instance))
        }
        "mods.diagnose" => {
            let target = crate::modrinth::profile_target(state, &profile_id)?;
            let _one = INSTALL.lock().unwrap_or_else(|p| p.into_inner());
            let mut lines = vec![];
            let mut items = repair_damaged(&api, &instance, &bundled, &target, &mut lines);
            items.extend(crash_fix(&api, &instance, &bundled, &target, &mut lines, now_ms()));
            items.extend(fix(&api, &instance, &bundled, &target, &mut lines));
            let report = save_report(&instance, items);
            push(json!({ "type": "mods.fixed", "profileId": profile_id, "items": report }));
            listed(true);
            Ok(report)
        }
        "mods.fixReport" => Ok(public_report(&load_index(&instance)["fixReport"]["items"])),
        "mods.undoFixes" => {
            let _one = INSTALL.lock().unwrap_or_else(|p| p.into_inner());
            let undone = undo_fixes(&instance)?;
            listed(true);
            Ok(json!({ "undone": undone }))
        }
        "mods.pin" => {
            let key = s(request, "key");
            pin(&instance, &key, request["pinned"].as_bool().unwrap_or(true))?;
            let rows = listed(true);
            rows.into_iter().find(|r| s(r, "key") == key).ok_or_else(|| format!("{key} is no longer in the mods folder."))
        }
        "mods.install" => {
            let target = crate::modrinth::target_for(request, state)?;
            let project = s(request, "id");
            if project.trim().is_empty() {
                return Err("mods.install needs a project id.".into());
            }
            // CurseForge projects are `cf:<id>` inside (module doc of curseforge.rs); the page sends the bare id.
            let project = if s(request, "source").eq_ignore_ascii_case("curseforge") && !project.starts_with(CF) { format!("{CF}{project}") } else { project };
            let _one = INSTALL.lock().unwrap_or_else(|p| p.into_inner());
            let had_own = own_now();
            let version = s(request, "versionId");
            let version = Some(version.as_str()).filter(|v| !v.trim().is_empty());
            let pack = crate::modrinth::is_pack(&target);
            let done = if pack { install_pack(&api, &instance, &target, &project, version).map(|f| vec![f]) } else { install(&api, &instance, &bundled, &target, &project, version, &progress("install")) };
            let added = match done {
                Err(e) if e.starts_with(NEEDS_BROWSER) => {
                    // The author turned third-party downloads off: the page shows "Download on CurseForge" and then
                    // calls `mods.pickUpDownload` with this fileName (+ sha1, to check what it finds).
                    let mut answer: Value = serde_json::from_str(&e[NEEDS_BROWSER.len()..]).unwrap_or_else(|_| json!({}));
                    answer["needsBrowser"] = Value::from(true);
                    return Ok(answer);
                }
                other => other?,
            };
            if pack {
                push(json!({ "type": "packs.changed", "profileId": profile_id }));
                return Ok(json!({ "file": added[0] }));
            }
            let rows = listed(true);
            tell_java8(had_own);
            let added: Vec<Value> = rows.into_iter().filter(|r| added.contains(&s(r, "file"))).collect();
            Ok(Value::from(added))
        }
        "mods.pickUpDownload" => {
            let (file, sha1) = (s(request, "fileName"), s(request, "sha1"));
            let _one = INSTALL.lock().unwrap_or_else(|p| p.into_inner());
            let had_own = own_now();
            let Some(name) = pick_up_download(&instance, &downloads_dir(), &file, &sha1)? else { return Ok(json!({ "found": false })) };
            let rows = listed(true);
            tell_java8(had_own);
            Ok(json!({ "found": true, "rows": rows.into_iter().filter(|r| s(r, "file") == name).collect::<Vec<_>>() }))
        }
        _ => unreachable!(),
    }
}

/// The user's Downloads folder (`SOUR_DOWNLOADS` overrides, for tests and odd setups).
pub(crate) fn downloads_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("SOUR_DOWNLOADS") {
        return PathBuf::from(d);
    }
    crate::install::downloads_dir()
}

/// The jar the player fetched from CurseForge's site (a `needsBrowser` install): `file` in `downloads`, checked
/// against `sha1` when one is given, copied into `mods/` (the Downloads copy is left alone). None = not there yet.
fn pick_up_download(instance: &Path, downloads: &Path, file: &str, sha1: &str) -> Result<Option<String>, String> {
    let name = safe_file_name(file, ".jar")?;
    let from = downloads.join(&name);
    if !from.is_file() {
        return Ok(None);
    }
    if sha1.len() == 40 {
        let got = sha1_file(&from)?;
        if !got.eq_ignore_ascii_case(sha1) {
            return Err(format!("{name} in Downloads isn’t the file CurseForge lists (SHA-1 {got}, expected {sha1}). It may still be downloading, or be another version."));
        }
    }
    let mods = instance.join("mods");
    fs::create_dir_all(&mods).map_err(|e| format!("{}: {e}", mods.display()))?;
    let temp = mods.join(format!("{name}.part"));
    fs::copy(&from, &temp).map_err(|e| format!("{}: {e}", from.display()))?;
    fs::rename(&temp, mods.join(&name)).map_err(|e| format!("{name}: {e}"))?;
    Ok(Some(name))
}

fn client() -> Result<Client, String> {
    Client::with_agent(&format!("SourClient/{} (sourclient.com)", env!("CARGO_PKG_VERSION")))
}

// ---------------------------------------------------------------- the Modrinth calls (a trait, so tests fake it)

pub trait Api: Sync {
    fn get(&self, url: &str) -> Result<Value, String>;
    fn post(&self, url: &str, body: &Value) -> Result<Value, String>;
    fn download(&self, url: &str, temp: &Path) -> Result<(), String>;
    /// CurseForge through the backend proxy (`path` = `/curseforge/...`). Unavailable unless a session exists.
    fn cf_get(&self, _path: &str) -> Result<Value, String> {
        Err(crate::curseforge::UNAVAILABLE.into())
    }
    fn cf_post(&self, _path: &str, _body: &Value) -> Result<Value, String> {
        Err(crate::curseforge::UNAVAILABLE.into())
    }
}

struct Modrinth<'a> {
    client: &'a Client,
    cf: crate::curseforge::Link,
}

impl Api for Modrinth<'_> {
    fn get(&self, url: &str) -> Result<Value, String> {
        serde_json::from_str(&self.client.get_text(url)?).map_err(|e| format!("Modrinth answered something that isn’t JSON ({e}): {url}"))
    }
    fn post(&self, url: &str, body: &Value) -> Result<Value, String> {
        serde_json::from_str(&self.client.post_json(url, &body.to_string())?).map_err(|e| format!("Modrinth answered something that isn’t JSON ({e}): {url}"))
    }
    fn download(&self, url: &str, temp: &Path) -> Result<(), String> {
        self.client.download_to(url, temp)
    }
    fn cf_get(&self, path: &str) -> Result<Value, String> {
        self.cf.call(|cf| crate::curseforge::get(self.client, cf, path))
    }
    fn cf_post(&self, path: &str, body: &Value) -> Result<Value, String> {
        self.cf.call(|cf| crate::curseforge::post(self.client, cf, path, body))
    }
}

/// Known to a catalogue (so it has a project, versions and updates), as against "Added from a file".
fn catalogued(k: &Value) -> bool {
    matches!(k["source"].as_str(), Some("modrinth" | "curseforge"))
}

/// The id the page sees: CurseForge's bare number (the `cf:` prefix is for the index only).
fn page_id(id: &Value) -> Value {
    match id.as_str() {
        Some(i) => Value::from(i.strip_prefix(CF).unwrap_or(i)),
        None => id.clone(),
    }
}

// ---------------------------------------------------------------- profile + folders

fn find_profile<'a>(state: &'a Value, id: &str) -> Result<&'a Value, String> {
    state["profiles"].as_array().into_iter().flatten().find(|p| s(p, "id") == id).ok_or_else(|| format!("No profile with id {id:?}."))
}

/// `<dataDirectory>/instances/<safe(name)>`, an unnamed profile reading as "New Profile".
fn instance_dir(state: &Value, profile: &Value) -> PathBuf {
    let name = s(profile, "name");
    let name = if name.trim().is_empty() { "New Profile".to_string() } else { name };
    PathBuf::from(s(&state["settings"], "dataDirectory")).join("instances").join(crate::launch::safe(&name))
}

#[derive(Debug, Clone)]
struct Jar {
    file: String,
    path: PathBuf,
    enabled: bool,
    core: bool,
    size: u64,
    mtime: i64,
}

/// The jars in `mods` and `mods-disabled`, plus the managed core jars.
fn scan(instance: &Path) -> Vec<Jar> {
    let managed: HashSet<String> = crate::coremods::managed_runtime_files(instance).into_iter().collect();
    scan_dirs(&[(instance.join("mods"), true), (instance.join("mods-disabled"), false)], &managed)
}

fn scan_dirs(dirs: &[(PathBuf, bool)], managed: &HashSet<String>) -> Vec<Jar> {
    let mut out = vec![];
    for (dir, enabled) in dirs {
        let enabled = *enabled;
        let Ok(entries) = fs::read_dir(dir) else { continue };
        for e in entries.flatten() {
            let path = e.path();
            let file = e.file_name().to_string_lossy().into_owned();
            let Ok(meta) = fs::metadata(&path) else { continue };
            if !meta.is_file() || !file.to_lowercase().ends_with(".jar") {
                continue;
            }
            let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0);
            out.push(Jar { core: enabled && managed.contains(&file), file, path, enabled, size: meta.len(), mtime });
        }
    }
    out.sort_by(|a, b| a.file.to_lowercase().cmp(&b.file.to_lowercase()));
    out
}

// ---------------------------------------------------------------- the per-instance index

fn index_path(instance: &Path) -> PathBuf {
    instance.join("sourclient").join("mods-index.json")
}

fn load_index(instance: &Path) -> Value {
    let v = fs::read_to_string(index_path(instance)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(Value::Null);
    let mut v = if v.is_object() { v } else { json!({ "version": 1, "files": {}, "known": {}, "pinned": {} }) };
    cf_mem_overlay(instance, &mut v);
    v
}

fn save_index(instance: &Path, index: &Value) {
    let path = index_path(instance);
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let disk = cf_mem_take(instance, index);
    let temp = path.with_extension("json.tmp");
    if fs::write(&temp, serde_json::to_string_pretty(&disk).unwrap_or_default()).is_ok() {
        let _ = fs::rename(&temp, &path);
    }
}

// ---------------------------------------------------------------- CurseForge answers: memory only
//
// CurseForge's API terms say data obtained through the API may not be saved or cached, so
// nothing CurseForge said reaches mods-index.json. On disk an installed CurseForge jar keeps only what is the
// player's own record - which project and file it came from (`{source, id, versionId}`), needed by the update
// check and pins. Titles, authors, icons, version names, loaders, deps, update offers and fingerprint misses
// live in this process's memory for at most CF_MEMORY_MS per instance, so one operation (an install and the list
// after it) asks once, and every later list asks again.

const CF_MEMORY_MS: i64 = 10 * 60 * 1000;

#[derive(Default)]
struct CfMem {
    /// (instance, sha1) -> (when, the full in-memory entry; a miss is `{source:"file", cfMiss:true}`).
    known: HashMap<(PathBuf, String), (i64, Value)>,
    /// (instance, sha1) -> (when, the update offer).
    updates: HashMap<(PathBuf, String), (i64, Value)>,
}

static CF_MEM: Mutex<Option<CfMem>> = Mutex::new(None);

fn cf_mem<R>(f: impl FnOnce(&mut CfMem) -> R) -> R {
    let mut g = CF_MEM.lock().unwrap_or_else(|p| p.into_inner());
    f(g.get_or_insert_with(CfMem::default))
}

/// Put the fresh in-memory CurseForge answers back over what was read from disk.
fn cf_mem_overlay(instance: &Path, index: &mut Value) {
    let now = now_ms();
    let key = |h: &str| (instance.to_path_buf(), h.to_string());
    let hashes: Vec<String> = index["files"].as_object().into_iter().flatten().map(|(_, f)| s(f, "sha1")).filter(|h| !h.is_empty()).collect();
    cf_mem(|m| {
        m.known.retain(|_, (at, _)| now - *at <= CF_MEMORY_MS);
        m.updates.retain(|_, (at, _)| now - *at <= CF_MEMORY_MS);
        for h in &hashes {
            if let Some((_, full)) = m.known.get(&key(h)) {
                let on_disk = &index["known"][h];
                // A miss only stands in for "unknown"; a jar Modrinth has named since is never overwritten.
                if on_disk.is_null() || matches!(s(on_disk, "source").as_str(), "file" | "curseforge") {
                    obj(index, "known").insert(h.clone(), full.clone());
                }
            }
            if let Some((_, u)) = m.updates.get(&key(h)) {
                obj(index, "updates").insert(h.clone(), u.clone());
            }
        }
    });
}

/// What may be written: CurseForge entries cut to `{source, id, versionId}`, their misses and update offers left
/// out. The full answers go to memory.
fn cf_mem_take(instance: &Path, index: &Value) -> Value {
    let now = now_ms();
    let mut disk = index.clone();
    let key = |h: &str| (instance.to_path_buf(), h.to_string());
    cf_mem(|m| {
        if let Some(known) = disk["known"].as_object_mut() {
            for (h, e) in known.iter_mut() {
                if e["cfMiss"].as_bool() == Some(true) {
                    m.known.insert(key(h), (now, e.clone()));
                    if let Some(o) = e.as_object_mut() {
                        o.remove("cfMiss");
                    }
                } else if s(e, "source") == "curseforge" {
                    // Only a full answer refreshes memory; a bare record read back from disk does not.
                    if e.get("title").is_some() {
                        m.known.insert(key(h), (now, e.clone()));
                    }
                    *e = json!({ "source": "curseforge", "id": e["id"], "versionId": e["versionId"], "checked": e["checked"] });
                }
            }
        }
        if let Some(updates) = disk["updates"].as_object_mut() {
            updates.retain(|h, u| {
                let cf = s(u, "project").starts_with(CF);
                if cf {
                    m.updates.insert(key(h), (now, u.clone()));
                }
                !cf
            });
        }
    });
    disk
}

fn obj<'a>(index: &'a mut Value, key: &str) -> &'a mut Map<String, Value> {
    if !index[key].is_object() {
        index[key] = json!({});
    }
    index[key].as_object_mut().unwrap()
}

/// The SHA-1 of each jar, reusing the index's when name, size and mtime still match.
fn hashes(jars: &[Jar], index: &mut Value) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let files = obj(index, "files");
    for j in jars {
        let cached = files.get(&j.file).filter(|c| c["size"].as_u64() == Some(j.size) && c["mtime"].as_i64() == Some(j.mtime)).map(|c| s(c, "sha1"));
        let sha = match cached.filter(|h| h.len() == 40) {
            Some(h) => h,
            None => match sha1_file(&j.path) {
                Ok(h) => {
                    files.insert(j.file.clone(), json!({ "size": j.size, "mtime": j.mtime, "sha1": h }));
                    h
                }
                Err(_) => continue,
            },
        };
        out.insert(j.file.clone(), sha);
    }
    let present: HashSet<&String> = jars.iter().map(|j| &j.file).collect();
    files.retain(|k, _| present.contains(k));
    out
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// What each jar is: Modrinth by SHA-1 first, then CurseForge by fingerprint for what Modrinth does not know.
fn identify(api: &dyn Api, jars: &[Jar], hashes: &HashMap<String, String>, index: &mut Value) {
    let wanted: Vec<String> = jars.iter().filter_map(|j| hashes.get(&j.file).cloned()).collect();
    identify_modrinth(api, &wanted, index);
    identify_cf(api, jars, hashes, index);
}

/// CurseForge `POST /curseforge/fingerprints` for every jar Modrinth does not know, and for every CurseForge jar
/// whose details are not in memory (the disk keeps only its ids). Nothing of the answer is saved (see
/// `CF_MEMORY_MS`); the fingerprint itself is our own hash of a local file, so it is kept beside the SHA-1.
fn identify_cf(api: &dyn Api, jars: &[Jar], hashes: &HashMap<String, String>, index: &mut Value) {
    let mut by_print: Vec<(u32, String)> = vec![];
    for j in jars {
        let Some(h) = hashes.get(&j.file) else { continue };
        let k = &index["known"][h];
        let unknown = s(k, "source") == "file" && k["cfMiss"].as_bool() != Some(true);
        let bare_cf = s(k, "source") == "curseforge" && k.get("title").is_none();
        if !(unknown || bare_cf) || by_print.iter().any(|(_, x)| x == h) {
            continue;
        }
        let saved = index["files"][&j.file]["cfPrint"].as_u64().filter(|_| s(&index["files"][&j.file], "sha1") == *h);
        let print = match saved {
            Some(p) => p as u32,
            None => match fs::read(&j.path) {
                Ok(bytes) => {
                    let p = crate::curseforge::fingerprint(&bytes);
                    if let Some(f) = index["files"].get_mut(&j.file).and_then(Value::as_object_mut) {
                        f.insert("cfPrint".into(), Value::from(p));
                    }
                    p
                }
                Err(_) => continue,
            },
        };
        by_print.push((print, h.clone()));
    }
    for chunk in by_print.chunks(1000) {
        let prints: Vec<u32> = chunk.iter().map(|(p, _)| *p).collect();
        let Ok(found) = api.cf_post("/curseforge/fingerprints", &json!({ "fingerprints": prints })) else { return };
        let known = obj(index, "known");
        for (print, h) in chunk {
            let m = found["matches"].as_array().into_iter().flatten().find(|m| m["fingerprint"].as_u64() == Some(*print as u64));
            match m {
                Some(m) => {
                    let about = json!({ "title": m["mod"]["title"].as_str().unwrap_or(""), "author": m["mod"]["author"].as_str().unwrap_or(""), "iconUrl": m["mod"]["iconUrl"], "optimization": is_optimization(&m["mod"]) });
                    known.insert(h.clone(), known_entry(&crate::curseforge::as_version(&m["file"]), Some(&about)));
                }
                // Not CurseForge's either: remembered as a miss in memory only (save_index drops the flag).
                None => {
                    if let Some(e) = known.get_mut(h).filter(|e| s(e, "source") == "file") {
                        e["cfMiss"] = Value::from(true);
                    }
                }
            }
        }
    }
}

/// Ask Modrinth about every hash the index has no (fresh) answer for. Failures leave the index as it was.
fn identify_modrinth(api: &dyn Api, wanted: &[String], index: &mut Value) {
    let now = now_ms();
    let ask: Vec<String> = {
        let known = obj(index, "known");
        let mut v: Vec<String> = wanted
            .iter()
            .filter(|h| match known.get(*h) {
                None => true,
                // Unknown files, and Modrinth ones whose author lookup came back empty, are asked again after a day.
                // (A CurseForge answer is never replaced by Modrinth's "not mine".)
                // An index from before 1.2.17 does not say whether a mod is an optimization mod: asked once.
                Some(k) if s(k, "source") == "modrinth" && k.get("optimization").is_none() => true,
                Some(k) => {
                    let again = s(k, "source") == "file" || (s(k, "source") == "modrinth" && s(k, "author").is_empty());
                    again && now - k["checked"].as_i64().unwrap_or(0) > RECHECK_UNKNOWN_MS
                }
            })
            .cloned()
            .collect();
        v.sort();
        v.dedup();
        v
    };
    if ask.is_empty() {
        return;
    }
    let Ok(found) = api.post(&format!("{API}/version_files"), &json!({ "hashes": ask, "algorithm": "sha1" })) else { return };
    let versions: Vec<(String, Value)> = ask.iter().filter_map(|h| found.get(h).filter(|v| v.is_object()).map(|v| (h.clone(), v.clone()))).collect();
    let projects = describe(api, &versions.iter().map(|(_, v)| s(v, "project_id")).collect::<Vec<_>>());
    let known = obj(index, "known");
    for h in &ask {
        let entry = match versions.iter().find(|(k, _)| k == h) {
            Some((_, v)) => known_entry(v, projects.get(&s(v, "project_id"))),
            // Taken off Modrinth since: what it said then stays.
            None if known.get(h).is_some_and(|k| s(k, "source") == "modrinth") => {
                known[h]["optimization"] = Value::Null;
                continue;
            }
            None => json!({ "source": "file", "checked": now }),
        };
        // A lookup that failed (no project details) is not cached as an answer about the project.
        if s(&entry, "source") == "modrinth" && entry["title"].is_null() {
            continue;
        }
        known.insert(h.clone(), entry);
    }
}

fn known_entry(version: &Value, project: Option<&Value>) -> Value {
    let cf = s(version, "source") == "curseforge";
    let mut entry = json!({
        "source": if cf { "curseforge" } else { "modrinth" },
        "id": s(version, "project_id"),
        "versionId": s(version, "id"),
        "version": s(version, "version_number"),
        "channel": s(version, "version_type"),
        "date": s(version, "date_published"),
        "title": project.map(|p| p["title"].clone()).unwrap_or(Value::Null),
        "author": project.map(|p| p["author"].clone()).unwrap_or(Value::Null),
        "iconUrl": project.map(|p| p["iconUrl"].clone()).unwrap_or(Value::Null),
        "optimization": project.map(|p| p["optimization"].clone()).unwrap_or(Value::Null),
        "checked": now_ms(),
    });
    // Modrinth's versions are asked again in one call (fix); CurseForge has no such call, so keep what fix needs.
    if cf {
        entry["loaders"] = version["loaders"].clone();
        entry["game_versions"] = version["game_versions"].clone();
        entry["dependencies"] = version["dependencies"].clone();
    }
    entry
}

/// `describe` for both catalogues: CurseForge projects (`cf:<id>`) in one `POST /curseforge/mods`.
fn describe_all(api: &dyn Api, ids: &[String]) -> HashMap<String, Value> {
    let (theirs, ours): (Vec<String>, Vec<String>) = ids.iter().cloned().partition(|i| i.starts_with(CF));
    let mut out = describe(api, &ours);
    if !theirs.is_empty() {
        let bare: Vec<&str> = theirs.iter().map(|i| &i[CF.len()..]).collect();
        if let Ok(found) = api.cf_post("/curseforge/mods", &json!({ "ids": bare })) {
            for m in found["mods"].as_array().into_iter().flatten() {
                out.insert(format!("{CF}{}", crate::curseforge::st(m, "id")), json!({ "title": s(m, "title"), "author": s(m, "author"), "iconUrl": m["iconUrl"], "optimization": is_optimization(m) }));
            }
        }
    }
    out
}

/// Title, icon and owner of each project: `/v2/projects` then `/v2/teams` (Modrinth's project has no author field).
fn describe(api: &dyn Api, ids: &[String]) -> HashMap<String, Value> {
    let mut ids: Vec<String> = ids.iter().filter(|i| !i.is_empty()).cloned().collect();
    ids.sort();
    ids.dedup();
    if ids.is_empty() {
        return HashMap::new();
    }
    let Ok(list) = api.get(&format!("{API}/projects?ids={}", enc(&Value::from(ids).to_string()))) else { return HashMap::new() };
    let list: Vec<Value> = list.as_array().cloned().unwrap_or_default();
    let teams: Vec<String> = list.iter().map(|p| s(p, "team")).filter(|t| !t.is_empty()).collect();
    let mut owners: HashMap<String, String> = HashMap::new();
    if !teams.is_empty() {
        if let Ok(all) = api.get(&format!("{API}/teams?ids={}", enc(&Value::from(teams).to_string()))) {
            for members in all.as_array().into_iter().flatten() {
                let members: Vec<&Value> = members.as_array().into_iter().flatten().collect();
                let owner = members.iter().find(|m| s(m, "role") == "Owner" || m["is_owner"].as_bool() == Some(true)).or(members.first());
                if let Some(m) = owner {
                    owners.insert(s(m, "team_id"), s(&m["user"], "username"));
                }
            }
        }
    }
    // A project an organization owns names the organization, as Modrinth's own pages and search do.
    let orgs: Vec<String> = list.iter().map(|p| s(p, "organization")).filter(|o| !o.is_empty()).collect();
    let mut org_names: HashMap<String, String> = HashMap::new();
    if !orgs.is_empty() {
        if let Ok(all) = api.get(&format!("{API}/organizations?ids={}", enc(&Value::from(orgs).to_string()))) {
            for o in all.as_array().into_iter().flatten() {
                org_names.insert(s(o, "id"), s(o, "name"));
            }
        }
    }
    // Some teams answer empty (Zoomify's): search names the author of every listed project in one call.
    let missing: Vec<String> = list
        .iter()
        .filter(|p| org_names.get(&s(p, "organization")).is_none_or(|n| n.is_empty()) && owners.get(&s(p, "team")).is_none_or(|n| n.is_empty()))
        .map(|p| format!("project_id:{}", s(p, "id")))
        .collect();
    let mut searched: HashMap<String, String> = HashMap::new();
    for chunk in missing.chunks(100) {
        let facets = Value::from(vec![Value::from(chunk.to_vec())]).to_string();
        if let Ok(found) = api.get(&format!("{API}/search?limit=100&facets={}", enc(&facets))) {
            for h in found["hits"].as_array().into_iter().flatten() {
                searched.insert(s(h, "project_id"), s(h, "author"));
            }
        }
    }
    list.iter()
        .map(|p| {
            let icon = p["icon_url"].as_str().filter(|u| !u.is_empty()).map(Value::from).unwrap_or(Value::Null);
            let author = org_names
                .get(&s(p, "organization"))
                .filter(|n| !n.is_empty())
                .or(owners.get(&s(p, "team")).filter(|n| !n.is_empty()))
                .or(searched.get(&s(p, "id")))
                .cloned()
                .unwrap_or_default();
            (s(p, "id"), json!({ "title": s(p, "title"), "author": author, "iconUrl": icon, "optimization": is_optimization(p) }))
        })
        .collect()
}

// ---------------------------------------------------------------- mods.installed

/// One registry entry (`state.coreMods[]`) as the mods list needs it.
#[derive(Debug, Clone)]
pub struct Bundled {
    id: String,
    title: String,
    version: String,
    enabled: bool,
    core: bool,
    /// `perf:<id>` / `extra:<id>` when the player may switch it on this profile.
    toggle: Option<String>,
    /// The Modrinth project id in its download URL (`cdn.modrinth.com/data/<id>/...`), when there is one.
    project: String,
    /// `name_key` of its title and of its id without the `perf12111-` / `extra189-` prefix: how a CurseForge
    /// copy of it (which has no Modrinth id) is recognised, by the dependency title CurseForge gives.
    names: Vec<String>,
}

/// A mod name reduced for matching across catalogues: parenthesised parts dropped ("Fabric API (library)",
/// "YetAnotherConfigLib (YACL)"), then letters and digits only, lower case ("fabric-api" == "Fabric API").
pub(crate) fn name_key(name: &str) -> String {
    let mut depth = 0i32;
    let mut out = String::new();
    for c in name.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = (depth - 1).max(0),
            c if depth == 0 && c.is_ascii_alphanumeric() => out.push(c.to_ascii_lowercase()),
            _ => {}
        }
    }
    out
}

/// Is this dependency one of Sour Client's own mods? By Modrinth id, or (CurseForge) by name.
fn bundled_dep(bundled: &[Bundled], project: &str, title: &str) -> bool {
    let key = name_key(title);
    bundled.iter().any(|b| (!b.project.is_empty() && b.project == project) || (project.starts_with(CF) && !key.is_empty() && b.names.contains(&key)))
}

/// The registry, marked for this profile: what is core, and which rows `profiles.toggleMod` can switch here.
fn bundled(state: &Value, profile: &Value) -> Vec<Bundled> {
    let game = s(profile, "gameVersion");
    let loader = s(profile, "modLoader").to_lowercase();
    let (fabric_12111, forge_189) = (game == "1.21.11" && loader == "fabric", game == "1.8.9" && loader == "forge");
    let fabric_263 = game == "26.3" && loader == "fabric";
    state["coreMods"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| !s(d, "id").is_empty())
        .map(|d| {
            let id = s(d, "id");
            let title = s(d, "displayName");
            // ModernPerfMods marks a library by priority 60 and a "(library)" name; playerRows leaves those out.
            let library = d["priority"].as_i64() == Some(60) || title.ends_with("(library)");
            let toggle = if ((id.starts_with("perf12111-") && fabric_12111) || (id.starts_with("perf263-") && fabric_263)) && !library {
                Some(format!("perf:{id}"))
            } else if id.starts_with("extra189-") && forge_189 {
                Some(format!("extra:{id}"))
            } else {
                None
            };
            let url = [s(d, "sourceUrl"), s(d, "fallbackUrl")].join(" ");
            let project = url
                .split("cdn.modrinth.com/data/")
                .nth(1)
                .and_then(|rest| rest.split('/').next())
                .filter(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric()))
                .unwrap_or("")
                .to_string();
            let bare = id.split_once('-').filter(|(p, _)| *p == "perf12111" || *p == "perf263" || *p == "extra189").map(|(_, r)| r).unwrap_or(&id);
            let mut names: Vec<String> = [name_key(&title), name_key(bare)].into_iter().filter(|n| !n.is_empty()).collect();
            names.dedup();
            Bundled {
                names,
                core: id.starts_with("sourclient-core") || d["priority"].as_i64().unwrap_or(0) >= 100,
                enabled: d["enabled"].as_bool().unwrap_or(true),
                version: s(d, "resolvedVersion"),
                title,
                toggle,
                project,
                id,
            }
        })
        .collect()
}

/// Modrinth project id -> title of every mod Sour Client brings itself to a `game` + `loader` profile (the modpack
/// importer skips a pack's own copy of these, or the game would get two of one mod).
pub(crate) fn bundled_projects(state: &Value, game: &str, loader: &str) -> HashMap<String, String> {
    let profile = json!({ "gameVersion": game, "modLoader": loader });
    let prefix = if game == "1.21.11" && loader.eq_ignore_ascii_case("fabric") {
        "perf12111-"
    } else if game == "26.3" && loader.eq_ignore_ascii_case("fabric") {
        "perf263-"
    } else if game == "1.8.9" && loader.eq_ignore_ascii_case("forge") {
        "sourclient-core"
    } else {
        return HashMap::new();
    };
    bundled(state, &profile).into_iter().filter(|b| b.id.starts_with(prefix) && !b.project.is_empty()).map(|b| (b.project, b.title)).collect()
}

/// The registry entry a managed jar came from: runtime files are named `<id>-<original name>`, longest id wins
/// (`perf12111-sodium-extra-...` is Sodium Extra, not Sodium).
fn entry_for<'a>(file: &str, bundled: &'a [Bundled]) -> Option<&'a Bundled> {
    bundled.iter().filter(|b| file.starts_with(&format!("{}-", b.id))).max_by_key(|b| b.id.len())
}

/// The `[Installed]` rows, identifying new jars on the way (and saving the index).
fn list(api: &dyn Api, instance: &Path, bundled: &[Bundled]) -> Vec<Value> {
    list_with(api, instance, bundled, None)
}

/// True when `identify` will have to ask the network about one of these jars: a hash with no answer, a file nobody
/// has claimed yet this process (a CurseForge miss lives in memory only), or a CurseForge jar whose details are not
/// in memory (the disk keeps only its ids).
fn identify_will_ask(jars: &[Jar], hashes: &HashMap<String, String>, index: &Value) -> bool {
    jars.iter().filter_map(|j| hashes.get(&j.file)).any(|h| {
        let k = &index["known"][h];
        match s(k, "source").as_str() {
            "" => true,
            "file" => k["cfMiss"].as_bool() != Some(true),
            "curseforge" => k.get("title").is_none(),
            _ => false,
        }
    })
}

/// `list`, handing `early` the rows the disk alone can give before anything is asked over the network (only when
/// something will be asked).
fn list_with(api: &dyn Api, instance: &Path, bundled: &[Bundled], early: Option<&dyn Fn(Vec<Value>)>) -> Vec<Value> {
    let who = instance.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let t0 = std::time::Instant::now();
    let jars = scan(instance);
    let mut index = load_index(instance);
    crate::timing::took(&format!("mods {who}: {} jar(s) found, index read", jars.len()), t0);
    let t0 = std::time::Instant::now();
    let hashes = hashes(&jars, &mut index);
    crate::timing::took(&format!("mods {who}: hashes"), t0);
    if let Some(early) = early.filter(|_| identify_will_ask(&jars, &hashes, &index)) {
        early(rows(&jars, &hashes, &index, bundled));
        crate::timing::took(&format!("mods {who}: early rows pushed"), t0);
    }
    let t0 = std::time::Instant::now();
    identify(api, &jars, &hashes, &mut index);
    crate::timing::took(&format!("mods {who}: identify"), t0);
    // Switchable rows with no jar on disk are described from their project id (cached in the index).
    let on_disk: HashSet<&str> = jars.iter().filter(|j| j.core).filter_map(|j| entry_for(&j.file, bundled)).map(|b| b.id.as_str()).collect();
    let need: Vec<String> = bundled
        .iter()
        .filter(|b| b.toggle.is_some() && !on_disk.contains(b.id.as_str()) && !b.project.is_empty() && index["projects"][&b.project].is_null())
        .map(|b| b.project.clone())
        .collect();
    if !need.is_empty() {
        for (id, d) in describe(api, &need) {
            obj(&mut index, "projects").insert(id, d);
        }
    }
    save_index(instance, &index);
    rows(&jars, &hashes, &index, bundled)
}

fn rows(jars: &[Jar], hashes: &HashMap<String, String>, index: &Value, bundled: &[Bundled]) -> Vec<Value> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out: Vec<Value> = jars
        .iter()
        .map(|j| {
            let k = hashes.get(&j.file).map(|h| &index["known"][h]).filter(|k| catalogued(k));
            let entry = if j.core { entry_for(&j.file, bundled) } else { None };
            if let Some(e) = entry {
                seen.insert(e.id.as_str());
            }
            let (source, toggle, enabled) = match entry {
                _ if !j.core => (k.and_then(|k| k["source"].as_str()).unwrap_or("file"), None, j.enabled),
                Some(e) if !e.core => ("bundled", e.toggle.clone(), if e.toggle.is_some() { e.enabled } else { true }),
                _ => ("core", None, true),
            };
            let pick = |key: &str| k.map(|k| k[key].clone()).unwrap_or(Value::Null);
            let pinned = is_pinned(index, &j.file, k.map(|k| s(k, "id")).as_deref().unwrap_or(""));
            let update = hashes
                .get(&j.file)
                .map(|h| &index["updates"][h])
                .filter(|u| u.is_object() && !pinned && matches!(source, "modrinth" | "curseforge"))
                .map(|u| json!({ "to": u["to"], "changelog": u["changelog"] }))
                .unwrap_or(Value::Null);
            let fallback = entry.map(|e| e.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| title_from_file(&j.file));
            json!({
                "key": j.file,
                "file": j.file,
                "source": source,
                "id": page_id(&pick("id")),
                "versionId": pick("versionId"),
                "version": k.map(|k| k["version"].clone()).or_else(|| entry.map(|e| Value::from(e.version.as_str()))).unwrap_or(Value::Null),
                "title": k.map(|k| k["title"].clone()).filter(|t| t.as_str().is_some_and(|t| !t.is_empty())).unwrap_or_else(|| Value::from(fallback)),
                "author": pick("author"),
                "iconUrl": pick("iconUrl"),
                "enabled": enabled,
                "toggle": toggle,
                "pinned": pinned,
                "update": update,
                "optimization": !j.core && k.is_some_and(|k| k["optimization"] == true),
                "sha1": hashes.get(&j.file),
                "sizeBytes": j.size,
            })
        })
        .collect();
    // Switchable bundled mods with no jar right now (switched off, or switched on since the last launch).
    for b in bundled.iter().filter(|b| b.toggle.is_some() && !seen.contains(b.id.as_str())) {
        let p = &index["projects"][&b.project];
        out.push(json!({
            "key": b.toggle,
            "file": Value::Null,
            "source": "bundled",
            "id": if b.project.is_empty() { Value::Null } else { Value::from(b.project.as_str()) },
            "versionId": Value::Null,
            "version": b.version,
            "title": b.title,
            "author": p["author"].as_str().filter(|a| !a.is_empty()).map(Value::from).unwrap_or(Value::Null),
            "iconUrl": p["iconUrl"].clone(),
            "enabled": b.enabled,
            "toggle": b.toggle,
            "pinned": false,
            "update": Value::Null,
            "sha1": Value::Null,
            "sizeBytes": Value::Null,
        }));
    }
    out
}

/// "sodium-fabric-0.8.14+mc1.21.11.jar" reads as "sodium-fabric-0.8.14+mc1.21.11" until something better is known.
fn title_from_file(file: &str) -> String {
    file.strip_suffix(".jar").or_else(|| file.strip_suffix(".JAR")).unwrap_or(file).to_string()
}

/// project id -> version number for the jars present (index only: no hashing, no network). For `installed` on hits.
/// Each also as `name:<name_key(title)>`, so a hit from the other catalogue matches by title.
#[cfg(test)]
pub fn installed_projects(state: &Value, profile_id: &str) -> HashMap<String, String> {
    installed_projects_with(state, profile_id, &|_| HashMap::new())
}

/// `installed_projects`, asking `cf_titles` (CurseForge id -> title, one proxy call) for the installed CurseForge
/// mods whose title memory no longer holds - the disk never has it. Nothing it answers is kept.
pub fn installed_projects_with(state: &Value, profile_id: &str, cf_titles: &dyn Fn(&[String]) -> HashMap<String, String>) -> HashMap<String, String> {
    let (mut out, untitled) = installed_projects_inner(state, profile_id);
    if !untitled.is_empty() {
        let ids: Vec<String> = untitled.iter().map(|(id, _)| id.clone()).collect();
        let titles = cf_titles(&ids);
        for (id, version) in untitled {
            let key = titles.get(&id).map(|t| name_key(t)).unwrap_or_default();
            if !key.is_empty() {
                out.entry(format!("{NAME}{key}")).or_insert(version);
            }
        }
    }
    out
}

/// A CurseForge mod is installed here whose title only the proxy can give (a Modrinth-only search then still
/// asks for a session, so its hit of that mod reads as installed).
pub fn has_untitled_cf(state: &Value, profile_id: &str) -> bool {
    !installed_projects_inner(state, profile_id).1.is_empty()
}

fn installed_projects_inner(state: &Value, profile_id: &str) -> (HashMap<String, String>, Vec<(String, String)>) {
    let mut untitled = vec![];
    let Ok(profile) = find_profile(state, profile_id) else { return (HashMap::new(), untitled) };
    let instance = instance_dir(state, profile);
    let index = load_index(&instance);
    let present: HashSet<String> = scan(&instance).into_iter().map(|j| j.file).collect();
    let mut out = HashMap::new();
    for (file, f) in index["files"].as_object().into_iter().flatten() {
        let k = &index["known"][s(f, "sha1")];
        if present.contains(file) && catalogued(k) {
            out.insert(s(k, "id"), s(k, "version"));
            // The same mod on the other catalogue is matched by title (CurseForge titles are in memory only).
            let key = name_key(&s(k, "title"));
            if !key.is_empty() {
                out.entry(format!("{NAME}{key}")).or_insert_with(|| s(k, "version"));
            } else if s(k, "id").starts_with(CF) {
                untitled.push((s(k, "id"), s(k, "version")));
            }
        }
    }
    (out, untitled)
}

// ---------------------------------------------------------------- mods.install

#[derive(Debug, Clone)]
struct Pick {
    project: String,
    version: Value,
}

fn versions_url(project: &str, target: &crate::modrinth::Target) -> String {
    crate::modrinth::versions_url(project, target)
}

/// The version to install for `project`: the asked one, else the newest release made for this profile, else the
/// newest of any channel.
fn choose(api: &dyn Api, project: &str, version_id: Option<&str>, target: &crate::modrinth::Target) -> Result<Value, String> {
    if let Some(cf_id) = project.strip_prefix(CF) {
        // The proxy lists only the files made for this game version + loader (untagged 1.8.9 files count as Forge).
        let list = api.cf_get(&format!("/curseforge/mods/{}/files?{}", enc(cf_id), crate::curseforge::query(target)))?;
        let mut list: Vec<Value> = list["versions"].as_array().into_iter().flatten().map(crate::curseforge::as_version).collect();
        if let Some(v) = version_id {
            return list.into_iter().find(|x| s(x, "id") == v).ok_or_else(|| format!("That CurseForge file isn’t made for {} {}.", target.loader, target.game_version));
        }
        list.sort_by(|a, b| s(b, "date_published").cmp(&s(a, "date_published")));
        return list
            .iter()
            .find(|v| s(v, "version_type") == "release")
            .or(list.first())
            .cloned()
            .ok_or_else(|| format!("CurseForge has no file of {project} for {} {}.", target.loader, target.game_version));
    }
    if let Some(v) = version_id {
        let version = api.get(&format!("{API}/version/{}", enc(v)))?;
        let fits_loader = version["loaders"].as_array().into_iter().flatten().any(|l| l.as_str() == Some(target.loader.as_str()));
        let fits_game = version["game_versions"].as_array().into_iter().flatten().any(|g| g.as_str() == Some(target.game_version.as_str()));
        if !fits_loader || !fits_game {
            return Err(format!("Version {} isn’t made for {} {}.", s(&version, "version_number"), target.loader, target.game_version));
        }
        return Ok(version);
    }
    let mut list: Vec<Value> = api.get(&versions_url(project, target))?.as_array().cloned().unwrap_or_default();
    list.sort_by(|a, b| s(b, "date_published").cmp(&s(a, "date_published")));
    list.iter()
        .find(|v| s(v, "version_type") == "release")
        .or(list.first())
        .cloned()
        .ok_or_else(|| format!("There’s no version for {} {}.", target.loader, target.game_version))
}

/// The asked project then its required dependencies (depth first, each project once), skipping `present`.
/// `cf_names`: `name_key`s of the CurseForge mods installed here - a Modrinth dependency with one of those titles
/// is already there (CurseForge's copy), so it is skipped. (A CurseForge dependency carries its title; `present`
/// has the `NAME` entries for those.)
fn plan(
    api: &dyn Api,
    project: &str,
    version_id: Option<&str>,
    target: &crate::modrinth::Target,
    present: &HashSet<String>,
    cf_names: &HashSet<String>,
) -> Result<Vec<Pick>, String> {
    let mut out: Vec<Pick> = vec![];
    let mut seen: HashSet<String> = HashSet::new();
    let mut queue: Vec<(String, Option<String>, bool)> = vec![(project.to_string(), version_id.map(str::to_string), true)];
    while let Some((p, v, asked)) = queue.pop() {
        if !asked && (present.contains(&p) || seen.contains(&p)) {
            continue;
        }
        let version = match choose(api, &p, v.as_deref(), target) {
            Ok(version) => version,
            Err(e) if asked => return Err(e),
            Err(e) => return Err(format!("A required mod couldn’t be found: {e}")),
        };
        let id = s(&version, "project_id");
        let id = if id.is_empty() { p.clone() } else { id };
        if !asked && (present.contains(&id) || seen.contains(&id)) {
            continue;
        }
        if !asked && !id.starts_with(CF) && !cf_names.is_empty() {
            let title = describe_all(api, std::slice::from_ref(&id)).get(&id).map(|d| s(d, "title")).unwrap_or_default();
            let key = name_key(&title);
            if !key.is_empty() && cf_names.contains(&key) {
                seen.insert(id);
                continue;
            }
        }
        seen.insert(p.clone());
        seen.insert(id.clone());
        for d in version["dependencies"].as_array().into_iter().flatten().rev() {
            if s(d, "dependency_type") != "required" {
                continue;
            }
            let dep_version = Some(s(d, "version_id")).filter(|v| !v.is_empty());
            let dep_project = s(d, "project_id");
            // A CurseForge dependency that is one of Sour Client's own mods (Fabric API, Sodium...): ours is there.
            if dep_project.starts_with(CF) && present.contains(&format!("{NAME}{}", name_key(&s(d, "title")))) {
                continue;
            }
            let dep_project = if dep_project.is_empty() {
                match &dep_version {
                    Some(dv) => s(&api.get(&format!("{API}/version/{}", enc(dv)))?, "project_id"),
                    None => continue,
                }
            } else {
                dep_project
            };
            // A pinned dependency version that does not fit the profile falls back to the newest that does.
            let dep_version = dep_version.filter(|dv| choose(api, &dep_project, Some(dv), target).is_ok());
            queue.push((dep_project, dep_version, false));
        }
        out.push(Pick { project: id, version });
    }
    Ok(out)
}

fn primary_file(version: &Value) -> Option<&Value> {
    let files = version["files"].as_array()?;
    files.iter().find(|f| f["primary"].as_bool() == Some(true)).or(files.first())
}

/// A file name Modrinth or CurseForge gave us, kept to one plain path segment ending in `ext`.
fn safe_file_name(name: &str, ext: &str) -> Result<String, String> {
    // Windows opens the device, not a file, for CON.zip, NUL.jar, COM1.zip...
    let stem = name.split('.').next().unwrap_or("").trim().to_uppercase();
    let numbered = |p: &str| stem.strip_prefix(p).is_some_and(|n| n.chars().count() == 1 && n.chars().all(|c| "0123456789¹²³".contains(c)));
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") || numbered("COM") || numbered("LPT");
    let bad = device || name.contains(['/', '\\', ':', '<', '>', '"', '|', '?', '*']) || name.chars().any(char::is_control) || name.len() <= ext.len() || !name.to_lowercase().ends_with(ext);
    if bad {
        Err(format!("The file is named {name:?}, which can’t be saved safely."))
    } else {
        Ok(name.to_string())
    }
}

fn needs_browser(url: &str, file: &str, sha1: &str, title: &str) -> String {
    format!("{NEEDS_BROWSER}{}", json!({ "url": url, "fileName": file, "sha1": sha1, "title": title }))
}

/// An install error as a person reads it (a `needsBrowser` one names the page instead of carrying JSON).
fn readable(e: String) -> String {
    match e.strip_prefix(NEEDS_BROWSER).and_then(|j| serde_json::from_str::<Value>(j).ok()) {
        Some(v) => format!("{}'s author only allows downloads on the CurseForge site: {}", s(&v, "title"), s(&v, "url")),
        None => e,
    }
}

/// `name_key` of each installed project's title -> its id. Titles come from the index (a CurseForge one only from
/// memory); the ones it lacks are asked for in one `describe_all`.
fn installed_titles(api: &dyn Api, index: &Value, hashes: &HashMap<String, String>, have: &HashMap<String, Vec<&Jar>>) -> HashMap<String, String> {
    let title_of = |id: &String| -> String {
        have[id].iter().filter_map(|j| hashes.get(&j.file)).map(|h| s(&index["known"][h], "title")).find(|t| !t.is_empty()).unwrap_or_default()
    };
    let mut titles: HashMap<String, String> = have.keys().map(|id| (id.clone(), title_of(id))).collect();
    let missing: Vec<String> = titles.iter().filter(|(_, t)| t.is_empty()).map(|(id, _)| id.clone()).collect();
    if !missing.is_empty() {
        for (id, d) in describe_all(api, &missing) {
            titles.insert(id, s(&d, "title"));
        }
    }
    let mut out = HashMap::new();
    let mut ids: Vec<&String> = titles.keys().collect();
    ids.sort();
    for id in ids {
        let key = name_key(&titles[id]);
        if !key.is_empty() {
            out.entry(key).or_insert_with(|| id.clone());
        }
    }
    out
}

/// Download `pick` to `temp` and check it: by SHA-1, else by CurseForge's fingerprint. On an error `temp` is gone.
fn fetch(api: &dyn Api, pick: &Pick, name: &str, title: &str, temp: &Path) -> Result<(), String> {
    let file = primary_file(&pick.version).cloned().unwrap_or(Value::Null);
    let sha1 = s(&file["hashes"], "sha1").to_lowercase();
    let mut print = None;
    let url = match pick.project.strip_prefix(CF) {
        None => s(&file, "url"),
        // Asked for right before the fetch: the author's switch can change, and only forgecdn.net is fetched.
        Some(cf_id) => {
            let d = api.cf_get(&format!("/curseforge/mods/{}/files/{}/download", enc(cf_id), enc(&s(&pick.version, "id")))).map_err(|e| format!("{title}: {e}"))?;
            if d["downloadable"] == Value::from(false) {
                return Err(needs_browser(&s(&d, "url"), name, &sha1, title));
            }
            let url = s(&d, "url");
            if !crate::curseforge::cdn_ok(&url) {
                return Err(format!("{title}: CurseForge gave a download address that isn’t on forgecdn.net, so it was not fetched."));
            }
            print = d["fingerprint"].as_u64();
            url
        }
    };
    let checked = api.download(&url, temp).map_err(|e| format!("{title}: {e}")).and_then(|_| {
        if sha1.len() == 40 {
            let got = sha1_file(temp)?;
            if !got.eq_ignore_ascii_case(&sha1) {
                let site = if pick.project.starts_with(CF) { "CurseForge" } else { "Modrinth" };
                return Err(format!("{title} downloaded damaged (SHA-1 {got}, {site} says {sha1}). Nothing was changed."));
            }
        } else {
            // CurseForge lists a few old files without a SHA-1, but always with its own fingerprint.
            let got = fs::read(temp).map(|b| crate::curseforge::fingerprint(&b) as u64).ok();
            if print.is_none() || got != print {
                return Err(format!("{title} couldn’t be checked after downloading. Nothing was changed."));
            }
        }
        Ok(())
    });
    if checked.is_err() {
        let _ = fs::remove_file(temp);
    }
    checked
}

// ---------------------------------------------------------------- resource packs from the same two catalogues

fn packs_index_path(instance: &Path) -> PathBuf {
    instance.join("sourclient").join("packs-index.json")
}

/// The packs added here from a catalogue that are still in the folder: project id -> version, for `mark_installed`.
pub(crate) fn installed_packs(instance: &Path) -> HashMap<String, String> {
    let index: Value = fs::read_to_string(packs_index_path(instance)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    let there = |v: &&Value| instance.join("resourcepacks").join(s(v, "file")).is_file();
    index.as_object().into_iter().flatten().filter(|(_, v)| there(v)).map(|(k, v)| (k.clone(), s(v, "version"))).collect()
}

/// Put `project`'s pack in the profile's `resourcepacks`, switched off like a pack added by hand. The folder is often
/// shared with `.minecraft`, so nothing in it is ever replaced: a taken name gets " (2)". Returns the file name.
fn install_pack(api: &dyn Api, instance: &Path, target: &crate::modrinth::Target, project: &str, version_id: Option<&str>) -> Result<String, String> {
    let version = choose(api, project, version_id, target)?;
    let file = primary_file(&version).cloned().ok_or("This pack has no file to download.")?;
    let name = safe_file_name(&s(&file, "filename"), ".zip")?;
    let title = crate::packs::title_of(&name);
    let sha1 = s(&file["hashes"], "sha1");
    if version["downloadable"] == Value::from(false) {
        return Err(needs_browser(&s(&version, "pageUrl"), &name, &sha1, &title));
    }
    let dir = instance.join("resourcepacks");
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let stem = &name[..name.len() - ".zip".len()];
    let mut to = name.clone();
    let mut n = 1;
    let have = loop {
        let path = dir.join(&to);
        if fs::symlink_metadata(&path).is_err() {
            break false;
        }
        if path.is_file() && sha1_file(&path).is_ok_and(|h| h.eq_ignore_ascii_case(&sha1)) {
            break true; // the same pack, from another profile that shares the folder
        }
        n += 1;
        to = format!("{stem} ({n}).zip");
    };
    let number = s(&version, "version_number");
    if !have {
        let temp = dir.join(format!("{to}.part"));
        fetch(api, &Pick { project: project.to_string(), version }, &name, &title, &temp)?;
        let real = fs::File::open(&temp).ok().and_then(|f| zip::ZipArchive::new(f).ok()).is_some_and(|mut z| z.by_name("pack.mcmeta").is_ok());
        let placed = if real { fs::rename(&temp, dir.join(&to)).map_err(|e| format!("{to}: {e}")) } else { Err(format!("{title} isn’t a resource pack (it has no pack.mcmeta)")) };
        if let Err(e) = placed {
            let _ = fs::remove_file(&temp);
            return Err(e);
        }
    }
    let path = packs_index_path(instance);
    let mut index = fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}));
    index[project] = json!({ "file": to, "version": if project.starts_with(CF) { String::new() } else { number } });
    let saved = fs::create_dir_all(instance.join("sourclient")).and_then(|_| fs::write(&path, index.to_string()));
    if let Err(e) = saved {
        slog!("[mods] {}: {e}", path.display()); // the pack is in; only its tick in the browser is lost
    }
    Ok(to)
}

/// Install `project` (+ required deps). Returns the file names written.
fn install(
    api: &dyn Api,
    instance: &Path,
    bundled: &[Bundled],
    target: &crate::modrinth::Target,
    project: &str,
    version_id: Option<&str>,
    progress: &dyn Fn(usize, usize, &str),
) -> Result<Vec<String>, String> {
    let jars = scan(instance);
    let mut index = load_index(instance);
    let hashes = hashes(&jars, &mut index);
    identify(api, &jars, &hashes, &mut index);
    save_index(instance, &index);
    // project id -> the jars of it present now.
    let mut have: HashMap<String, Vec<&Jar>> = HashMap::new();
    for j in &jars {
        if let Some(k) = hashes.get(&j.file).map(|h| &index["known"][h]).filter(|k| catalogued(k)) {
            have.entry(s(k, "id")).or_default().push(j);
        }
    }
    // Sour Client's own mods count as present even when switched off or not yet deployed: installing a second
    // copy beside ours would put two jars of one mod in the folder the moment ours is back on.
    let mut present: HashSet<String> = have.keys().cloned().collect();
    present.extend(bundled.iter().filter(|b| !b.project.is_empty()).map(|b| b.project.clone()));
    // CurseForge's copy of one has no Modrinth id: it is known by the dependency's title (`plan`).
    present.extend(bundled.iter().flat_map(|b| b.names.iter().map(|n| format!("{NAME}{n}"))));
    // The same mod from the other catalogue (a Modrinth jar of what is now asked from CurseForge, or back) is
    // known by its title, as search's `merge_both` matches hits: a dependency is skipped, the asked mod replaces it.
    let titled = installed_titles(api, &index, &hashes, &have);
    present.extend(titled.keys().map(|k| format!("{NAME}{k}")));
    let cf_names: HashSet<String> = titled.iter().filter(|(_, id)| id.starts_with(CF)).map(|(k, _)| k.clone()).collect();
    let picks = plan(api, project, version_id, target, &present, &cf_names)?;
    // An author who turned third-party downloads off: say so before anything is written.
    if let Some(p) = picks.iter().find(|p| p.version["downloadable"] == Value::from(false)) {
        let file = primary_file(&p.version).cloned().unwrap_or(Value::Null);
        let title = describe_all(api, std::slice::from_ref(&p.project)).get(&p.project).map(|t| s(t, "title")).unwrap_or_else(|| p.project.clone());
        return Err(needs_browser(&s(&p.version, "pageUrl"), &s(&file, "filename"), &s(&file["hashes"], "sha1"), &title));
    }
    let mods = instance.join("mods");
    fs::create_dir_all(&mods).map_err(|e| format!("{}: {e}", mods.display()))?;
    let total = picks.len();
    let mut written = vec![];
    let titles = describe_all(api, &picks.iter().map(|p| p.project.clone()).collect::<Vec<_>>());
    // A CurseForge copy of one of Sour Client's own mods, asked for by name: ours is already on this profile.
    if let Some(asked) = picks.first().filter(|p| p.project.starts_with(CF)) {
        let title = titles.get(&asked.project).map(|t| s(t, "title")).unwrap_or_default();
        let key = name_key(&title);
        if !key.is_empty() && bundled.iter().any(|b| b.names.contains(&key)) {
            return Err(format!("{title} comes with Sour Client on this profile, so it’s already installed."));
        }
    }
    for (i, pick) in picks.iter().enumerate() {
        let title = titles.get(&pick.project).map(|t| s(t, "title")).filter(|t| !t.is_empty()).unwrap_or_else(|| pick.project.clone());
        // Its jars here: this project's, plus the other catalogue's copy of the same mod.
        let mut olds: Vec<&Jar> = have.get(&pick.project).cloned().unwrap_or_default();
        if let Some(other) = titled.get(&name_key(&title)).filter(|o| **o != pick.project && o.starts_with(CF) != pick.project.starts_with(CF)) {
            olds.extend(have.get(other).into_iter().flatten().copied());
        }
        progress(i, total, &title);
        let file = primary_file(&pick.version).ok_or_else(|| format!("{title} {} has no file to download.", s(&pick.version, "version_number")))?;
        let name = safe_file_name(&s(file, "filename"), ".jar")?;
        let sha1 = s(&file["hashes"], "sha1").to_lowercase();
        // Already there, same bytes: nothing to do (an install asked twice).
        let same = olds.iter().any(|j| hashes.get(&j.file).map(|h| h.eq_ignore_ascii_case(&sha1)) == Some(true));
        if same {
            continue;
        }
        // A mod that is switched off stays off at its new version.
        let folder = if !olds.is_empty() && olds.iter().all(|j| !j.enabled) { instance.join("mods-disabled") } else { mods.clone() };
        let target_path = folder.join(&name);
        // Another mod's file under the same name (Sour Client's own jar, or one nobody knows) is never written over.
        if target_path.exists() && !olds.iter().any(|j| !j.core && j.enabled == (folder == mods) && j.file.eq_ignore_ascii_case(&name)) {
            return Err(format!("{title}: a different file named {name} is already in this profile. Remove it first."));
        }
        let temp = folder.join(format!("{name}.part"));
        fetch(api, pick, &name, &title, &temp)?;
        // The project at another version: its old jar(s) go to today's backup folder first.
        let keep_backup = effective_policy(instance)["backup"].as_bool().unwrap_or(true);
        let mut moved: Vec<(PathBuf, PathBuf)> = vec![];
        let swapped = (|| -> Result<(), String> {
            for old in olds.iter().filter(|j| !j.core) {
                let backups = backups_dir(instance);
                fs::create_dir_all(&backups).map_err(|e| format!("{}: {e}", backups.display()))?;
                let to = backups.join(&old.file);
                fs::rename(&old.path, &to).map_err(|e| format!("{} is in use - close the game and try again ({e}).", old.file))?;
                moved.push((old.path.clone(), to));
            }
            fs::rename(&temp, &target_path).map_err(|e| format!("{}: {e}", target_path.display()))
        })();
        if let Err(e) = swapped {
            // The new jar did not go in: the old ones go back where they were.
            for (was, now) in &moved {
                let _ = fs::rename(now, was);
            }
            let _ = fs::remove_file(&temp);
            return Err(e);
        }
        if !keep_backup {
            for (_, now) in &moved {
                let _ = fs::remove_file(now);
            }
        }
        let entry = known_entry(&pick.version, titles.get(&pick.project));
        let mtime = fs::metadata(&target_path).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0);
        let size = fs::metadata(&target_path).map(|m| m.len()).unwrap_or(0);
        if sha1.len() == 40 {
            obj(&mut index, "known").insert(sha1.clone(), entry);
            obj(&mut index, "files").insert(name.clone(), json!({ "size": size, "mtime": mtime, "sha1": sha1 }));
        }
        written.push(name);
    }
    progress(total, total, "");
    save_index(instance, &index);
    Ok(written)
}

// ---------------------------------------------------------------- the mods someone added to another client themselves

/// "Better-Cloaks_1.0.1+1.8.9.jar" -> "bettercloaks": how two builds of a jar no catalogue knows are matched.
fn file_key(file: &str) -> String {
    let name = file.rsplit('/').next().unwrap_or(file);
    let cut = name.char_indices().zip(name.chars().skip(1)).find(|((_, a), b)| matches!(a, '-' | '_' | '+') && b.is_ascii_digit()).map(|((i, _), _)| i);
    name_key(cut.map_or_else(|| title_from_file(name), |i| name[..i].to_string()).as_str())
}

/// What a client's own packs put in a mods folder: project ids, SHA-1s and `file_key`s, read from the `.mrpack` files in
/// `packs` whose name `is_own`. None = no pack could be read, so its mods cannot be told from added ones.
fn pack_mods(packs: &Path, is_own: &dyn Fn(&str) -> bool) -> Option<HashSet<String>> {
    let mut own = HashSet::new();
    for e in fs::read_dir(packs).ok()?.flatten() {
        if !is_own(&e.file_name().to_string_lossy()) {
            continue;
        }
        let index = fs::File::open(e.path()).ok().and_then(|f| zip::ZipArchive::new(f).ok()).and_then(|mut z| {
            let mut text = String::new();
            std::io::Read::read_to_string(&mut z.by_name("modrinth.index.json").ok()?, &mut text).ok()?;
            serde_json::from_str::<Value>(&text).ok()
        });
        for f in index.iter().flat_map(|i| i["files"].as_array().into_iter().flatten()) {
            own.insert(s(&f["hashes"], "sha1").to_lowercase());
            own.insert(file_key(&s(f, "path")));
            own.extend(f["downloads"].as_array().into_iter().flatten().filter_map(|u| u.as_str()?.split("cdn.modrinth.com/data/").nth(1)?.split('/').next().map(str::to_string)));
        }
    }
    own.remove("");
    (!own.is_empty()).then_some(own)
}

/// The mods in `m` that `client` put there itself, as in `pack_mods`.
fn client_own(client: &str, m: &crate::imports::ModDir) -> Result<HashSet<String>, String> {
    let up = |n: usize| m.dir.ancestors().nth(n).unwrap_or(&m.dir).to_path_buf();
    let own = match client {
        "OneClient" => pack_mods(&up(3).join("metadata/caches/bundles/bundles"), &|f| f.contains(&format!("-{}-", m.version))),
        "Lunar" => {
            // profiles/<profile>/mods/fabric-<version>, its pack beside `mods`; no pack = Lunar put nothing in
            let is_own = |f: &str| f.ends_with(".mrpack") && (f.contains(&format!("-{}-{}.", m.loader, m.version)) || f == "base-modpack.mrpack");
            let any = fs::read_dir(up(2)).into_iter().flatten().flatten().any(|e| is_own(&e.file_name().to_string_lossy()));
            if any { pack_mods(&up(2), &is_own) } else { Some(HashSet::new()) }
        }
        "Dawn" => fs::read_to_string(up(2).join("dawn-managed-client-mods.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| {
            Some(v["mods"].as_array()?.iter().flat_map(|f| [s(f, "sha1").to_lowercase(), file_key(&s(f, "fileName"))]).filter(|k| !k.is_empty()).collect())
        }),
        _ => Some(HashSet::new()),
    };
    own.ok_or_else(|| format!("{client}’s own mod list couldn’t be read."))
}

/// A jar no catalogue knows, in a folder that doesn't say what it is for: only copied when the jar itself names this version.
/// Other clients' own jars never are.
fn made_for(path: &Path, target: &crate::modrinth::Target) -> bool {
    let read = |name: &str| -> Option<Value> {
        let mut z = zip::ZipArchive::new(fs::File::open(path).ok()?).ok()?;
        let mut text = String::new();
        std::io::Read::read_to_string(&mut z.by_name(name).ok()?, &mut text).ok()?;
        serde_json::from_str(&text).ok()
    };
    let (ids, fits) = if target.loader == "fabric" {
        let Some(v) = read("fabric.mod.json") else { return false };
        let on = &v["depends"]["minecraft"];
        let names = |x: &Value| x.as_str().is_some_and(|x| x.trim_start_matches(['=', '~']) == target.game_version);
        (vec![s(&v, "id")], names(on) || on.as_array().is_some_and(|a| a.iter().any(names)))
    } else {
        let Some(v) = read("mcmod.info") else { return false };
        let list = if v.is_array() { v } else { v["modList"].clone() };
        let list = list.as_array().cloned().unwrap_or_default();
        (list.iter().map(|m| s(m, "modid")).collect(), list.iter().any(|m| s(m, "mcversion") == target.game_version))
    };
    fits && !ids.iter().any(|i| ["sourclient", "feather", "featheropt", "labymod", "optifine"].contains(&i.to_lowercase().as_str()))
}

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Extras {
    pub added: Vec<String>,
    /// "Title: why"
    pub left: Vec<String>,
    /// Mods Sour Client comes with.
    pub had: Vec<String>,
}

/// Bring the mods someone added to `client` into the new profile, from the folders in `from`. Those are only read.
pub(crate) fn import_extra(app: &AppHandle, profile_id: &str, client_name: &str, from: &[crate::imports::ModDir]) -> Result<Extras, String> {
    let state = app.state::<StateHub>().get(&[]).unwrap_or(Value::Null);
    let profile = find_profile(&state, profile_id)?;
    let (instance, target) = (instance_dir(&state, profile), crate::modrinth::profile_target(&state, profile_id)?);
    let client = client()?;
    let api = Modrinth { client: &client, cf: crate::curseforge::Link::for_app(app) };
    let ours = bundled_projects(&state, &target.game_version, &target.loader);
    let _one = INSTALL.lock().unwrap_or_else(|p| p.into_inner());
    let had_own = !crate::java189::own_mods(&instance).is_empty();
    let bundled = bundled(&state, profile);
    let mut done = Ok(Extras::default());
    for m in from {
        match (import_extra_with(&api, &instance, &bundled, &ours, &target, client_name, m), &mut done) {
            (Ok(x), Ok(all)) => {
                all.added.extend(x.added);
                all.left.extend(x.left);
                all.had.extend(x.had);
            }
            (Err(e), _) => {
                done = Err(e);
                break;
            }
            _ => {}
        }
    }
    if let Some(notice) = crate::java189::moved_notice(profile, &instance, had_own) {
        app.state::<crate::PushQueue>().push(app, notice);
    }
    done
}

fn import_extra_with(api: &dyn Api, instance: &Path, bundled: &[Bundled], ours: &HashMap<String, String>, target: &crate::modrinth::Target, client: &str, from: &crate::imports::ModDir) -> Result<Extras, String> {
    let Extras { mut added, mut left, mut had } = Extras::default();
    let jars = scan_dirs(&[(from.dir.clone(), true)], &HashSet::new());
    if jars.is_empty() {
        return Ok(Extras { added, left, had });
    }
    let own = client_own(client, from)?;
    let mut index = json!({ "files": {}, "known": {} });
    let hashes = hashes(&jars, &mut index);
    let jars: Vec<Jar> = jars.into_iter().filter(|j| !own.contains(&file_key(&j.file)) && hashes.get(&j.file).is_some_and(|h| !own.contains(h))).collect();
    identify(api, &jars, &hashes, &mut index);
    let same = target.loader == from.loader && target.game_version == from.version;
    let mut unknown = vec![];
    // Known mods first: they bring their libraries, and a jar no catalogue knows is then only copied when it is missing.
    for j in &jars {
        let k = &index["known"][&hashes[&j.file]];
        let (id, title) = (s(k, "id"), s(k, "title"));
        let title = if title.is_empty() { title_from_file(&j.file) } else { title };
        if k.is_null() {
            left.push(format!("{title}: couldn’t be looked up. Check your connection."));
        } else if !catalogued(k) {
            unknown.push(j);
        } else if own.contains(&id) {
            continue;
        } else if ours.contains_key(&id) {
            had.push(title);
        } else {
            let exact = Some(s(k, "versionId")).filter(|v| same && !v.is_empty());
            let done = install(api, instance, bundled, target, &id, exact.as_deref(), &|_, _, _| {});
            match done {
                Ok(_) => added.push(title),
                Err(e) => left.push(format!("{title}: {}", readable(e))),
            }
        }
    }
    for j in unknown {
        let to = instance.join("mods").join(&j.file);
        if !same && !(from.version.is_empty() && made_for(&j.path, target)) {
            left.push(format!("{}: isn’t on Modrinth or CurseForge, and it may not work with this version.", title_from_file(&j.file)));
        } else if !to.exists() {
            match fs::create_dir_all(instance.join("mods")).and_then(|_| fs::copy(&j.path, &to)) {
                Ok(_) => added.push(title_from_file(&j.file)),
                Err(e) => left.push(format!("{}: {e}", title_from_file(&j.file))),
            }
        }
    }
    Ok(Extras { added, left, had })
}

// ---------------------------------------------------------------- updates, rollback, pins

/// Pins are kept by project id when the jar is known (so they survive the file name changing), else by file name.
fn is_pinned(index: &Value, file: &str, project: &str) -> bool {
    (!project.is_empty() && index["pinned"][project].as_bool() == Some(true)) || index["pinned"][file].as_bool() == Some(true)
}

fn pin(instance: &Path, key: &str, pinned: bool) -> Result<(), String> {
    let jars = scan(instance);
    let jar = jars.iter().find(|j| j.file == key && !j.core).ok_or_else(|| format!("{key} isn’t a mod that can be pinned."))?;
    let mut index = load_index(instance);
    let hashes = hashes(std::slice::from_ref(jar), &mut index);
    let project = hashes.get(&jar.file).map(|h| s(&index["known"][h], "id")).unwrap_or_default();
    let pins = obj(&mut index, "pinned");
    pins.remove(key);
    if !project.is_empty() {
        pins.remove(&project);
    }
    if pinned {
        pins.insert(if project.is_empty() { key.to_string() } else { project }, Value::from(true));
    }
    // hashes() above only saw this one jar and dropped every other file's cache row: put them back.
    let mut full = load_index(instance);
    full["pinned"] = index["pinned"].clone();
    if let Some(f) = index["files"].as_object() {
        for (k, v) in f {
            obj(&mut full, "files").insert(k.clone(), v.clone());
        }
    }
    save_index(instance, &full);
    Ok(())
}

fn channels(installed: &str) -> Vec<&'static str> {
    match installed {
        "alpha" => vec!["release", "beta", "alpha"],
        "beta" => vec!["release", "beta"],
        _ => vec!["release"],
    }
}

/// `[{key, from, to, changelog}]` for every known, unpinned, user-added jar with a newer version for this profile.
fn check_updates(api: &dyn Api, instance: &Path, target: &crate::modrinth::Target, bundled: &[Bundled]) -> Result<Vec<Value>, String> {
    let _ = bundled;
    let jars = scan(instance);
    let mut index = load_index(instance);
    let hashes = hashes(&jars, &mut index);
    identify(api, &jars, &hashes, &mut index);
    let mut groups: Vec<(Vec<&'static str>, Vec<String>)> = vec![];
    let mut asked: Vec<(&Jar, String)> = vec![];
    let mut cf_asked: Vec<(&Jar, String)> = vec![];
    for j in jars.iter().filter(|j| !j.core) {
        let Some(h) = hashes.get(&j.file) else { continue };
        let k = &index["known"][h];
        if !catalogued(k) || is_pinned(&index, &j.file, &s(k, "id")) {
            continue;
        }
        if s(k, "source") == "curseforge" {
            cf_asked.push((j, h.clone()));
            continue;
        }
        let ch = channels(&s(k, "channel"));
        match groups.iter_mut().find(|(c, _)| *c == ch) {
            Some((_, hs)) => hs.push(h.clone()),
            None => groups.push((ch, vec![h.clone()])),
        }
        asked.push((j, h.clone()));
    }
    let mut found: Map<String, Value> = Map::new();
    for (ch, hs) in &groups {
        let body = json!({ "hashes": hs, "algorithm": "sha1", "loaders": [target.loader], "game_versions": [target.game_version], "version_types": ch });
        let answer = api.post(&format!("{API}/version_files/update"), &body)?;
        for (h, v) in answer.as_object().into_iter().flatten() {
            found.insert(h.clone(), v.clone());
        }
    }
    let mut items = vec![];
    let mut updates = Map::new();
    for (j, h) in &asked {
        let k = &index["known"][h];
        let Some(v) = found.get(h) else { continue };
        let newer_date = s(k, "date").is_empty() || s(v, "date_published") > s(k, "date");
        if s(v, "id") == s(k, "versionId") || !newer_date || !channels(&s(k, "channel")).contains(&s(v, "version_type").as_str()) {
            continue;
        }
        let item = json!({ "key": j.file, "from": s(k, "version"), "to": s(v, "version_number"), "changelog": s(v, "changelog") });
        updates.insert(h.clone(), json!({ "project": s(k, "id"), "from": s(k, "version"), "to": s(v, "version_number"), "toVersionId": s(v, "id"), "changelog": s(v, "changelog"), "checked": now_ms() }));
        items.push(item);
    }
    // CurseForge: `latestFile` per project for this profile, best effort (an unavailable proxy offers nothing).
    let ids: Vec<String> = cf_asked.iter().map(|(_, h)| s(&index["known"][h], "id")).collect();
    let latest = cf_latest(api, &ids, target);
    for (j, h) in &cf_asked {
        let k = &index["known"][h];
        let Some((to_id, to)) = latest.get(&s(k, "id")).and_then(|lf| cf_newer(k, lf)) else { continue };
        let project = s(k, "id");
        let changelog = api.cf_get(&format!("/curseforge/mods/{}/files/{}/changelog", enc(&project[CF.len()..]), enc(&to_id))).map(|c| s(&c, "changelogHtml")).unwrap_or_default();
        items.push(json!({ "key": j.file, "from": s(k, "version"), "to": to, "changelog": changelog }));
        updates.insert(h.clone(), json!({ "project": project, "from": s(k, "version"), "to": to, "toVersionId": to_id, "changelog": changelog, "checked": now_ms() }));
    }
    index["updates"] = Value::Object(updates);
    save_index(instance, &index);
    Ok(items)
}

/// `cf:<id>` -> its `latestFile` for this profile (`POST /curseforge/mods`, 100 ids a call). Errors give nothing.
fn cf_latest(api: &dyn Api, ids: &[String], target: &crate::modrinth::Target) -> HashMap<String, Value> {
    let mut bare: Vec<&str> = ids.iter().filter_map(|i| i.strip_prefix(CF)).collect();
    bare.sort();
    bare.dedup();
    let mut out = HashMap::new();
    for chunk in bare.chunks(100) {
        let body = json!({ "ids": chunk, "gameVersion": target.game_version, "loader": target.loader });
        let Ok(found) = api.cf_post("/curseforge/mods", &body) else { break };
        for m in found["mods"].as_array().into_iter().flatten().filter(|m| m["latestFile"].is_object()) {
            out.insert(format!("{CF}{}", crate::curseforge::st(m, "id")), m["latestFile"].clone());
        }
    }
    out
}

/// (file id, label) when `latest` is newer than the installed CurseForge file and on a channel it may move to.
/// CurseForge file ids only ever grow, so a bigger id is a newer upload.
fn cf_newer(k: &Value, latest: &Value) -> Option<(String, String)> {
    let (have, to) = (s(k, "versionId"), crate::curseforge::st(latest, "fileId"));
    let newer = match (have.parse::<u64>(), to.parse::<u64>()) {
        (Ok(a), Ok(b)) => b > a,
        _ => false,
    };
    let channel = s(latest, "channel");
    (newer && channels(&s(k, "channel")).contains(&channel.as_str())).then(|| (to, title_from_file(&s(latest, "fileName"))))
}

/// Apply the updates `checkUpdates` recorded: `keys` (file names), or every unpinned one. One failing mod does not
/// stop the rest. Returns (files written, [{key, error}]).
fn update(
    api: &dyn Api,
    instance: &Path,
    bundled: &[Bundled],
    target: &crate::modrinth::Target,
    keys: Option<&[String]>,
    progress: &dyn Fn(usize, usize, &str),
) -> (Vec<String>, Vec<Value>) {
    let jars = scan(instance);
    let mut index = load_index(instance);
    let hashes = hashes(&jars, &mut index);
    let mut todo: Vec<(String, String, String, String)> = vec![]; // key, project, version id, title
    let mut failed = vec![];
    for j in jars.iter().filter(|j| !j.core) {
        if keys.is_some_and(|ks| !ks.contains(&j.file)) {
            continue;
        }
        let Some(h) = hashes.get(&j.file) else { continue };
        let (u, k) = (&index["updates"][h], &index["known"][h]);
        if !u.is_object() || (keys.is_none() && is_pinned(&index, &j.file, &s(k, "id"))) {
            continue;
        }
        todo.push((j.file.clone(), s(u, "project"), s(u, "toVersionId"), s(k, "title")));
    }
    for k in keys.into_iter().flatten() {
        if !todo.iter().any(|t| &t.0 == k) {
            failed.push(json!({ "key": k, "error": "No update is waiting for it - check for updates first." }));
        }
    }
    let mut written = vec![];
    let total = todo.len();
    for (i, (key, project, version, title)) in todo.iter().enumerate() {
        progress(i, total, title);
        match install(api, instance, bundled, target, project, Some(version), &|_, _, _| {}) {
            Ok(files) => written.extend(files),
            Err(e) => failed.push(json!({ "key": key, "error": readable(e) })),
        }
    }
    progress(total, total, "");
    (written, failed)
}

/// Any version, older or newer (the Versions dialog). `keep` pins the project afterwards; false leaves it unpinned.
#[allow(clippy::too_many_arguments)]
fn rollback(
    api: &dyn Api,
    instance: &Path,
    bundled: &[Bundled],
    target: &crate::modrinth::Target,
    key: &str,
    version: &str,
    keep: bool,
    progress: &dyn Fn(usize, usize, &str),
) -> Result<Vec<String>, String> {
    if version.trim().is_empty() {
        return Err("mods.rollback needs a versionId.".into());
    }
    let jars = scan(instance);
    let jar = jars.iter().find(|j| j.file == key && !j.core).ok_or_else(|| format!("{key} is no longer in the mods folder."))?;
    let mut index = load_index(instance);
    let hashes = hashes(&jars, &mut index);
    let project = hashes.get(&jar.file).map(|h| s(&index["known"][h], "id")).filter(|p| !p.is_empty()).ok_or_else(|| format!("{key} was added from a file, so it has no other versions to switch to."))?;
    let written = install(api, instance, bundled, target, &project, Some(version), progress)?;
    let mut index = load_index(instance);
    let pins = obj(&mut index, "pinned");
    pins.remove(key);
    if keep {
        pins.insert(project, Value::from(true));
    } else {
        pins.remove(&project);
    }
    save_index(instance, &index);
    Ok(written)
}

// ---------------------------------------------------------------- policy

fn backups_dir(instance: &Path) -> PathBuf {
    instance.join("mods-backups").join(chrono::Local::now().format("%Y-%m-%d").to_string())
}

fn global_policy_path(data_dir: &Path) -> PathBuf {
    data_dir.join("mods-policy.json")
}

fn default_policy() -> Map<String, Value> {
    json!({ "updates": "auto", "fix": true, "backup": true }).as_object().unwrap().clone()
}

/// Set `updates` / `fix` / `backup` from `request` onto `into`; with `clearable`, a null value removes the key.
fn apply_policy(into: &mut Map<String, Value>, request: &Value, clearable: bool) -> Result<(), String> {
    for key in ["updates", "fix", "backup"] {
        let Some(v) = request.get(key) else { continue };
        match (key, v) {
            (_, Value::Null) if clearable => {
                into.remove(key);
            }
            ("updates", Value::String(u)) if matches!(u.as_str(), "auto" | "ask" | "off") => {
                into.insert(key.into(), v.clone());
            }
            ("fix" | "backup", Value::Bool(_)) => {
                into.insert(key.into(), v.clone());
            }
            _ => return Err(format!("mods.policy.set: {key} can’t be {v}.")),
        }
    }
    Ok(())
}

fn set_policy(path: &Path, request: &Value, clearable: bool) -> Result<(), String> {
    let mut cur = fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default();
    apply_policy(&mut cur, request, clearable)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::write(path, serde_json::to_string_pretty(&cur).unwrap_or_default()).map_err(|e| format!("{}: {e}", path.display()))
}

fn global_policy(data_dir: &Path) -> Map<String, Value> {
    let mut out = default_policy();
    let saved = fs::read_to_string(global_policy_path(data_dir)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    if let Some(saved) = saved {
        let _ = apply_policy(&mut out, &saved, false);
    }
    out
}

/// `{updates, fix, backup, own: {the keys this profile sets}}`.
fn profile_policy(data_dir: &Path, instance: &Path) -> Value {
    let mut out = global_policy(data_dir);
    let own = load_index(instance)["policy"].as_object().cloned().unwrap_or_default();
    let _ = apply_policy(&mut out, &Value::Object(own.clone()), false);
    out.insert("own".into(), Value::Object(own));
    Value::Object(out)
}

/// The instance's effective policy; its data dir is `<dataDir>/instances/<name>` two levels up.
fn effective_policy(instance: &Path) -> Value {
    match instance.parent().and_then(Path::parent) {
        Some(data_dir) => profile_policy(data_dir, instance),
        None => Value::Object(default_policy()),
    }
}

// ---------------------------------------------------------------- the Play-time pass and auto-fix

/// The `game.prepare` step `"mods"`: `{instance, profile:{modLoader, gameVersion}}`. Returns the launch-log lines.
/// Never fails: whatever goes wrong is a line, and the launch goes on.
pub fn play_pass(app: &AppHandle, ask: &Value) -> Vec<String> {
    let state = app.state::<StateHub>().get(&[]).unwrap_or(Value::Null);
    let instance = PathBuf::from(s(ask, "instance"));
    let profile = state["profiles"].as_array().into_iter().flatten().find(|p| instance_dir(&state, p) == instance).cloned();
    let push = |v: Value| app.state::<crate::PushQueue>().push(app, v);
    let Some(profile) = profile else { return vec![format!("Mods: no profile uses {}; skipped.", instance.display())] };
    let Ok(target) = crate::modrinth::profile_target(&state, &s(&profile, "id")) else { return vec![] };
    let client = match client() {
        Ok(c) => c,
        Err(e) => return vec![format!("Mods: skipped ({e}).")],
    };
    let api = Modrinth { client: &client, cf: crate::curseforge::Link::for_app(app) };
    let _one = INSTALL.lock().unwrap_or_else(|p| p.into_inner());
    let (mut lines, pushes) = pass(&api, &instance, &bundled(&state, &profile), &target, &s(&profile, "id"));
    for p in pushes {
        push(p);
    }
    let mut rows = list(&api, &instance, &bundled(&state, &profile));
    localize_icons(&api, &mut rows, &icons_dir());
    let titles = new_optimization_mods(&instance, &rows);
    push(json!({ "type": "mods.installed", "profileId": s(&profile, "id"), "rows": rows }));
    if !titles.is_empty() {
        lines.push(format!("Mods: optimization mods the player added: {}.", titles.join(", ")));
        push(json!({ "type": "mods.optimization", "profileId": s(&profile, "id"), "titles": titles }));
    }
    lines
}

/// The player's switched-on optimization mods this profile was not warned about yet, now marked as warned.
fn new_optimization_mods(instance: &Path, rows: &[Value]) -> Vec<String> {
    let mut index = load_index(instance);
    let warned = obj(&mut index, "optimizationWarned");
    let mut titles = vec![];
    for r in rows.iter().filter(|r| r["optimization"] == true && r["enabled"] == true) {
        if warned.insert(s(r, "id"), Value::from(true)).is_none() {
            titles.push(s(r, "title"));
        }
    }
    if !titles.is_empty() {
        save_index(instance, &index);
    }
    titles
}

/// Modrinth files these mods under `optimization`, CurseForge under `Performance`.
fn is_optimization(project: &Value) -> bool {
    project["categories"].as_array().into_iter().flatten().filter_map(Value::as_str).any(|c| c == "optimization" || c == "Performance")
}

/// The pass itself (testable): log lines, and the pushes to send.
fn pass(api: &dyn Api, instance: &Path, bundled: &[Bundled], target: &crate::modrinth::Target, profile_id: &str) -> (Vec<String>, Vec<Value>) {
    let started = std::time::Instant::now();
    let policy = effective_policy(instance);
    let mut lines = vec![];
    let mut pushes = vec![];
    let mut items: Vec<Value> = vec![];
    let fixing = policy["fix"].as_bool().unwrap_or(true);
    if fixing {
        items.extend(repair_damaged(api, instance, bundled, target, &mut lines));
        items.extend(crash_fix(api, instance, bundled, target, &mut lines, now_ms()));
    }
    match policy["updates"].as_str().unwrap_or("auto") {
        "off" => {}
        mode => match check_updates(api, instance, target, bundled) {
            Err(e) => lines.push(format!("Mods: couldn’t check for updates ({e}).")),
            Ok(found) if found.is_empty() => {}
            Ok(found) if mode == "ask" => {
                lines.push(format!("Mods: {} update(s) waiting for the player.", found.len()));
                pushes.push(json!({ "type": "mods.updates", "profileId": profile_id, "items": found }));
            }
            Ok(found) => {
                let (_, failed) = update(api, instance, bundled, target, None, &|_, _, _| {});
                for f in &found {
                    let error = failed.iter().find(|x| x["key"] == f["key"]).map(|x| s(x, "error"));
                    match error {
                        Some(e) => lines.push(format!("Mods: couldn’t update {} ({e}).", s(f, "key"))),
                        None => {
                            lines.push(format!("Mods: updated {} {} -> {}.", s(f, "key"), s(f, "from"), s(f, "to")));
                            items.push(json!({ "title": title_from_file(&s(f, "key")), "detail": format!("Updated {} to {}.", s(f, "from"), s(f, "to")), "kind": "update", "ops": [] }));
                        }
                    }
                }
            }
        },
    }
    if fixing {
        items.extend(fix(api, instance, bundled, target, &mut lines));
    }
    if !items.is_empty() {
        let report = save_report(instance, items);
        pushes.push(json!({ "type": "mods.fixed", "profileId": profile_id, "items": report }));
    }
    lines.push(format!("Mods checked in {} ms.", started.elapsed().as_millis()));
    (lines, pushes)
}

fn move_file(from: &Path, to_dir: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(to_dir).map_err(|e| format!("{}: {e}", to_dir.display()))?;
    let to = to_dir.join(from.file_name().unwrap_or_default());
    fs::rename(from, &to).map_err(|e| format!("{} is in use ({e}).", from.display()))?;
    Ok(to)
}

fn op(from: &Path, to: &Path) -> Value {
    json!({ "move": { "from": from.display().to_string(), "to": to.display().to_string() } })
}

/// The repair fixes (the numbered list in the module doc). Each item: `{title, detail, kind, ops}` (ops are how
/// undo puts it back).
fn fix(api: &dyn Api, instance: &Path, bundled: &[Bundled], target: &crate::modrinth::Target, lines: &mut Vec<String>) -> Vec<Value> {
    let mut items = vec![];
    let jars = scan(instance);
    let mut index = load_index(instance);
    let hashes = hashes(&jars, &mut index);
    identify(api, &jars, &hashes, &mut index);
    save_index(instance, &index);
    let known = |j: &Jar| hashes.get(&j.file).map(|h| index["known"][h].clone()).filter(catalogued);
    let user: Vec<(&Jar, Value)> = jars.iter().filter(|j| !j.core).filter_map(|j| known(j).map(|k| (j, k))).collect();
    let mut gone: HashSet<String> = HashSet::new();

    // 1. Two jars of one project (both on): keep the newer.
    let mut by_project: HashMap<String, Vec<&(&Jar, Value)>> = HashMap::new();
    for u in user.iter().filter(|(j, _)| j.enabled) {
        by_project.entry(s(&u.1, "id")).or_default().push(u);
    }
    for (_, mut group) in by_project.into_iter().filter(|(_, g)| g.len() > 1) {
        group.sort_by(|a, b| (s(&b.1, "date"), b.0.mtime).cmp(&(s(&a.1, "date"), a.0.mtime)));
        let keep = group[0];
        for (j, k) in group.iter().skip(1).map(|u| (&u.0, &u.1)) {
            match move_file(&j.path, &backups_dir(instance)) {
                Ok(to) => {
                    gone.insert(j.file.clone());
                    lines.push(format!("Mods: {} was in the folder twice; kept {}.", s(k, "title"), s(&keep.1, "version")));
                    items.push(json!({ "title": s(k, "title"), "detail": format!("Two copies were installed. Kept {}, moved {} to Backups.", s(&keep.1, "version"), s(k, "version")), "kind": "duplicate", "ops": [op(&j.path, &to)] }));
                }
                Err(e) => lines.push(format!("Mods: couldn’t remove the second copy of {} ({e}).", s(k, "title"))),
            }
        }
    }

    // The versions of what is left, for loaders and dependencies (one request).
    let left: Vec<&(&Jar, Value)> = user.iter().filter(|(j, _)| j.enabled && !gone.contains(&j.file)).collect();
    let ids: Vec<String> = left.iter().filter(|(_, k)| s(k, "source") == "modrinth").map(|(_, k)| s(k, "versionId")).filter(|v| !v.is_empty()).collect();
    let mut versions: HashMap<String, Value> = HashMap::new();
    if !ids.is_empty() {
        match api.get(&format!("{API}/versions?ids={}", enc(&Value::from(ids).to_string()))) {
            Ok(list) => versions.extend(list.as_array().into_iter().flatten().map(|v| (s(v, "id"), v.clone()))),
            Err(e) => {
                lines.push(format!("Mods: couldn’t check the mods against this profile ({e})."));
                return items;
            }
        }
    }
    // CurseForge jars carry their loaders, game versions and required deps in the index entry. Their version ids
    // are CurseForge file ids, kept apart from Modrinth's by the `cf:` key.
    let version_key = |k: &Value| if s(k, "source") == "curseforge" { format!("{CF}{}", s(k, "versionId")) } else { s(k, "versionId") };
    for (_, k) in left.iter().map(|u| (&u.0, &u.1)).filter(|(_, k)| s(k, "source") == "curseforge") {
        versions.insert(version_key(k), k.clone());
    }
    if versions.is_empty() {
        return items;
    }
    let line_of = |g: &str| g.split('.').take(2).collect::<Vec<_>>().join(".");

    // 2. Made for another loader / another 1.x line: turn off.
    let mut off: HashSet<String> = HashSet::new();
    for (j, k) in left.iter().map(|u| (&u.0, &u.1)) {
        let Some(v) = versions.get(&version_key(k)) else { continue };
        let loaders: Vec<String> = v["loaders"].as_array().into_iter().flatten().filter_map(|l| l.as_str().map(str::to_string)).collect();
        let games: Vec<String> = v["game_versions"].as_array().into_iter().flatten().filter_map(|g| g.as_str().map(str::to_string)).collect();
        let why = if !loaders.is_empty() && !loaders.iter().any(|l| l == &target.loader) {
            Some(format!("It’s made for {}, and this profile uses {}.", title_case_list(&loaders), title_case_list(std::slice::from_ref(&target.loader))))
        } else if !games.is_empty() && !games.iter().any(|g| line_of(g) == line_of(&target.game_version)) {
            Some(format!("It’s made for Minecraft {}, and this profile is {}.", games.last().cloned().unwrap_or_default(), target.game_version))
        } else {
            None
        };
        let Some(why) = why else { continue };
        match move_file(&j.path, &instance.join("mods-disabled")) {
            Ok(to) => {
                off.insert(s(k, "id"));
                lines.push(format!("Mods: turned off {} - {why}", s(k, "title")));
                items.push(json!({ "title": s(k, "title"), "detail": format!("Turned off. {why}"), "kind": "wrong-version", "ops": [op(&j.path, &to)] }));
            }
            Err(e) => lines.push(format!("Mods: couldn’t turn off {} ({e}).", s(k, "title"))),
        }
    }

    // 3. Required dependencies: switched off -> back on; missing -> installed.
    let on: HashSet<String> = user.iter().filter(|(j, k)| j.enabled && !gone.contains(&j.file) && !off.contains(&s(k, "id"))).map(|(_, k)| s(k, "id")).collect();
    let mut needed: Vec<(String, String)> = vec![]; // (project, needed by)
    for (_, k) in left.iter().map(|u| (&u.0, &u.1)).filter(|(_, k)| !off.contains(&s(k, "id"))) {
        let Some(v) = versions.get(&version_key(k)) else { continue };
        for d in v["dependencies"].as_array().into_iter().flatten().filter(|d| s(d, "dependency_type") == "required") {
            let p = s(d, "project_id");
            let ours = bundled_dep(bundled, &p, &s(d, "title"));
            if !p.is_empty() && !on.contains(&p) && !ours && !needed.iter().any(|(n, _)| n == &p) {
                needed.push((p, s(k, "title")));
            }
        }
    }
    for (p, by) in needed {
        let disabled = user.iter().find(|(j, k)| !j.enabled && s(k, "id") == p);
        if let Some((j, k)) = disabled {
            match move_file(&j.path, &instance.join("mods")) {
                Ok(to) => {
                    lines.push(format!("Mods: turned {} back on - {by} needs it.", s(k, "title")));
                    items.push(json!({ "title": s(k, "title"), "detail": format!("Turned back on: {by} needs it."), "kind": "dependency", "ops": [op(&j.path, &to)] }));
                }
                Err(e) => lines.push(format!("Mods: couldn’t turn {} back on ({e}).", s(k, "title"))),
            }
            continue;
        }
        match install(api, instance, bundled, target, &p, None, &|_, _, _| {}) {
            Ok(files) => {
                let ops: Vec<Value> = files.iter().map(|f| json!({ "added": instance.join("mods").join(f).display().to_string() })).collect();
                let names = files.iter().map(|f| title_from_file(f)).collect::<Vec<_>>().join(", ");
                lines.push(format!("Mods: installed {names} - {by} needs it."));
                items.push(json!({ "title": names, "detail": format!("Installed: {by} needs it."), "kind": "dependency", "ops": ops }));
            }
            Err(e) => lines.push(format!("Mods: {by} needs a mod that couldn’t be installed ({}).", readable(e))),
        }
    }
    items
}

/// Spec fix 1. Compares each jar's hash now with the one the index recorded under the same name.
fn repair_damaged(api: &dyn Api, instance: &Path, bundled: &[Bundled], target: &crate::modrinth::Target, lines: &mut Vec<String>) -> Vec<Value> {
    let before = load_index(instance);
    let jars = scan(instance);
    let mut index = before.clone();
    let hashes = hashes(&jars, &mut index);
    identify(api, &jars, &hashes, &mut index);
    save_index(instance, &index);
    let mut items = vec![];
    for j in jars.iter().filter(|j| !j.core && j.enabled) {
        let old = s(&before["files"][&j.file], "sha1");
        let Some(new) = hashes.get(&j.file) else { continue };
        let was = index["known"][&old].clone();
        if old.is_empty() || &old == new || !catalogued(&was) || catalogued(&index["known"][new]) {
            continue;
        }
        let title = s(&was, "title");
        let Ok(moved) = move_file(&j.path, &backups_dir(instance)) else { continue };
        match install(api, instance, bundled, target, &s(&was, "id"), Some(&s(&was, "versionId")), &|_, _, _| {}) {
            Ok(_) => {
                // Not undoable: undo would only put the broken file back. The damaged copy stays in Backups.
                lines.push(format!("Mods: {title} was damaged; downloaded {} again.", s(&was, "version")));
                items.push(json!({ "title": title, "detail": format!("The file was damaged, so {} was downloaded again.", s(&was, "version")), "kind": "damaged", "ops": [] }));
            }
            Err(e) => {
                let _ = fs::rename(&moved, &j.path);
                lines.push(format!("Mods: {title} looks damaged and couldn’t be downloaded again ({e})."));
            }
        }
    }
    items
}

/// The newest crash evidence written after `since` (ms): a crash report, or a latest.log whose loader refused mods.
fn newest_crash(instance: &Path, since: i64) -> Option<String> {
    let modified = |p: &Path| fs::metadata(p).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0);
    let mut found: Vec<(i64, PathBuf)> = fs::read_dir(instance.join("crash-reports"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "txt"))
        .map(|p| (modified(&p), p))
        .filter(|(t, _)| *t > since)
        .collect();
    let log = instance.join("logs").join("latest.log");
    if modified(&log) > since {
        if let Ok(text) = fs::read(&log).map(|b| String::from_utf8_lossy(&b).into_owned()) {
            if text.contains("Incompatible mods found") || text.contains("Mod resolution failed") {
                found.push((modified(&log), log));
            }
        }
    }
    found.sort();
    found.pop().and_then(|(_, p)| fs::read(p).ok()).map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// What a jar says about itself: its classes, and its mod ids (fabric.mod.json `id`, mcmod.info `modid`).
fn jar_identity(path: &Path) -> (HashSet<String>, HashSet<String>) {
    let mut classes = HashSet::new();
    let mut ids = HashSet::new();
    let Ok(mut zip) = fs::File::open(path).map_err(|_| ()).and_then(|f| zip::ZipArchive::new(f).map_err(|_| ())) else { return (classes, ids) };
    for name in zip.file_names() {
        if let Some(c) = name.strip_suffix(".class") {
            classes.insert(c.replace('/', "."));
        }
    }
    let mut read = |name: &str| -> Option<Value> {
        let mut entry = zip.by_name(name).ok()?;
        let mut text = String::new();
        std::io::Read::read_to_string(&mut entry, &mut text).ok()?;
        serde_json::from_str(&text).ok()
    };
    if let Some(v) = read("fabric.mod.json") {
        ids.insert(s(&v, "id"));
    }
    if let Some(v) = read("mcmod.info") {
        let list = if v.is_array() { v.clone() } else { v["modList"].clone() };
        for m in list.as_array().into_iter().flatten() {
            ids.insert(s(m, "modid"));
        }
    }
    ids.remove("");
    (classes, ids)
}

/// The player's jar a crash names: the first stack frame inside one (class entry, or Mixin's `$modid$` in a merged
/// method name), or for a Fabric resolution failure the first `Mod 'Name' (id)` that is one of theirs.
fn blame<'a>(text: &str, jars: &'a [(Jar, HashSet<String>, HashSet<String>)]) -> Option<&'a Jar> {
    let by_id = |id: &str| jars.iter().find(|(_, _, ids)| ids.contains(id)).map(|(j, _, _)| j);
    if text.contains("Incompatible mods found") || text.contains("Mod resolution failed") {
        for part in text.split("Mod '").skip(1) {
            let id = part.split_once("' (").and_then(|(_, rest)| rest.split_once(')')).map(|(id, _)| id.to_string());
            if let Some(j) = id.as_deref().and_then(by_id) {
                return Some(j);
            }
        }
    }
    for line in text.lines() {
        let Some(frame) = line.trim().strip_prefix("at ") else { continue };
        let frame = frame.split('(').next().unwrap_or("");
        let Some((class, method)) = frame.rsplit_once('.') else { continue };
        let mixin = ["handler$", "redirect$", "modify$", "wrapOperation$", "localvar$", "wrapWithCondition$"];
        if mixin.iter().any(|m| method.starts_with(m)) {
            if let Some(j) = method.split('$').nth(2).and_then(by_id) {
                return Some(j);
            }
        }
        if let Some((j, _, _)) = jars.iter().find(|(_, classes, _)| classes.contains(class)) {
            return Some(j);
        }
    }
    None
}

/// Spec fix 5: a crash since the last pass names a player's mod; update it if Modrinth has newer, else turn it off.
fn crash_fix(api: &dyn Api, instance: &Path, bundled: &[Bundled], target: &crate::modrinth::Target, lines: &mut Vec<String>, now: i64) -> Vec<Value> {
    let mut index = load_index(instance);
    let since = index["lastCrashSeen"].as_i64().unwrap_or(now - RECHECK_UNKNOWN_MS);
    index["lastCrashSeen"] = Value::from(now);
    save_index(instance, &index);
    let Some(text) = newest_crash(instance, since) else { return vec![] };
    let jars: Vec<(Jar, HashSet<String>, HashSet<String>)> = scan(instance)
        .into_iter()
        .filter(|j| !j.core && j.enabled)
        .map(|j| {
            let (classes, ids) = jar_identity(&j.path);
            (j, classes, ids)
        })
        .collect();
    let Some(jar) = blame(&text, &jars).cloned() else {
        lines.push("Mods: the game crashed last time, but not inside one of the added mods.".into());
        return vec![];
    };
    let mut index = load_index(instance);
    let hashes = hashes(std::slice::from_ref(&jar), &mut index);
    identify(api, std::slice::from_ref(&jar), &hashes, &mut index);
    let k = hashes.get(&jar.file).map(|h| index["known"][h].clone()).filter(catalogued);
    let title = k.as_ref().map(|k| s(k, "title")).filter(|t| !t.is_empty()).unwrap_or_else(|| title_from_file(&jar.file));
    // Something newer for this profile, on the jar's own channel rules?
    if let (Some(k), Some(h)) = (&k, hashes.get(&jar.file)) {
        let body = json!({ "hashes": [h], "algorithm": "sha1", "loaders": [target.loader], "game_versions": [target.game_version], "version_types": channels(&s(k, "channel")) });
        let newer = if s(k, "source") == "curseforge" {
            cf_latest(api, &[s(k, "id")], target).get(&s(k, "id")).and_then(|lf| cf_newer(k, lf)).map(|(id, label)| json!({ "id": id, "version_number": label }))
        } else {
            api.post(&format!("{API}/version_files/update"), &body).ok().and_then(|a| a.get(h).cloned()).filter(|v| s(v, "id") != s(k, "versionId") && (s(k, "date").is_empty() || s(v, "date_published") > s(k, "date")))
        };
        if let Some(v) = newer {
            let backup = backups_dir(instance).join(&jar.file);
            let keep = effective_policy(instance)["backup"].as_bool().unwrap_or(true);
            match install(api, instance, bundled, target, &s(k, "id"), Some(&s(&v, "id")), &|_, _, _| {}) {
                Ok(files) => {
                    let mut ops: Vec<Value> = if keep { vec![op(&jar.path, &backup)] } else { vec![] };
                    ops.extend(files.iter().map(|f| json!({ "added": instance.join("mods").join(f).display().to_string() })));
                    let to = s(&v, "version_number");
                    lines.push(format!("Mods: {title} crashed the game last time; updated it to {to}."));
                    return vec![json!({ "title": title, "detail": format!("It crashed the game last time. Version {to} is newer, so it was updated."), "kind": "crash", "ops": ops })];
                }
                Err(e) => lines.push(format!("Mods: {title} crashed the game last time and couldn’t be updated ({e}).")),
            }
        }
    }
    match move_file(&jar.path, &instance.join("mods-disabled")) {
        Ok(to) => {
            lines.push(format!("Mods: {title} crashed the game last time; turned it off."));
            vec![json!({ "title": title, "detail": "It crashed the game last time and has no newer version for this profile. It was disabled.", "kind": "crash", "ops": [op(&jar.path, &to)] })]
        }
        Err(e) => {
            lines.push(format!("Mods: {title} crashed the game last time and couldn’t be turned off ({e})."));
            vec![]
        }
    }
}

fn title_case_list(names: &[String]) -> String {
    names
        .iter()
        .map(|n| match n.as_str() {
            "neoforge" => "NeoForge".to_string(),
            other => {
                let mut c = other.chars();
                c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
            }
        })
        .collect::<Vec<_>>()
        .join(" / ")
}

/// Keep `items` as the last report (with their undo ops) and return what the page sees.
fn save_report(instance: &Path, items: Vec<Value>) -> Value {
    let mut index = load_index(instance);
    let public = public_report(&Value::from(items.clone()));
    if !items.is_empty() {
        index["fixReport"] = json!({ "at": now_ms(), "items": items });
        save_index(instance, &index);
    }
    public
}

fn public_report(items: &Value) -> Value {
    Value::from(
        items
            .as_array()
            .into_iter()
            .flatten()
            .map(|i| json!({ "title": i["title"], "detail": i["detail"], "kind": i["kind"], "undoable": i["ops"].as_array().is_some_and(|o| !o.is_empty()) }))
            .collect::<Vec<_>>(),
    )
}

/// Put back what the last report changed: moves are reversed; an installed jar goes to Backups (never deleted).
fn undo_fixes(instance: &Path) -> Result<usize, String> {
    let mut index = load_index(instance);
    let items = index["fixReport"]["items"].as_array().cloned().unwrap_or_default();
    let mut undone = 0;
    let mut errors = vec![];
    for item in items.iter().rev() {
        for o in item["ops"].as_array().into_iter().flatten().rev() {
            let result = if let Some(m) = o.get("move") {
                let (from, to) = (PathBuf::from(s(m, "from")), PathBuf::from(s(m, "to")));
                if to.is_file() {
                    fs::rename(&to, &from).map_err(|e| format!("{}: {e}", to.display()))
                } else {
                    Ok(())
                }
            } else if let Some(added) = o["added"].as_str() {
                let added = PathBuf::from(added);
                if added.is_file() { move_file(&added, &backups_dir(instance)).map(|_| ()) } else { Ok(()) }
            } else {
                Ok(())
            };
            match result {
                Ok(()) => undone += 1,
                Err(e) => errors.push(e),
            }
        }
    }
    if !errors.is_empty() {
        return Err(format!("Some fixes couldn’t be put back: {}", errors.join("; ")));
    }
    index["fixReport"] = Value::Null;
    save_index(instance, &index);
    Ok(undone)
}

// ---------------------------------------------------------------- icons

fn icons_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("SOUR_MOD_ICONS") {
        return PathBuf::from(d);
    }
    crate::install::cache_base().join("SourClient").join("mod-icons")
}

fn icon_file(dir: &Path, url: &str) -> PathBuf {
    let mut d = crate::http::Digest::new("SHA-1").expect("SHA-1");
    let _ = d.update(url.as_bytes());
    let name: String = d.hex().unwrap_or_default().chars().take(20).collect();
    let path_part = url.split(['?', '#']).next().unwrap_or("");
    let ext = path_part.rsplit_once('.').map(|(_, e)| e.to_lowercase()).filter(|e| matches!(e.as_str(), "png" | "webp" | "gif" | "jpg" | "jpeg" | "svg")).unwrap_or_else(|| "png".into());
    dir.join(format!("{name}.{ext}"))
}

/// A CurseForge icon (`media.forgecdn.net`): never cached on disk (their API terms); the page loads it directly.
fn cf_media(url: &str) -> bool {
    let host = url.strip_prefix("https://").unwrap_or("").split(['/', '?', '#']).next().unwrap_or("").to_ascii_lowercase();
    host == "forgecdn.net" || host.ends_with(".forgecdn.net")
}

/// Swap each row's remote `iconUrl` for a cached `file:///` copy, fetching the missing ones (6 at a time).
/// `localize_icons` without downloading: rows whose icon is already on disk point at it, the rest keep their URL.
fn localize_icons_offline(rows: &mut [Value], dir: &Path) {
    for r in rows.iter_mut() {
        let Some(url) = r["iconUrl"].as_str().map(str::to_string) else { continue };
        if url.starts_with("https://") && !cf_media(&url) {
            let file = icon_file(dir, &url);
            if file.is_file() {
                r["iconUrl"] = Value::from(crate::shots::file_uri(&file.display().to_string()));
            }
        }
    }
}

fn localize_icons(api: &dyn Api, rows: &mut [Value], dir: &Path) {
    let mut missing: Vec<String> = rows
        .iter()
        .filter_map(|r| r["iconUrl"].as_str())
        .filter(|u| u.starts_with("https://") && !cf_media(u) && !icon_file(dir, u).is_file())
        .map(str::to_string)
        .collect();
    missing.sort();
    missing.dedup();
    if !missing.is_empty() && fs::create_dir_all(dir).is_ok() {
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..missing.len().min(6) {
                scope.spawn(|| loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(url) = missing.get(i) else { break };
                    let file = icon_file(dir, url);
                    let temp = file.with_extension("part");
                    if api.download(url, &temp).is_ok() && fs::metadata(&temp).map(|m| m.len() > 0).unwrap_or(false) {
                        let _ = fs::rename(&temp, &file);
                    } else {
                        let _ = fs::remove_file(&temp);
                    }
                });
            }
        });
    }
    for r in rows.iter_mut() {
        let Some(url) = r["iconUrl"].as_str().filter(|u| u.starts_with("https://") && !cf_media(u)) else { continue };
        let file = icon_file(dir, url);
        if file.is_file() {
            r["iconUrl"] = Value::from(crate::shots::file_uri(&file.display().to_string()));
        }
    }
}

// ---------------------------------------------------------------- small helpers

fn s(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").to_string()
}

fn enc(raw: &str) -> String {
    crate::modrinth::enc(raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::sync::Mutex as M;

    /// Modrinth in memory: GET/POST answers by URL prefix, downloads by URL, every call recorded.
    struct Fake {
        gets: Vec<(String, Value)>,
        files: HashMap<String, Vec<u8>>,
        updates: Value,
        calls: M<Vec<String>>,
    }

    impl Api for Fake {
        fn get(&self, url: &str) -> Result<Value, String> {
            self.calls.lock().unwrap().push(format!("GET {url}"));
            self.gets.iter().find(|(p, _)| url.starts_with(p.as_str())).map(|(_, v)| v.clone()).ok_or_else(|| format!("404 {url}"))
        }
        fn post(&self, url: &str, body: &Value) -> Result<Value, String> {
            self.calls.lock().unwrap().push(format!("POST {url} {body}"));
            if url.ends_with("/version_files/update") {
                return Ok(self.updates.clone());
            }
            let known: Map<String, Value> = self
                .files
                .iter()
                .filter_map(|(u, bytes)| {
                    let h = sha1_bytes(bytes);
                    body["hashes"].as_array()?.iter().any(|x| x.as_str() == Some(&h)).then(|| (h, version_for_url(self, u)))
                })
                .collect();
            Ok(Value::Object(known))
        }
        fn download(&self, url: &str, temp: &Path) -> Result<(), String> {
            self.calls.lock().unwrap().push(format!("DL {url}"));
            fs::write(temp, self.files.get(url).ok_or("404")?).map_err(|e| e.to_string())
        }
    }

    fn version_for_url(f: &Fake, url: &str) -> Value {
        f.gets.iter().filter_map(|(_, v)| v.as_array().cloned().or_else(|| Some(vec![v.clone()]))).flatten().find(|v| primary_file(v).map(|p| s(p, "url")) == Some(url.to_string())).unwrap_or(Value::Null)
    }

    fn sha1_bytes(b: &[u8]) -> String {
        let mut d = crate::http::Digest::new("SHA-1").unwrap();
        d.update(b).unwrap();
        d.hex().unwrap()
    }

    fn version(project: &str, id: &str, num: &str, date: &str, channel: &str, deps: Value, bytes: &[u8]) -> Value {
        json!({
            "id": id, "project_id": project, "version_number": num, "date_published": date, "version_type": channel,
            "loaders": ["fabric"], "game_versions": ["1.21.11"], "dependencies": deps,
            "files": [{ "primary": true, "filename": format!("{project}-{num}.jar"), "url": format!("https://cdn/{id}"), "hashes": { "sha1": sha1_bytes(bytes) } }],
        })
    }

    fn target() -> crate::modrinth::Target {
        crate::modrinth::Target { game_version: "1.21.11".into(), loader: "fabric".into() }
    }

    /// `<temp>/sour-modlocal-<tag>-<pid>/instances/x` - the data dir is two levels up.
    fn temp_instance(tag: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("sour-modlocal-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let d = base.join("instances").join("x");
        fs::create_dir_all(d.join("mods")).unwrap();
        d
    }

    fn cleanup(inst: &Path) {
        let _ = fs::remove_dir_all(inst.parent().unwrap().parent().unwrap());
    }

    /// extra (needs api, which needs lib), api already present as a hand-dropped jar.
    /// OneClient: only what the player added comes across, whichever build of its own mods is in the folder.
    #[test]
    fn oneclient_extra_mods() {
        assert_eq!(file_key("mods/Better-Cloaks_1.0.1+1.8.9.jar"), "bettercloaks");
        assert_eq!(file_key("autotext-0.1.3+1.8.9.jar"), file_key("autotext-0.1.1+1.21.11.jar"));
        let dir = std::env::temp_dir().join(format!("sour-oneclient-extra-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (base, bundles) = (dir.join("oc"), dir.join("oc/metadata/caches/bundles/bundles"));
        fs::create_dir_all(&bundles).unwrap();
        let mut api = fake();
        let e1 = version("extra", "E1", "1.0", "2026-03-01", "release", json!([{ "project_id": "api", "dependency_type": "required" }]), b"extra-1.0");
        api.gets.push((format!("{API}/version/E1"), e1));
        let target = crate::modrinth::Target { game_version: "1.21.11".into(), loader: "fabric".into() };
        let from = |v: &str| crate::imports::ModDir { dir: base.join(format!("clusters/{v} Fabric/mods")), version: v.into(), loader: "fabric".into(), profile: String::new() };
        let run = |inst: &str, version: &str| import_extra_with(&api, &dir.join(inst), &[], &HashMap::new(), &target, "OneClient", &from(version)).map(|x| (x.added, x.left));
        assert_eq!(run("none", "1.21.11").unwrap(), (vec![], vec![]), "no OneClient version, nothing to do");
        for v in ["1.21.11", "1.8.9"] {
            let mods = base.join(format!("clusters/{v} Fabric/mods"));
            fs::create_dir_all(&mods).unwrap();
            // theirs by project id, theirs by name at an older build, theirs by hash, added from Modrinth, added by hand, off
            for (f, b) in [("lib-1.0.jar", "lib-1"), ("autotext-0.1.1+x.jar", "old build"), ("renamed.jar", "same bytes"), ("extra-1.0.jar", "extra-1.0"), ("mine-1.jar", "mine"), ("off-1.jar.disabled", "off")] {
                fs::write(mods.join(f), b).unwrap();
            }
        }
        assert!(run("early", "1.21.11").is_err(), "without its bundle list nothing is guessed");
        for v in ["1.21.11", "1.8.9"] {
            let mut z = zip::ZipWriter::new(fs::File::create(bundles.join(format!("qol-{v}-fabric.mrpack"))).unwrap());
            z.start_file("modrinth.index.json", zip::write::SimpleFileOptions::default()).unwrap();
            let files = json!({ "files": [
                { "path": "mods/library.jar", "hashes": { "sha1": "0" }, "downloads": ["https://cdn.modrinth.com/data/lib/versions/L9/library.jar"] },
                { "path": "mods/autotext-0.1.3+x.jar", "hashes": { "sha1": "1" }, "downloads": ["https://github.com/x/autotext-0.1.3.jar"] },
                { "path": "mods/other.jar", "hashes": { "sha1": sha1_bytes(b"same bytes") }, "downloads": [] },
            ] });
            std::io::Write::write_all(&mut z, files.to_string().as_bytes()).unwrap();
            z.finish().unwrap();
        }
        let (added, left) = run("made", "1.21.11").unwrap();
        assert_eq!((added, left), (vec!["Extra".to_string(), "mine-1".to_string()], vec![]));
        let names: Vec<String> = scan(&dir.join("made")).into_iter().map(|j| j.file).collect();
        assert!(names.contains(&"mine-1.jar".to_string()) && names.iter().any(|n| n.starts_with("extra")) && !names.iter().any(|n| n.starts_with("autotext") || n == "renamed.jar"), "{names:?}");
        let (added, left) = run("older", "1.8.9").unwrap();
        assert_eq!(added, ["Extra"], "the same mod, in the build made for the profile");
        assert!(left.len() == 1 && left[0].starts_with("mine-1:"), "{left:?}");
        assert!(base.join("clusters/1.8.9 Fabric/mods/extra-1.0.jar").is_file(), "their folder is only read");
        fs::remove_dir_all(&dir).unwrap();
    }

    /// The other clients: each one's folder is found, its own mods stay behind, unknown jars only come when they fit.
    #[test]
    fn other_clients_extra_mods() {
        use crate::imports::{mod_dirs, Source};
        let home = std::env::temp_dir().join(format!("sour-clients-extra-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        let put = |p: &str, b: &[u8]| {
            let f = home.join(p);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, b).unwrap();
        };
        let jar = |name: &str, text: Value| {
            let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
            z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(&mut z, text.to_string().as_bytes()).unwrap();
            z.finish().unwrap().into_inner()
        };
        let mc = home.join("mc");
        let lunar = ".lunarclient/profiles/1.21/mods/fabric-1.21.11";
        put(&format!("{lunar}/extra-1.0.jar"), b"extra-1.0");
        put(&format!("{lunar}/lib-1.0.jar"), b"lib-1");
        put(&format!("{lunar}/mine-1.jar"), b"mine");
        put(".lunarclient/profiles/1.21/lunar-modpack-fabric-1.21.11.mrpack", &jar("modrinth.index.json", json!({ "files": [{ "path": "mods/lib.jar", "hashes": { "sha1": sha1_bytes(b"lib-1") }, "downloads": [] }] })));
        put(".feather/user-mods/1.21.11-fabric/extra-1.0.jar", b"extra-1.0");
        put("dawn/profiles/p/profile.json", json!({ "profile": { "id": "p", "minecraftVersion": "1.21.11", "loader": { "kind": "Fabric" } } }).to_string().as_bytes());
        put("dawn/profiles/p/private-game-content/mods/extra-1.0.jar", b"extra-1.0");
        put("dawn/profiles/p/private-game-content/mods/feather-1.jar", b"theirs");
        put("mc/mods/extra-1.0.jar", b"extra-1.0");
        put("mc/mods/fits.jar", &jar("fabric.mod.json", json!({ "id": "fits", "depends": { "minecraft": "1.21.11" } })));
        put("mc/mods/other.jar", &jar("fabric.mod.json", json!({ "id": "other", "depends": { "minecraft": "1.20.1" } })));
        put("mc/mods/feather.jar", &jar("fabric.mod.json", json!({ "id": "feather", "depends": { "minecraft": "1.21.11" } })));
        let mut api = fake();
        api.gets.push((format!("{API}/version/E1"), version("extra", "E1", "1.0", "2026-03-01", "release", json!([]), b"extra-1.0")));
        let target = crate::modrinth::Target { game_version: "1.21.11".into(), loader: "fabric".into() };
        let run = |client: &str, ours: &HashMap<String, String>, inst: &str| {
            let base = (client == "Dawn").then(|| home.join("dawn"));
            let dirs = mod_dirs(&Source { client: client.into(), root: Some(mc.clone()), base }, &home);
            assert_eq!(dirs.len(), 1, "{client}: {dirs:?}");
            import_extra_with(&api, &home.join(inst), &[], ours, &target, client, &dirs[0])
        };
        let none = HashMap::new();
        let names = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(run("Lunar", &none, "i1").unwrap(), Extras { added: names(&["Extra", "mine-1"]), ..Default::default() });
        assert_eq!(run("Feather", &none, "i2").unwrap().added, ["Extra"]);
        assert!(run("Dawn", &none, "i3").is_err(), "without Dawn's own list nothing is guessed");
        put("dawn/profiles/p/dawn-managed-client-mods.json", json!({ "mods": [{ "fileName": "feather-1.jar", "sha1": "0" }] }).to_string().as_bytes());
        assert_eq!(run("Dawn", &none, "i3").unwrap(), Extras { added: names(&["Extra"]), ..Default::default() });
        let v = run("Vanilla", &none, "i4").unwrap();
        assert_eq!((v.added, v.left.len()), (names(&["Extra", "fits"]), 2), "{:?}", v.left);
        let v = run("Vanilla", &HashMap::from([("extra".to_string(), "Extra".to_string())]), "i5").unwrap();
        assert_eq!(v.had, ["Extra"], "what Sour Client has already is named, not dropped");
        assert!(mod_dirs(&Source::new("Badlion", Some(mc.clone())), &home).is_empty());
        fs::remove_dir_all(&home).unwrap();
    }

    /// This PC's real OneClient, read only, with Modrinth answering: `cargo test real_oneclient -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_oneclient_extras() {
        let base = PathBuf::from(std::env::var("APPDATA").unwrap()).join("Polyfrost/OneClient");
        let client = client().unwrap();
        let api = Modrinth { client: &client, cf: crate::curseforge::Link::none() };
        let dir = std::env::temp_dir().join(format!("sour-oneclient-real-{}", std::process::id()));
        let target = crate::modrinth::Target { game_version: "1.8.9".into(), loader: "forge".into() };
        let from = crate::imports::ModDir { dir: base.join("clusters/1.8.9 Fabric/mods"), version: "1.8.9".into(), loader: "fabric".into(), profile: String::new() };
        println!("{:#?}", import_extra_with(&api, &dir, &[], &HashMap::new(), &target, "OneClient", &from));
        let _ = fs::remove_dir_all(&dir);
    }

    fn fake() -> Fake {
        let lib1 = version("lib", "L1", "1.0", "2026-01-01", "release", json!([]), b"lib-1");
        let api1 = version("api", "A1", "2.0", "2026-02-01", "release", json!([{ "project_id": "lib", "dependency_type": "required" }]), b"api-2");
        let extra_old = version("extra", "E0", "0.9", "2026-01-01", "release", json!([]), b"extra-0.9");
        let extra_beta = version("extra", "E2", "1.1-beta", "2026-04-01", "beta", json!([]), b"extra-1.1b");
        let extra = version(
            "extra",
            "E1",
            "1.0",
            "2026-03-01",
            "release",
            json!([{ "project_id": "api", "dependency_type": "required" }, { "project_id": "opt", "dependency_type": "optional" }]),
            b"extra-1.0",
        );
        let mut files = HashMap::new();
        for (u, b) in [("L1", "lib-1"), ("A1", "api-2"), ("E0", "extra-0.9"), ("E1", "extra-1.0"), ("E2", "extra-1.1b")] {
            files.insert(format!("https://cdn/{u}"), b.as_bytes().to_vec());
        }
        Fake {
            gets: vec![
                (format!("{API}/project/extra/version"), json!([extra_old, extra, extra_beta])),
                (format!("{API}/project/api/version"), json!([api1.clone()])),
                (format!("{API}/project/lib/version"), json!([lib1.clone()])),
                (format!("{API}/version/E0"), extra_old.clone()),
                (format!("{API}/version/A1"), api1),
                (format!("{API}/projects"), json!([{ "id": "extra", "title": "Extra", "team": "t1", "icon_url": "https://cdn/i.png" }, { "id": "api", "title": "Api", "team": "t2" }, { "id": "lib", "title": "Lib", "team": "t2" }])),
                (format!("{API}/teams"), json!([[{ "team_id": "t1", "role": "Owner", "user": { "username": "ann" } }], [{ "team_id": "t2", "role": "Member", "user": { "username": "bob" } }]])),
            ],
            files,
            updates: json!({}),
            calls: M::new(vec![]),
        }
    }

    #[test]
    fn install_pulls_required_deps_once_and_skips_present() {
        let inst = temp_instance("deps");
        fs::write(inst.join("mods").join("my-api.jar"), b"api-2").unwrap(); // hand-dropped, identified by hash
        let f = fake();
        let steps = RefCell::new(vec![]);
        let added = install(&f, &inst, &[], &target(), "extra", None, &|d, t, c| steps.borrow_mut().push(format!("{d}/{t} {c}"))).unwrap();
        // Newest RELEASE (1.0, not the newer beta); api present by hash so neither it nor lib is fetched.
        assert_eq!(added, vec!["extra-1.0.jar"]);
        assert!(inst.join("mods/extra-1.0.jar").is_file());
        assert!(!f.calls.lock().unwrap().iter().any(|c| c.contains("cdn/L1") || c.contains("cdn/A1")));
        assert_eq!(*steps.borrow(), vec!["0/1 Extra", "1/1 "]);
        let rows = list(&f, &inst, &[]);
        let extra = rows.iter().find(|r| r["file"] == "extra-1.0.jar").unwrap();
        assert_eq!((extra["source"].as_str(), extra["title"].as_str(), extra["author"].as_str()), (Some("modrinth"), Some("Extra"), Some("ann")));
        let api = rows.iter().find(|r| r["file"] == "my-api.jar").unwrap();
        assert_eq!((api["id"].as_str(), api["version"].as_str()), (Some("api"), Some("2.0")));
        cleanup(&inst);
    }

    #[test]
    fn an_added_optimization_mod_is_warned_about_once() {
        let inst = temp_instance("optim");
        fs::write(inst.join("mods").join("my-api.jar"), b"api-2").unwrap();
        fs::write(inst.join("mods").join("my-lib.jar"), b"lib-1").unwrap();
        let mut f = fake();
        for (url, list) in f.gets.iter_mut().filter(|(u, _)| u.ends_with("/projects")) {
            assert!(url.starts_with(API));
            list[1]["categories"] = json!(["fabric", "optimization"]);
        }
        // An index from before this field existed is filled in on the next list.
        list(&f, &inst, &[]);
        let mut index = load_index(&inst);
        for (_, k) in obj(&mut index, "known").iter_mut() {
            k.as_object_mut().unwrap().remove("optimization");
        }
        save_index(&inst, &index);
        let rows = list(&f, &inst, &[]);
        let flag = |file: &str| rows.iter().find(|r| r["file"] == file).unwrap()["optimization"].clone();
        assert_eq!((flag("my-api.jar"), flag("my-lib.jar")), (json!(true), json!(false)));
        assert_eq!(new_optimization_mods(&inst, &rows), vec!["Api"]);
        assert!(new_optimization_mods(&inst, &rows).is_empty(), "said once");
        cleanup(&inst);
    }

    #[test]
    fn a_list_that_must_ask_the_network_hands_over_the_disk_rows_first() {
        let inst = temp_instance("early");
        fs::write(inst.join("mods").join("my-api.jar"), b"api-2").unwrap();
        let f = fake();
        let early = RefCell::new(vec![]);
        let rows = list_with(&f, &inst, &[], Some(&|r: Vec<Value>| early.borrow_mut().push(r)));
        // first time: nothing known, so the disk rows (unidentified) go first, then the identified answer
        assert_eq!(early.borrow().len(), 1);
        assert_eq!(early.borrow()[0].len(), rows.len());
        assert!(early.borrow()[0][0]["id"] != "api" && rows[0]["id"] == "api", "{:?}", early.borrow()[0][0]);
        // second time: the Modrinth answer is on disk, nothing to ask, no early rows
        early.borrow_mut().clear();
        list_with(&f, &inst, &[], Some(&|r: Vec<Value>| early.borrow_mut().push(r)));
        assert!(early.borrow().is_empty());
        cleanup(&inst);
    }

    #[test]
    fn install_resolves_the_chain_and_replaces_an_old_version() {
        let inst = temp_instance("chain");
        fs::write(inst.join("mods").join("extra-0.9.jar"), b"extra-0.9").unwrap();
        let f = fake();
        let added = install(&f, &inst, &[], &target(), "extra", None, &|_, _, _| {}).unwrap();
        assert_eq!(added, vec!["extra-1.0.jar", "api-2.0.jar", "lib-1.0.jar"]);
        assert!(!inst.join("mods/extra-0.9.jar").exists());
        let backups: Vec<_> = fs::read_dir(inst.join("mods-backups")).unwrap().flatten().collect();
        assert!(backups[0].path().join("extra-0.9.jar").is_file());
        // Asked again: nothing downloads.
        let before = f.calls.lock().unwrap().iter().filter(|c| c.starts_with("DL")).count();
        assert!(install(&f, &inst, &[], &target(), "extra", None, &|_, _, _| {}).unwrap().is_empty());
        assert_eq!(f.calls.lock().unwrap().iter().filter(|c| c.starts_with("DL")).count(), before);
        // A pinned older version (the Versions dialog) is honoured.
        assert_eq!(install(&f, &inst, &[], &target(), "extra", Some("E0"), &|_, _, _| {}).unwrap(), vec!["extra-0.9.jar"]);
        cleanup(&inst);
    }

    #[test]
    fn a_damaged_download_changes_nothing() {
        let inst = temp_instance("damaged");
        let mut f = fake();
        f.files.insert("https://cdn/L1".into(), b"not lib".to_vec());
        let e = install(&f, &inst, &[], &target(), "lib", None, &|_, _, _| {}).unwrap_err();
        assert!(e.contains("damaged"), "{e}");
        assert_eq!(fs::read_dir(inst.join("mods")).unwrap().count(), 0);
        cleanup(&inst);
    }

    #[test]
    fn list_marks_core_disabled_and_unknown_and_caches_hashes() {
        let inst = temp_instance("list");
        fs::create_dir_all(inst.join("mods-disabled")).unwrap();
        fs::create_dir_all(inst.join("sourclient/core-mods")).unwrap();
        fs::write(inst.join("sourclient/core-mods/runtime-lock.json"), r#"{"runtimeFiles":["core.jar"]}"#).unwrap();
        fs::write(inst.join("mods/core.jar"), b"core").unwrap();
        fs::write(inst.join("mods/notes.txt"), b"x").unwrap();
        fs::write(inst.join("mods-disabled/hand.jar"), b"hand").unwrap();
        fs::write(inst.join("mods/lib.jar"), b"lib-1").unwrap();
        let f = fake();
        let rows = list(&f, &inst, &[]);
        let by = |file: &str| rows.iter().find(|r| r["file"] == file).cloned().unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!((by("core.jar")["source"].as_str(), by("core.jar")["enabled"].as_bool()), (Some("core"), Some(true)));
        assert_eq!((by("hand.jar")["source"].as_str(), by("hand.jar")["enabled"].as_bool(), by("hand.jar")["title"].as_str()), (Some("file"), Some(false), Some("hand")));
        assert_eq!(by("lib.jar")["title"], "Lib");
        // Second list: no new hash to ask about, so no POST at all.
        let posts = f.calls.lock().unwrap().iter().filter(|c| c.starts_with("POST")).count();
        list(&f, &inst, &[]);
        assert_eq!(f.calls.lock().unwrap().iter().filter(|c| c.starts_with("POST")).count(), posts);
        let data = inst.parent().unwrap().parent().unwrap().to_string_lossy().into_owned();
        let state = json!({ "settings": { "dataDirectory": data }, "profiles": [{ "id": "p", "name": "x" }] });
        assert_eq!(installed_projects(&state, "p").get("lib").map(String::as_str), Some("1.0"));
        cleanup(&inst);
    }

    #[test]
    fn bundled_rows_switch_and_core_stays_locked() {
        let inst = temp_instance("bundled");
        fs::create_dir_all(inst.join("sourclient/core-mods")).unwrap();
        fs::write(
            inst.join("sourclient/core-mods/runtime-lock.json"),
            r#"{"runtimeFiles":["sourclient-core-game-side-12111-SourClient-1.21.11.jar","perf12111-sodium-sodium.jar","perf12111-sodium-extra-se.jar","perf12111-yacl-yacl.jar"]}"#,
        )
        .unwrap();
        for f in ["sourclient-core-game-side-12111-SourClient-1.21.11.jar", "perf12111-sodium-sodium.jar", "perf12111-sodium-extra-se.jar", "perf12111-yacl-yacl.jar"] {
            fs::write(inst.join("mods").join(f), f.as_bytes()).unwrap();
        }
        let state = json!({ "coreMods": [
            { "id": "sourclient-core-game-side-12111", "displayName": "Sour Client Core (1.21.11 Fabric)", "priority": 100, "enabled": true },
            { "id": "perf12111-sodium", "displayName": "Sodium", "priority": 50, "enabled": false, "resolvedVersion": "0.8.14", "sourceUrl": "https://cdn.modrinth.com/data/AANobbMI/versions/x/s.jar" },
            { "id": "perf12111-sodium-extra", "displayName": "Sodium Extra", "priority": 50, "enabled": true },
            { "id": "perf12111-yacl", "displayName": "YACL (library)", "priority": 60, "enabled": true },
            { "id": "perf12111-iris", "displayName": "Iris Shaders", "priority": 50, "enabled": false, "sourceUrl": "https://cdn.modrinth.com/data/YL57xq9U/versions/y/i.jar" },
            { "id": "extra189-replaymod", "displayName": "Replay Mod", "priority": 50, "enabled": true },
        ]});
        let profile = json!({ "gameVersion": "1.21.11", "modLoader": "Fabric" });
        let b = bundled(&state, &profile);
        let rows = list(&fake(), &inst, &b);
        let by = |key: &str| rows.iter().find(|r| r["key"] == key).cloned().unwrap_or_else(|| panic!("{key}: {rows:?}"));
        let core = by("sourclient-core-game-side-12111-SourClient-1.21.11.jar");
        assert_eq!((core["source"].as_str(), core["toggle"].is_null(), core["enabled"].as_bool()), (Some("core"), true, Some(true)));
        // Switched off in the registry: off here even though the jar is still on disk until the next launch.
        let sodium = by("perf12111-sodium-sodium.jar");
        assert_eq!((sodium["source"].as_str(), sodium["toggle"].as_str(), sodium["enabled"].as_bool()), (Some("bundled"), Some("perf:perf12111-sodium"), Some(false)));
        assert_eq!(by("perf12111-sodium-extra-se.jar")["toggle"], "perf:perf12111-sodium-extra");
        let yacl = by("perf12111-yacl-yacl.jar");
        assert_eq!((yacl["source"].as_str(), yacl["toggle"].is_null(), yacl["title"].as_str()), (Some("bundled"), true, Some("YACL (library)")));
        // Iris is off and has no jar: its own row, keyed by its toggle. Replay Mod is a 1.8.9 extra: not here.
        let iris = by("perf:perf12111-iris");
        assert_eq!((iris["file"].is_null(), iris["enabled"].as_bool(), iris["id"].as_str()), (true, Some(false), Some("YL57xq9U")));
        assert!(!rows.iter().any(|r| r["title"] == "Replay Mod"));
        // On a Forge 1.8.9 profile the extra is the switchable one and the perf rows are not.
        let b189 = bundled(&state, &json!({ "gameVersion": "1.8.9", "modLoader": "forge" }));
        assert_eq!(b189.iter().filter(|b| b.toggle.is_some()).map(|b| b.id.as_str()).collect::<Vec<_>>(), vec!["extra189-replaymod"]);
        // A bundled project counts as present for install, even while switched off.
        let mut f = fake();
        f.gets.insert(0, (format!("{API}/project/needs-iris/version"), json!([version("needs-iris", "N1", "1.0", "2026-01-01", "release", json!([{ "project_id": "YL57xq9U", "dependency_type": "required" }]), b"n")])));
        f.files.insert("https://cdn/N1".into(), b"n".to_vec());
        assert_eq!(install(&f, &inst, &b, &target(), "needs-iris", None, &|_, _, _| {}).unwrap(), vec!["needs-iris-1.0.jar"]);
        cleanup(&inst);
    }

    #[test]
    fn updates_found_applied_pinned_and_rolled_back() {
        let inst = temp_instance("updates");
        fs::write(inst.join("mods").join("extra-0.9.jar"), b"extra-0.9").unwrap();
        let mut f = fake();
        let e1 = version("extra", "E1", "1.0", "2026-03-01", "release", json!([]), b"extra-1.0");
        f.updates = json!({ sha1_bytes(b"extra-0.9"): e1 });
        f.gets.insert(0, (format!("{API}/version/E1"), e1.clone()));
        let items = check_updates(&f, &inst, &target(), &[]).unwrap();
        assert_eq!(items, vec![json!({ "key": "extra-0.9.jar", "from": "0.9", "to": "1.0", "changelog": "" })]);
        assert!(f.calls.lock().unwrap().iter().any(|c| c.contains("version_files/update") && c.contains(r#""version_types":["release"]"#)));
        // The row now carries it, and survives a reload of the index.
        let rows = list(&f, &inst, &[]);
        assert_eq!(rows[0]["update"]["to"], "1.0");
        // Pinned: no update on the row, and updateAll skips it.
        pin(&inst, "extra-0.9.jar", true).unwrap();
        assert!(list(&f, &inst, &[])[0]["update"].is_null());
        assert!(list(&f, &inst, &[])[0]["pinned"].as_bool().unwrap());
        assert!(update(&f, &inst, &[], &target(), None, &|_, _, _| {}).0.is_empty());
        pin(&inst, "extra-0.9.jar", false).unwrap();
        let (written, failed) = update(&f, &inst, &[], &target(), None, &|_, _, _| {});
        assert_eq!((written, failed.len()), (vec!["extra-1.0.jar".to_string()], 0));
        // Up to date now: nothing found (the fake still answers E1, which is what is installed).
        f.updates = json!({ sha1_bytes(b"extra-1.0"): e1 });
        assert!(check_updates(&f, &inst, &target(), &[]).unwrap().is_empty());
        // Roll back to 0.9: installed, and the project pinned (pin by project id survives the name change).
        assert_eq!(rollback(&f, &inst, &[], &target(), "extra-1.0.jar", "E0", true, &|_, _, _| {}).unwrap(), vec!["extra-0.9.jar"]);
        let row = list(&f, &inst, &[]).into_iter().find(|r| r["file"] == "extra-0.9.jar").unwrap();
        assert_eq!(row["pinned"], true);
        // "Keep this version" unticked: switch to 1.0 and come out unpinned.
        assert_eq!(rollback(&f, &inst, &[], &target(), "extra-0.9.jar", "E1", false, &|_, _, _| {}).unwrap(), vec!["extra-1.0.jar"]);
        let row = list(&f, &inst, &[]).into_iter().find(|r| r["file"] == "extra-1.0.jar").unwrap();
        assert_eq!(row["pinned"], false);
        // An unknown key reports, others still go.
        let (_, failed) = update(&f, &inst, &[], &target(), Some(&["nope.jar".to_string()]), &|_, _, _| {});
        assert_eq!(failed[0]["key"], "nope.jar");
        cleanup(&inst);
    }

    #[test]
    fn an_update_keeps_a_switched_off_mod_off_and_never_writes_over_another_file() {
        let inst = temp_instance("update-safe");
        fs::create_dir_all(inst.join("mods-disabled")).unwrap();
        fs::write(inst.join("mods-disabled/extra-0.9.jar"), b"extra-0.9").unwrap();
        fs::write(inst.join("mods/lib-1.0.jar"), b"the player's own").unwrap();
        let mut f = fake();
        let e1 = version("extra", "E1", "1.0", "2026-03-01", "release", json!([]), b"extra-1.0");
        f.updates = json!({ sha1_bytes(b"extra-0.9"): e1 });
        f.gets.insert(0, (format!("{API}/version/E1"), e1));
        // Only the mod with a known source is offered an update.
        assert_eq!(check_updates(&f, &inst, &target(), &[]).unwrap().len(), 1);
        // A damaged download leaves the old jar where it was.
        let good = f.files.insert("https://cdn/E1".into(), b"half".to_vec()).unwrap();
        let (written, failed) = update(&f, &inst, &[], &target(), None, &|_, _, _| {});
        assert_eq!((written.len(), failed.len()), (0, 1));
        assert_eq!(fs::read(inst.join("mods-disabled/extra-0.9.jar")).unwrap(), b"extra-0.9");
        f.files.insert("https://cdn/E1".into(), good);
        assert_eq!(update(&f, &inst, &[], &target(), None, &|_, _, _| {}).0, vec!["extra-1.0.jar"]);
        assert!(inst.join("mods-disabled/extra-1.0.jar").is_file() && !inst.join("mods/extra-1.0.jar").exists());
        assert!(backups_dir(&inst).join("extra-0.9.jar").is_file());
        // lib's file has the name of a jar the player put there: refused, theirs untouched.
        let e = install(&f, &inst, &[], &target(), "lib", None, &|_, _, _| {}).unwrap_err();
        assert!(e.contains("a different file named"), "{e}");
        assert_eq!(fs::read(inst.join("mods/lib-1.0.jar")).unwrap(), b"the player's own");
        cleanup(&inst);
    }

    #[test]
    fn icons_are_cached_and_served_as_file_urls() {
        let inst = temp_instance("icons");
        let dir = inst.join("icons");
        let mut f = fake();
        f.files.insert("https://cdn/i.png".into(), b"PNG".to_vec());
        let mut rows = vec![json!({ "iconUrl": "https://cdn/i.png" }), json!({ "iconUrl": "https://cdn/missing.webp" }), json!({ "iconUrl": null })];
        localize_icons(&f, &mut rows, &dir);
        assert!(rows[0]["iconUrl"].as_str().unwrap().starts_with("file:///"));
        assert_eq!(rows[1]["iconUrl"], "https://cdn/missing.webp");
        assert!(rows[2]["iconUrl"].is_null());
        // Second time: served from disk, no download.
        let before = f.calls.lock().unwrap().len();
        let mut again = vec![json!({ "iconUrl": "https://cdn/i.png" })];
        f.files.clear();
        localize_icons(&f, &mut again, &dir);
        assert_eq!(again[0]["iconUrl"], rows[0]["iconUrl"]);
        assert_eq!(f.calls.lock().unwrap().len(), before);
        cleanup(&inst);
    }

    #[test]
    fn policy_layers_global_then_profile() {
        let inst = temp_instance("policy");
        let data = inst.parent().unwrap().parent().unwrap().to_path_buf();
        assert_eq!(effective_policy(&inst)["updates"], "auto");
        set_policy(&global_policy_path(&data), &json!({ "updates": "ask", "backup": false }), false).unwrap();
        assert_eq!((effective_policy(&inst)["updates"].as_str(), effective_policy(&inst)["backup"].as_bool()), (Some("ask"), Some(false)));
        let mut index = load_index(&inst);
        let mut own = Map::new();
        apply_policy(&mut own, &json!({ "updates": "off" }), true).unwrap();
        index["policy"] = Value::Object(own);
        save_index(&inst, &index);
        let p = profile_policy(&data, &inst);
        assert_eq!((p["updates"].as_str(), p["fix"].as_bool(), p["own"].clone()), (Some("off"), Some(true), json!({ "updates": "off" })));
        assert!(apply_policy(&mut Map::new(), &json!({ "updates": "sometimes" }), true).is_err());
        cleanup(&inst);
    }

    #[test]
    fn play_pass_updates_then_fixes_and_undo_puts_it_back() {
        let inst = temp_instance("pass");
        fs::create_dir_all(inst.join("mods-disabled")).unwrap();
        // extra 0.9 (an update to 1.0 waits), a second copy of lib, api turned off (extra 1.0 needs it), a Forge jar.
        fs::write(inst.join("mods/extra-0.9.jar"), b"extra-0.9").unwrap();
        fs::write(inst.join("mods/lib-a.jar"), b"lib-1").unwrap();
        fs::write(inst.join("mods/lib-b.jar"), b"lib-1b").unwrap();
        fs::write(inst.join("mods-disabled/api.jar"), b"api-2").unwrap();
        fs::write(inst.join("mods/forgey.jar"), b"forgey").unwrap();
        let mut f = fake();
        let e1 = version("extra", "E1", "1.0", "2026-03-01", "release", json!([{ "project_id": "api", "dependency_type": "required" }]), b"extra-1.0");
        let lib_b = version("lib", "L0", "0.5", "2025-01-01", "release", json!([]), b"lib-1b");
        let mut forgey = version("forgey", "F1", "1.0", "2026-01-01", "release", json!([]), b"forgey");
        forgey["loaders"] = json!(["forge"]);
        f.updates = json!({ sha1_bytes(b"extra-0.9"): e1 });
        f.gets.insert(0, (format!("{API}/version/E1"), e1.clone()));
        f.files.insert("https://cdn/L0".into(), b"lib-1b".to_vec());
        f.files.insert("https://cdn/F1".into(), b"forgey".to_vec());
        f.gets.push((format!("{API}/project/forgey/version"), json!([forgey.clone()])));
        f.gets.push((format!("{API}/project/lib/version-old"), json!([lib_b.clone()])));
        let all_versions = json!([e1.clone(), version("lib", "L1", "1.0", "2026-01-01", "release", json!([]), b"lib-1"), lib_b, forgey]);
        f.gets.insert(0, (format!("{API}/versions"), all_versions));
        for g in f.gets.iter_mut().filter(|(u, _)| u == &format!("{API}/projects")) {
            g.1.as_array_mut().unwrap().push(json!({ "id": "forgey", "title": "Forgey", "team": "t1" }));
        }
        let (lines, pushes) = pass(&f, &inst, &[], &target(), "p");
        let text = lines.join("\n");
        assert!(text.contains("updated extra-0.9.jar 0.9 -> 1.0"), "{text}");
        assert!(text.contains("in the folder twice"), "{text}");
        assert!(text.contains("turned off") && text.contains("made for Forge"), "{text}");
        assert!(text.contains("back on"), "{text}");
        assert!(inst.join("mods/extra-1.0.jar").is_file() && inst.join("mods/api.jar").is_file() && inst.join("mods-disabled/forgey.jar").is_file());
        assert!(inst.join("mods/lib-a.jar").is_file() && !inst.join("mods/lib-b.jar").exists());
        let fixed = pushes.iter().find(|p| p["type"] == "mods.fixed").unwrap();
        assert_eq!(fixed["items"].as_array().unwrap().len(), 4);
        // Undo the fixes (not the update): lib-b back, forgey back on, api off again.
        assert_eq!(undo_fixes(&inst).unwrap(), 3);
        assert!(inst.join("mods/lib-b.jar").is_file() && inst.join("mods/forgey.jar").is_file() && inst.join("mods-disabled/api.jar").is_file());
        assert!(inst.join("mods/extra-1.0.jar").is_file());
        assert!(load_index(&inst)["fixReport"].is_null());
        // Policy off + no fix: nothing at all happens.
        let data = inst.parent().unwrap().parent().unwrap().to_path_buf();
        set_policy(&global_policy_path(&data), &json!({ "updates": "off", "fix": false }), false).unwrap();
        let (lines, pushes) = pass(&f, &inst, &[], &target(), "p");
        assert_eq!((lines.len(), pushes.len()), (1, 0), "{lines:?}");
        cleanup(&inst);
    }

    fn jar_with(path: &Path, entries: &[(&str, &str)]) {
        let mut zip = zip::ZipWriter::new(fs::File::create(path).unwrap());
        for (name, body) in entries {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(&mut zip, body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn crash_names_the_mod_by_class_mixin_or_resolution_error() {
        let inst = temp_instance("blame");
        jar_with(&inst.join("mods/a.jar"), &[("com/acme/zoom/Zoom.class", ""), ("fabric.mod.json", r#"{"id":"zoomy"}"#)]);
        jar_with(&inst.join("mods/b.jar"), &[("org/other/B.class", ""), ("mcmod.info", r#"[{"modid":"otherid"}]"#)]);
        let jars: Vec<_> = scan(&inst).into_iter().map(|j| { let (c, i) = jar_identity(&j.path); (j, c, i) }).collect();
        let by = |t: &str| blame(t, &jars).map(|j| j.file.clone());
        let frames = "java.lang.NullPointerException\n\tat net.minecraft.client.Minecraft.run(Minecraft.java:1)\n\tat org.other.B.tick(B.java:9)\n\tat com.acme.zoom.Zoom.x(Zoom.java:2)";
        assert_eq!(by(frames).as_deref(), Some("b.jar"));
        assert_eq!(by("\tat net.minecraft.class_310.handler$zza000$zoomy$onTick(class_310.java)").as_deref(), Some("a.jar"));
        assert_eq!(by("Incompatible mods found!\n - Mod 'Zoomy Zoom' (zoomy) 1.0 requires ...").as_deref(), Some("a.jar"));
        assert_eq!(by("\tat net.minecraft.client.Minecraft.run(Minecraft.java:1)"), None);
        cleanup(&inst);
    }

    #[test]
    fn crash_fix_updates_or_turns_off_and_damaged_jars_come_back() {
        let inst = temp_instance("crashfix");
        fs::create_dir_all(inst.join("crash-reports")).unwrap();
        let f0 = fake();
        // A jar Modrinth knows (extra 0.9), then a crash naming one of its classes.
        let mut zipped = vec![];
        {
            let path = inst.join("scratch.jar");
            jar_with(&path, &[("com/extra/Main.class", "")]);
            zipped = fs::read(&path).unwrap_or(zipped);
            fs::remove_file(&path).unwrap();
        }
        fs::write(inst.join("mods/extra-0.9.jar"), &zipped).unwrap();
        let mut f = f0;
        let mut e0 = version("extra", "E0", "0.9", "2026-01-01", "release", json!([]), &zipped);
        e0["files"][0]["url"] = json!("https://cdn/E0z");
        f.files.insert("https://cdn/E0z".into(), zipped.clone());
        f.gets.insert(0, (format!("{API}/version/E0"), e0.clone()));
        f.gets.insert(0, (format!("{API}/project/extra/version"), json!([e0.clone()])));
        let e1 = version("extra", "E1", "1.0", "2026-03-01", "release", json!([]), b"extra-1.0");
        f.updates = json!({ sha1_bytes(&zipped): e1 });
        f.gets.insert(0, (format!("{API}/version/E1"), e1));
        let report = "---- Minecraft Crash Report ----\njava.lang.RuntimeException\n\tat com.extra.Main.go(Main.java:1)\n";
        fs::write(inst.join("crash-reports/crash-1.txt"), report).unwrap();
        let mut lines = vec![];
        let items = crash_fix(&f, &inst, &[], &target(), &mut lines, now_ms());
        assert_eq!(items[0]["kind"], "crash");
        assert!(s(&items[0], "detail").contains("Version 1.0 is newer"), "{items:?}");
        assert!(inst.join("mods/extra-1.0.jar").is_file());
        // The same crash is not read twice.
        assert!(crash_fix(&f, &inst, &[], &target(), &mut lines, now_ms() + 10).is_empty());
        // No newer version: turned off.
        fs::remove_file(inst.join("mods/extra-1.0.jar")).unwrap();
        fs::write(inst.join("mods/extra-0.9.jar"), &zipped).unwrap();
        f.updates = json!({});
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(inst.join("crash-reports/crash-2.txt"), report).unwrap();
        let since = now_ms() - 5_000;
        let mut index = load_index(&inst);
        index["lastCrashSeen"] = Value::from(since);
        save_index(&inst, &index);
        let items = crash_fix(&f, &inst, &[], &target(), &mut lines, now_ms());
        assert!(s(&items[0], "detail").contains("disabled"), "{items:?}");
        assert!(inst.join("mods-disabled/extra-0.9.jar").is_file());
        // Damaged: back on, recorded; then its bytes change under the same name -> downloaded again.
        fs::rename(inst.join("mods-disabled/extra-0.9.jar"), inst.join("mods/extra-0.9.jar")).unwrap();
        list(&f, &inst, &[]);
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(inst.join("mods/extra-0.9.jar"), b"truncated").unwrap();
        let items = repair_damaged(&f, &inst, &[], &target(), &mut lines);
        assert_eq!(items[0]["kind"], "damaged", "{lines:?}");
        assert_eq!(fs::read(inst.join("mods/extra-0.9.jar")).unwrap(), zipped);
        cleanup(&inst);
    }

    #[test]
    fn file_names_stay_one_segment() {
        assert!(safe_file_name("a.jar", ".jar").is_ok() && safe_file_name("§6Pack v1.2 !.ZIP", ".zip").is_ok() && safe_file_name("Com10.zip", ".zip").is_ok());
        for bad in ["../a.jar", "a/b.jar", "c:\\a.jar", "a.zip", "", ".jar", "a.jar:x.jar", "nul.jar", "COM1.x.jar", "lpt\u{b9}.jar", "conout$.jar", "a\n.jar", "a?.jar"] {
            assert!(safe_file_name(bad, ".jar").is_err(), "{bad}");
        }
    }

    #[test]
    fn a_pack_installs_checked_and_never_replaces_or_leaves_the_folder() {
        let inst = temp_instance("packs");
        let pack = |note: &str| {
            let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
            z.start_file("pack.mcmeta", zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(&mut z, note.as_bytes()).unwrap();
            z.finish().unwrap().into_inner()
        };
        let good = pack("{}");
        let made = |name: &str, bytes: &[u8]| {
            let mut v = version("faith", "P1", "3", "2026-01-01", "release", json!([]), bytes);
            v["loaders"] = json!(["minecraft"]);
            v["files"][0]["filename"] = json!(name);
            v
        };
        let with = |name: &str, listed: &[u8], sent: &[u8]| {
            let mut f = empty_modrinth();
            f.gets.push((format!("{API}/project/faith/version"), json!([made(name, listed)])));
            f.files.insert("https://cdn/P1".into(), sent.to_vec());
            f
        };
        let t = crate::modrinth::Target { game_version: "1.21.11".into(), loader: "minecraft".into() };
        let dir = inst.join("resourcepacks");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("Faith.zip"), b"the player's own").unwrap();
        let f = with("Faith.zip", &good, &good);
        assert_eq!(install_pack(&f, &inst, &t, "faith", None).unwrap(), "Faith (2).zip");
        assert_eq!(fs::read(dir.join("Faith.zip")).unwrap(), b"the player's own");
        assert_eq!(installed_packs(&inst).get("faith").map(String::as_str), Some("3"));
        // Asked again: found by its hash, not downloaded twice.
        assert_eq!(install_pack(&f, &inst, &t, "faith", None).unwrap(), "Faith (2).zip");
        assert_eq!(f.calls.lock().unwrap().iter().filter(|c| c.starts_with("DL")).count(), 1);
        // A path in the name, damaged bytes and a zip that is no pack all leave the folder as it was.
        assert!(install_pack(&with("..\\..\\evil.zip", &good, &good), &inst, &t, "faith", None).is_err());
        assert!(install_pack(&with("B.zip", &good, b"half"), &inst, &t, "faith", None).unwrap_err().contains("damaged"));
        assert!(install_pack(&with("C.zip", b"no zip", b"no zip"), &inst, &t, "faith", None).unwrap_err().contains("isn’t a resource pack"));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        fs::remove_file(dir.join("Faith (2).zip")).unwrap();
        assert!(installed_packs(&inst).is_empty(), "a deleted pack is no longer ticked");
        cleanup(&inst);
    }

    /// Opt-in: SOUR_LIVE_MODRINTH=1 identifies a real jar's hash (Sodium 0.8.14 for 1.21.11 if present).
    #[test]
    fn live_version_files() {
        if std::env::var("SOUR_LIVE_MODRINTH").ok().as_deref() != Some("1") {
            return;
        }
        let c = client().unwrap();
        let api = Modrinth { client: &c, cf: crate::curseforge::Link::none() };
        let v = api.get(&format!("{API}/project/sodium/version?loaders=%5B%22fabric%22%5D&game_versions=%5B%221.21.11%22%5D")).unwrap();
        let sha = s(&primary_file(&v[0]).unwrap()["hashes"], "sha1");
        let found = api.post(&format!("{API}/version_files"), &json!({ "hashes": [sha], "algorithm": "sha1" })).unwrap();
        assert_eq!(s(&found[&sha], "project_id"), "AANobbMI");
    }

    // ------------------------------------------------------------ CurseForge (the backend proxy, faked)

    /// The proxy in memory, over a (mostly empty) Modrinth fake: GETs by path prefix, fingerprints by value.
    struct CfFake {
        inner: Fake,
        gets: Vec<(String, Value)>,
        prints: Vec<(u32, Value)>,
        mods: Value,
    }

    impl Api for CfFake {
        fn get(&self, url: &str) -> Result<Value, String> {
            self.inner.get(url)
        }
        fn post(&self, url: &str, body: &Value) -> Result<Value, String> {
            self.inner.post(url, body)
        }
        fn download(&self, url: &str, temp: &Path) -> Result<(), String> {
            self.inner.download(url, temp)
        }
        fn cf_get(&self, path: &str) -> Result<Value, String> {
            self.inner.calls.lock().unwrap().push(format!("CFGET {path}"));
            self.gets.iter().find(|(p, _)| path.starts_with(p.as_str())).map(|(_, v)| v.clone()).ok_or_else(|| format!("404 {path}"))
        }
        fn cf_post(&self, path: &str, body: &Value) -> Result<Value, String> {
            self.inner.calls.lock().unwrap().push(format!("CFPOST {path} {body}"));
            match path {
                "/curseforge/fingerprints" => {
                    let asked: Vec<u64> = body["fingerprints"].as_array().unwrap().iter().filter_map(|x| x.as_u64()).collect();
                    let matches: Vec<Value> = self.prints.iter().filter(|(p, _)| asked.contains(&(*p as u64))).map(|(_, m)| m.clone()).collect();
                    let unmatched: Vec<u64> = asked.iter().copied().filter(|a| !self.prints.iter().any(|(p, _)| *p as u64 == *a)).collect();
                    Ok(json!({ "success": true, "matches": matches, "unmatched": unmatched }))
                }
                "/curseforge/mods" => Ok(self.mods.clone()),
                _ => Err(format!("404 {path}")),
            }
        }
    }

    fn cf_version(project: &str, id: &str, num: &str, date: &str, channel: &str, deps: &[&str], bytes: &[u8]) -> Value {
        json!({
            "source": "curseforge", "projectId": project, "id": id, "number": num, "fileName": format!("cf{project}-{num}.jar"),
            "date": date, "channel": channel, "sizeBytes": bytes.len(), "gameVersions": ["1.21.11"], "loaders": ["fabric"],
            "requiredDeps": deps.iter().map(|d| json!({ "source": "curseforge", "id": d, "title": "" })).collect::<Vec<_>>(),
            "hashes": { "sha1": sha1_bytes(bytes), "md5": "" }, "fingerprint": crate::curseforge::fingerprint(bytes),
            "downloadable": true, "downloadUrl": null, "pageUrl": format!("https://www.curseforge.com/minecraft/mc-mods/p{project}/files/{id}"),
        })
    }

    fn empty_modrinth() -> Fake {
        Fake { gets: vec![], files: HashMap::new(), updates: json!({}), calls: M::new(vec![]) }
    }

    /// JEI-ish project 100 (5001 = 1.0, 5002 = 2.0) needs lib 200 (6001). Downloads on edge.forgecdn.net.
    fn cf_fake() -> CfFake {
        let mut inner = empty_modrinth();
        for (id, bytes) in [("5001", "jei-1"), ("5002", "jei-2"), ("6001", "lib-cf")] {
            inner.files.insert(format!("https://edge.forgecdn.net/files/{id}/f.jar"), bytes.as_bytes().to_vec());
        }
        let v1 = cf_version("100", "5001", "1.0", "2026-01-01T00:00:00Z", "release", &["200"], b"jei-1");
        let v2 = cf_version("100", "5002", "2.0", "2026-03-01T00:00:00Z", "release", &["200"], b"jei-2");
        let lib = cf_version("200", "6001", "1.0", "2026-01-01T00:00:00Z", "release", &[], b"lib-cf");
        let dl = |id: &str| json!({ "success": true, "downloadable": true, "url": format!("https://edge.forgecdn.net/files/{id}/f.jar"), "fileName": "x.jar" });
        CfFake {
            inner,
            gets: vec![
                ("/curseforge/mods/100/files/5001/download".into(), dl("5001")),
                ("/curseforge/mods/100/files/5002/download".into(), dl("5002")),
                ("/curseforge/mods/200/files/6001/download".into(), dl("6001")),
                ("/curseforge/mods/100/files/5002/changelog".into(), json!({ "changelogHtml": "<p>Two</p>" })),
                ("/curseforge/mods/100/files?".into(), json!({ "versions": [v2, v1] })),
                ("/curseforge/mods/200/files?".into(), json!({ "versions": [lib] })),
            ],
            prints: vec![],
            mods: json!({ "mods": [
                { "source": "curseforge", "id": "100", "title": "Just Enough", "author": "mezz", "iconUrl": "https://media.forgecdn.net/i.png",
                  "latestFile": { "fileId": "5002", "fileName": "cf100-2.0.jar", "channel": "release" } },
                { "source": "curseforge", "id": "200", "title": "Lib CF", "author": "lib", "iconUrl": null, "latestFile": null },
            ] }),
        }
    }

    #[test]
    fn curseforge_install_takes_deps_from_forgecdn_and_lists_as_curseforge() {
        let inst = temp_instance("cf-install");
        let f = cf_fake();
        let added = install(&f, &inst, &[], &target(), "cf:100", None, &|_, _, _| {}).unwrap();
        assert_eq!(added, vec!["cf100-2.0.jar".to_string(), "cf200-1.0.jar".to_string()], "newest release first, then its dep");
        let calls = f.inner.calls.lock().unwrap().clone();
        assert!(calls.iter().any(|c| c == "DL https://edge.forgecdn.net/files/5002/f.jar"));
        assert!(!calls.iter().any(|c| c.contains("api.modrinth.com/v2/version/") || c.contains("/project/cf")), "no Modrinth lookups for a cf: project: {calls:?}");
        let rows = list(&f, &inst, &[]);
        let jei = rows.iter().find(|r| r["file"] == "cf100-2.0.jar").unwrap();
        assert_eq!((jei["source"].as_str(), jei["id"].as_str(), jei["title"].as_str(), jei["author"].as_str()), (Some("curseforge"), Some("100"), Some("Just Enough"), Some("mezz")));
        assert_eq!(jei["versionId"], "5002");
        // Asked again: the same bytes are there, so nothing is fetched.
        let again = install(&f, &inst, &[], &target(), "cf:100", None, &|_, _, _| {}).unwrap();
        assert!(again.is_empty());
        cleanup(&inst);
    }

    #[test]
    fn curseforge_dep_on_a_bundled_mod_is_matched_by_title() {
        let inst = temp_instance("cf-bundled");
        let mut f = cf_fake();
        // CurseForge's dependency row names it "Fabric API"; ours is "Fabric API (library)" on Modrinth.
        let v = cf_version("100", "5002", "2.0", "2026-03-01T00:00:00Z", "release", &["200"], b"jei-2");
        let mut v = v;
        v["requiredDeps"][0]["title"] = json!("Fabric API");
        f.gets[4].1 = json!({ "versions": [v] });
        let state = json!({ "coreMods": [{ "id": "perf12111-fabric-api", "displayName": "Fabric API (library)", "priority": 60,
            "sourceUrl": "https://cdn.modrinth.com/data/P7dR8mSH/versions/x/fabric-api.jar" }] });
        let b = bundled(&state, &json!({ "gameVersion": "1.21.11", "modLoader": "fabric" }));
        assert_eq!(b[0].names, vec!["fabricapi".to_string()]);
        let added = install(&f, &inst, &b, &target(), "cf:100", None, &|_, _, _| {}).unwrap();
        assert_eq!(added, vec!["cf100-2.0.jar".to_string()], "ours stands in for the dependency");
        assert!(bundled_dep(&b, "cf:200", "Fabric API") && !bundled_dep(&b, "cf:200", "Fabric API Extras") && !bundled_dep(&b, "P7dR8mSX", "Fabric API"));
        assert_eq!((name_key("YetAnotherConfigLib (YACL) (library)"), name_key("fabric-api")), ("yetanotherconfiglib".into(), "fabricapi".into()));
        cleanup(&inst);
    }

    /// A jar in `mods`, already known to the index as a Modrinth project (no lookups needed for it).
    fn seed_modrinth(inst: &Path, file: &str, bytes: &[u8], id: &str, title: &str) {
        let path = inst.join("mods").join(file);
        fs::write(&path, bytes).unwrap();
        let m = fs::metadata(&path).unwrap();
        let mtime = m.modified().unwrap().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64;
        let mut index = load_index(inst);
        let sha = sha1_bytes(bytes);
        obj(&mut index, "files").insert(file.into(), json!({ "size": m.len(), "mtime": mtime, "sha1": sha }));
        obj(&mut index, "known").insert(sha, json!({ "source": "modrinth", "id": id, "versionId": "v", "version": "1.0", "title": title, "author": "a", "checked": now_ms() }));
        save_index(inst, &index);
    }

    #[test]
    fn the_same_mod_from_the_other_catalogue_is_not_installed_twice() {
        let inst = temp_instance("cross");
        let mut f = cf_fake();
        let mut v = cf_version("100", "5002", "2.0", "2026-03-01T00:00:00Z", "release", &["200"], b"jei-2");
        v["requiredDeps"][0]["title"] = json!("Lib CF");
        f.gets[4].1 = json!({ "versions": [v] });
        // Both already here from Modrinth: the dependency under CurseForge's title, the asked mod under another
        // spelling of it.
        seed_modrinth(&inst, "lib-mr.jar", b"lib-mr", "LIBmr", "Lib CF");
        seed_modrinth(&inst, "jei-mr.jar", b"jei-mr", "JEImr", "Just-Enough (Fabric)");
        let added = install(&f, &inst, &[], &target(), "cf:100", None, &|_, _, _| {}).unwrap();
        assert_eq!(added, vec!["cf100-2.0.jar".to_string()], "Modrinth’s Lib CF stands in for the dependency");
        assert!(inst.join("mods/lib-mr.jar").exists());
        assert!(!inst.join("mods/jei-mr.jar").exists() && backups_dir(&inst).join("jei-mr.jar").exists(), "the Modrinth copy went to Backups");
        // Search: a hit from the other catalogue reads as installed, by title.
        let state = json!({ "settings": { "dataDirectory": inst.parent().unwrap().parent().unwrap() }, "profiles": [{ "id": "p", "name": "x" }] });
        let have = installed_projects(&state, "p");
        assert!(have.contains_key(&format!("{NAME}libcf")), "{have:?}");
        cleanup(&inst);
    }

    #[test]
    fn a_curseforge_copy_of_a_bundled_mod_asked_for_directly_is_refused() {
        let inst = temp_instance("cross-bundled");
        let f = cf_fake();
        let state = json!({ "coreMods": [{ "id": "perf12111-just-enough", "displayName": "Just Enough", "priority": 60,
            "sourceUrl": "https://cdn.modrinth.com/data/JEImr/versions/x/je.jar" }] });
        let b = bundled(&state, &json!({ "gameVersion": "1.21.11", "modLoader": "fabric" }));
        let e = install(&f, &inst, &b, &target(), "cf:100", None, &|_, _, _| {}).unwrap_err();
        assert!(e.contains("comes with Sour Client"), "{e}");
        assert_eq!(fs::read_dir(inst.join("mods")).unwrap().count(), 0);
        cleanup(&inst);
    }

    #[test]
    fn curseforge_refuses_a_non_forgecdn_url_and_a_damaged_file() {
        let inst = temp_instance("cf-bad");
        let mut f = cf_fake();
        f.gets[2].1 = json!({ "downloadable": true, "url": "https://evil.example/files/6001/f.jar" });
        let e = install(&f, &inst, &[], &target(), "cf:200", None, &|_, _, _| {}).unwrap_err();
        assert!(e.contains("forgecdn.net"), "{e}");
        f.gets[2].1 = json!({ "downloadable": true, "url": "https://edge.forgecdn.net/files/6001/f.jar" });
        f.inner.files.insert("https://edge.forgecdn.net/files/6001/f.jar".into(), b"tampered".to_vec());
        let e = install(&f, &inst, &[], &target(), "cf:200", None, &|_, _, _| {}).unwrap_err();
        assert!(e.contains("CurseForge says"), "{e}");
        assert_eq!(fs::read_dir(inst.join("mods")).unwrap().count(), 0, "nothing written, no .part left");
        // No SHA-1 listed: CurseForge's fingerprint decides, and a file with neither is refused.
        f.gets[5].1["versions"][0]["hashes"] = json!({});
        assert!(install(&f, &inst, &[], &target(), "cf:200", None, &|_, _, _| {}).is_err());
        f.gets[2].1["fingerprint"] = json!(crate::curseforge::fingerprint(b"tampered"));
        assert_eq!(install(&f, &inst, &[], &target(), "cf:200", None, &|_, _, _| {}).unwrap(), vec!["cf200-1.0.jar"]);
        cleanup(&inst);
    }

    #[test]
    fn curseforge_no_third_party_downloads_answers_needs_browser_then_picks_up_the_download() {
        let inst = temp_instance("cf-browser");
        let mut f = cf_fake();
        // The file list already says so: refused before anything (the dep included) is written.
        let mut locked = cf_version("100", "5002", "2.0", "2026-03-01T00:00:00Z", "release", &["200"], b"jei-2");
        locked["downloadable"] = Value::from(false);
        f.gets[4].1 = json!({ "versions": [locked] });
        let e = install(&f, &inst, &[], &target(), "cf:100", None, &|_, _, _| {}).unwrap_err();
        let v: Value = serde_json::from_str(e.strip_prefix(NEEDS_BROWSER).expect("needsBrowser")).unwrap();
        assert_eq!((v["fileName"].as_str(), v["title"].as_str()), (Some("cf100-2.0.jar"), Some("Just Enough")));
        assert!(v["url"].as_str().unwrap().starts_with("https://www.curseforge.com/"));
        assert_eq!(fs::read_dir(inst.join("mods")).unwrap().count(), 0);
        assert!(readable(e).contains("only allows downloads on the CurseForge site"));
        // The download route can say it too (the switch flipped since the list was cached).
        let mut f = cf_fake();
        f.gets[2].1 = json!({ "downloadable": false, "reason": "distribution_disabled", "url": "https://www.curseforge.com/x/files/6001", "fileName": "cf200-1.0.jar" });
        let e = install(&f, &inst, &[], &target(), "cf:200", None, &|_, _, _| {}).unwrap_err();
        assert!(e.starts_with(NEEDS_BROWSER), "{e}");
        // The player downloads it in the browser; the page then asks for it to be picked up.
        let downloads = inst.parent().unwrap().parent().unwrap().join("Downloads");
        fs::create_dir_all(&downloads).unwrap();
        let sha = s(&v, "sha1");
        assert_eq!(pick_up_download(&inst, &downloads, "cf100-2.0.jar", &sha).unwrap(), None, "not downloaded yet");
        fs::write(downloads.join("cf100-2.0.jar"), b"half").unwrap();
        assert!(pick_up_download(&inst, &downloads, "cf100-2.0.jar", &sha).is_err(), "wrong bytes are refused");
        fs::write(downloads.join("cf100-2.0.jar"), b"jei-2").unwrap();
        assert_eq!(pick_up_download(&inst, &downloads, "cf100-2.0.jar", &sha).unwrap().as_deref(), Some("cf100-2.0.jar"));
        assert_eq!(fs::read(inst.join("mods/cf100-2.0.jar")).unwrap(), b"jei-2");
        assert!(downloads.join("cf100-2.0.jar").is_file(), "the Downloads copy is left alone");
        assert!(pick_up_download(&inst, &downloads, "../x.jar", "").is_err());
        cleanup(&inst);
    }

    #[test]
    fn curseforge_fingerprints_name_hand_dropped_jars_once_and_fix_sees_their_loader() {
        let inst = temp_instance("cf-print");
        fs::write(inst.join("mods/handmade.jar"), b"jei-1").unwrap();
        fs::write(inst.join("mods/mystery.jar"), b"nobody knows").unwrap();
        // Proxy unavailable (plain Modrinth fake): unknown, and NOT marked checked, so it is asked once it serves.
        let rows = list(&empty_modrinth(), &inst, &[]);
        assert!(rows.iter().all(|r| r["source"] == "file"));
        let idx = load_index(&inst);
        assert!(idx["known"][sha1_bytes(b"jei-1")]["cfChecked"].is_null());
        let mut f = cf_fake();
        let mut file = cf_version("100", "5001", "1.0", "2026-01-01T00:00:00Z", "release", &[], b"jei-1");
        file["loaders"] = json!(["forge"]);
        f.prints = vec![(crate::curseforge::fingerprint(b"jei-1"), json!({ "fingerprint": crate::curseforge::fingerprint(b"jei-1"), "projectId": "100", "file": file, "mod": { "title": "Just Enough", "author": "mezz", "iconUrl": null } }))];
        // Known entries from the earlier pass are a day fresh for Modrinth; CurseForge is still asked.
        let rows = list(&f, &inst, &[]);
        let hand = rows.iter().find(|r| r["file"] == "handmade.jar").unwrap();
        assert_eq!((hand["source"].as_str(), hand["id"].as_str(), hand["title"].as_str()), (Some("curseforge"), Some("100"), Some("Just Enough")));
        assert_eq!(rows.iter().find(|r| r["file"] == "mystery.jar").unwrap()["source"], "file");
        let prints = |f: &CfFake| f.inner.calls.lock().unwrap().iter().filter(|c| c.starts_with("CFPOST /curseforge/fingerprints")).count();
        assert_eq!(prints(&f), 1);
        list(&f, &inst, &[]);
        assert_eq!(prints(&f), 1, "inside one operation the answers (match and miss) are kept in memory");
        // Nothing CurseForge said is on disk: the match keeps only its ids, the miss no marker at all.
        let disk: Value = serde_json::from_str(&fs::read_to_string(index_path(&inst)).unwrap()).unwrap();
        let hand = &disk["known"][sha1_bytes(b"jei-1")];
        assert_eq!(hand, &json!({ "source": "curseforge", "id": "cf:100", "versionId": "5001", "checked": hand["checked"] }));
        let text = fs::read_to_string(index_path(&inst)).unwrap();
        assert!(!text.contains("Just Enough") && !text.contains("cfMiss") && !text.contains("cfChecked") && !text.contains("loaders") && !text.contains("mezz"), "{text}");
        // Once memory has gone (a later launcher run), the next list asks again.
        cf_mem(|m| m.known.retain(|(i, _), _| i != &inst));
        let rows = list(&f, &inst, &[]);
        assert_eq!(prints(&f), 2);
        assert_eq!(rows.iter().find(|r| r["file"] == "handmade.jar").unwrap()["title"], "Just Enough");
        // fix: a Forge file in a Fabric profile is turned off, from the index entry alone (no Modrinth call).
        let mut lines = vec![];
        let items = fix(&f, &inst, &[], &target(), &mut lines);
        assert_eq!(items.len(), 1, "{lines:?}");
        assert_eq!(items[0]["kind"], "wrong-version");
        assert!(inst.join("mods-disabled/handmade.jar").is_file());
        cleanup(&inst);
    }

    #[test]
    fn curseforge_updates_from_latest_file_and_apply_through_install() {
        let inst = temp_instance("cf-update");
        let f = cf_fake();
        install(&f, &inst, &[], &target(), "cf:100", Some("5001"), &|_, _, _| {}).unwrap();
        assert!(inst.join("mods/cf100-1.0.jar").is_file());
        let items = check_updates(&f, &inst, &target(), &[]).unwrap();
        assert_eq!(items.len(), 1, "{items:?}");
        assert_eq!((items[0]["key"].as_str(), items[0]["to"].as_str(), items[0]["changelog"].as_str()), (Some("cf100-1.0.jar"), Some("cf100-2.0"), Some("<p>Two</p>")));
        let row = list(&f, &inst, &[]).into_iter().find(|r| r["file"] == "cf100-1.0.jar").unwrap();
        assert_eq!(row["update"]["to"], "cf100-2.0");
        let (written, failed) = update(&f, &inst, &[], &target(), None, &|_, _, _| {});
        assert!(failed.is_empty(), "{failed:?}");
        assert_eq!(written, vec!["cf100-2.0.jar".to_string()]);
        assert!(!inst.join("mods/cf100-1.0.jar").exists() && backups_dir(&inst).join("cf100-1.0.jar").is_file());
        assert!(check_updates(&f, &inst, &target(), &[]).unwrap().is_empty(), "up to date now");
        // A beta latestFile is not offered to a release jar; an older file id is never "newer".
        let k = json!({ "versionId": "5002", "channel": "release" });
        assert!(cf_newer(&k, &json!({ "fileId": "5003", "fileName": "b.jar", "channel": "beta" })).is_none());
        assert!(cf_newer(&k, &json!({ "fileId": "4000", "fileName": "old.jar", "channel": "release" })).is_none());
        assert_eq!(cf_newer(&k, &json!({ "fileId": 5003, "fileName": "n.jar", "channel": "release" })), Some(("5003".into(), "n".into())));
        cleanup(&inst);
    }
}
