//! "Import a modpack": part of making a profile, skippable.
//!
//! Reads two kinds of file:
//! - a **Modrinth `.mrpack`** (`modrinth.index.json` at the root): a list of files to download, each with SHA-1 and
//!   SHA-512, plus `overrides/` and `client-overrides/` folders copied into the game folder. Prism, ATLauncher and
//!   the Modrinth App all export this format too.
//! - **our own "Export to share" zip** (`sourclient-profile.json` at the root, written by `profcopy.rs`): the
//!   profile's settings plus `mods/`, `config/`, options and servers.
//!
//! A CurseForge pack (`manifest.json`) is recognised and refused with a plain message for now: it needs a bulk
//! file route on the backend and a "download these yourself" list before it can work.
//!
//! Actions: `modpack.pick` (file picker, then the same answer as inspect), `modpack.inspect {path}` (what would
//! happen: name, version, loader, file count, download size, what is skipped and why - or `refused`), and
//! `modpack.import {path, name}` (makes the profile, answers at once, then works in the background and pushes
//! `modpack.progress {profile, done, total, current}` and `modpack.done {profile, added, failed[], message}`).
//!
//! **Safety**, every pack, before anything is written:
//! - nothing runs that the pack could not run itself: only game versions and loaders this launcher installs
//!   (`version::supported`, the same table Play reads), so a pack for 1.20.1 Forge is refused up front;
//! - every path (zip entry or `files[].path`) must stay inside the new game folder: no `..`, no absolute paths, no
//!   drive letters or `:`, no Windows device names, no symlink entries; and never into `sourclient/`, never onto
//!   Sour Client's own jar names, never the harness flag file;
//! - zip bombs: at most 50,000 entries and 4 GB unpacked, and each entry is cut off at the size it declared;
//! - downloads: HTTPS only, from the hosts Modrinth allows in packs, each checked against its SHA-1 and SHA-512
//!   (a mismatch is refused and the `.part` deleted);
//! - our export's `extraJavaArgs` and `javaMajor` are never taken (they would run on the player's PC unseen);
//! - a pack's copy of a mod Sour Client already brings (Sodium, Fabric API... on 1.21.11) is skipped.
//!
//! The new profile records what came from the pack in `sourclient/modpack.json` (name, version, source, and the
//! path + SHA-1 of every file it added), so a later pack update can replace exactly those.

use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

const MAX_ENTRIES: usize = 50_000;
const MAX_UNPACKED: u64 = 4 * 1024 * 1024 * 1024;
const WORKERS: usize = 4;
/// Where a `.mrpack` may send us for a file (Modrinth's own allow list for packs on their site).
const HOSTS: [&str; 5] = ["cdn.modrinth.com", "github.com", "raw.githubusercontent.com", "gitlab.com", "objects.githubusercontent.com"];
/// File names in `mods/` that are Sour Client's own; a pack never replaces them.
const OURS: [&str; 5] = ["sourclient-core-", "perf12111-", "perf263-", "extra189-", "sourclient-"];
/// Windows device names: `CON.txt` opens the console, not a file.
const DEVICES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6",
    "LPT7", "LPT8", "LPT9",
];

/// Files the player picked or the page asked about: import only takes a path that was inspected first.
static SEEN: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
/// One import at a time (two would race on the profiles list).
static RUNNING: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Mrpack,
    Sour,
}

#[derive(Debug, Clone)]
pub struct PackFile {
    /// Where it goes, relative to the game folder, forward slashes.
    pub path: String,
    pub urls: Vec<String>,
    pub sha1: String,
    pub sha512: String,
    pub size: u64,
}

#[derive(Debug, Clone)]
pub struct Plan {
    pub kind: Kind,
    pub name: String,
    pub version: String,
    pub mc: String,
    /// "Forge" / "Fabric" / "Vanilla", as a profile stores it.
    pub loader: String,
    pub files: Vec<PackFile>,
    /// Zip entry name -> where it goes (relative), in the order they are written (later wins).
    pub copies: Vec<(String, String)>,
    pub skipped: Vec<String>,
    pub warnings: Vec<String>,
    /// From our own export: RAM and window size.
    pub settings: Value,
}

impl Plan {
    fn download_size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
    fn mods(&self) -> usize {
        self.files.iter().filter(|f| f.path.starts_with("mods/")).count()
            + self.copies.iter().filter(|(_, to)| to.starts_with("mods/") && to.to_lowercase().ends_with(".jar")).count()
    }
}

pub async fn handle(app: &AppHandle, action: &str, request: &Value) -> Option<Result<String, String>> {
    if !matches!(action, "modpack.pick" | "modpack.inspect" | "modpack.import") {
        return None;
    }
    let state = app.state::<crate::state::StateHub>().get(&[]).unwrap_or(Value::Null);
    if action == "modpack.import" {
        return Some(start(app, request, &state).await);
    }
    let (app2, request, action) = (app.clone(), request.clone(), action.to_string());
    let answer = tauri::async_runtime::spawn_blocking(move || {
        let path = if action == "modpack.pick" {
            let owner = crate::shots::owner(&app2);
            match crate::appearance::pick_files(owner, "Import a modpack", "Modpacks (.mrpack, .zip)", "*.mrpack;*.zip") {
                Ok(picked) => match picked.into_iter().next() {
                    Some(p) => PathBuf::from(p),
                    None => return json!({ "cancelled": true }),
                },
                Err(e) => return json!({ "error": format!("Could not open the file picker: {e}") }),
            }
        } else {
            PathBuf::from(request["path"].as_str().unwrap_or(""))
        };
        describe(&path, &state)
    })
    .await
    .unwrap_or_else(|e| json!({ "error": format!("modpack: the worker stopped: {e}") }));
    Some(Ok(answer.to_string()))
}

/// The page's answer for one file: the plan in words, or `refused` with the reason.
fn describe(path: &Path, state: &Value) -> Value {
    let taken = names(state);
    match inspect(path, state) {
        Ok(plan) => {
            SEEN.lock().unwrap().push(path.to_path_buf());
            json!({
                "ok": true,
                "path": path.display().to_string(),
                "name": crate::imports::unique_name(&plan.name, &taken),
                "packName": plan.name,
                "version": plan.version,
                "mc": plan.mc,
                "loader": plan.loader,
                "kind": if plan.kind == Kind::Mrpack { "modrinth" } else { "sourclient" },
                "mods": plan.mods(),
                "downloads": plan.files.len(),
                "files": plan.copies.len(),
                "downloadMb": (plan.download_size() as f64 / 1_048_576.0 * 10.0).round() / 10.0,
                "skipped": plan.skipped,
                "warnings": plan.warnings,
            })
        }
        Err(reason) => json!({ "refused": reason, "path": path.display().to_string() }),
    }
}

fn names(state: &Value) -> Vec<String> {
    state["profiles"].as_array().into_iter().flatten().filter_map(|p| p["name"].as_str().map(String::from)).collect()
}

// ---- reading a pack --------------------------------------------------------------------------------

pub fn inspect(path: &Path, state: &Value) -> Result<Plan, String> {
    let file = fs::File::open(path).map_err(|e| format!("Could not open {}: {e}", file_label(path)))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| format!("{} is not a modpack (it is not a zip file).", file_label(path)))?;
    if zip.len() > MAX_ENTRIES {
        return Err(format!("{} has {} files inside, more than a modpack should. It was not imported.", file_label(path), zip.len()));
    }
    let mut unpacked = 0u64;
    for i in 0..zip.len() {
        unpacked = unpacked.saturating_add(zip.by_index_raw(i).map(|f| f.size()).unwrap_or(0));
    }
    if unpacked > MAX_UNPACKED {
        return Err(format!("{} would unpack to more than 4 GB. It was not imported.", file_label(path)));
    }
    let read = |zip: &mut zip::ZipArchive<fs::File>, name: &str| -> Option<String> {
        let mut entry = zip.by_name(name).ok()?;
        let mut text = String::new();
        (&mut entry).take(16 * 1024 * 1024).read_to_string(&mut text).ok()?;
        Some(text)
    };
    if let Some(index) = read(&mut zip, "modrinth.index.json") {
        let index: Value = serde_json::from_str(&index).map_err(|e| format!("The pack's modrinth.index.json could not be read: {e}"))?;
        let names: Vec<String> = zip.file_names().map(str::to_string).collect();
        let mut plan = mrpack(&index, &names, |n| symlink(&mut zip, n))?;
        skip_bundled(&mut plan, state);
        return Ok(plan);
    }
    if let Some(settings) = read(&mut zip, "sourclient-profile.json") {
        let settings: Value = serde_json::from_str(&settings).map_err(|e| format!("The profile file inside could not be read: {e}"))?;
        let names: Vec<String> = zip.file_names().map(str::to_string).collect();
        return sour(&settings, &names, |n| symlink(&mut zip, n), &file_label(path));
    }
    if read(&mut zip, "manifest.json").is_some_and(|m| m.contains("minecraftModpack")) {
        return Err("This is a CurseForge modpack. Sour Client can import Modrinth packs (.mrpack) and Sour Client profile exports for now; CurseForge packs are coming. Most packs on CurseForge are also on Modrinth.".into());
    }
    Err(format!("{} is not a modpack Sour Client knows: it has no modrinth.index.json or sourclient-profile.json inside.", file_label(path)))
}

fn file_label(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "That file".into())
}

fn symlink(zip: &mut zip::ZipArchive<fs::File>, name: &str) -> bool {
    zip.by_name(name).ok().and_then(|f| f.unix_mode()).is_some_and(|m| m & 0o170000 == 0o120000)
}

/// A Modrinth `.mrpack` index into a plan (pure: the zip's entry names are passed in, for tests).
pub fn mrpack(index: &Value, entries: &[String], mut is_link: impl FnMut(&str) -> bool) -> Result<Plan, String> {
    if index["game"].as_str().unwrap_or("minecraft") != "minecraft" {
        return Err("This pack is not for Minecraft.".into());
    }
    if index["formatVersion"].as_i64().unwrap_or(1) != 1 {
        return Err(format!("This pack uses a newer pack format ({}) than Sour Client reads.", index["formatVersion"]));
    }
    let deps = &index["dependencies"];
    let mc = deps["minecraft"].as_str().unwrap_or("").to_string();
    if mc.is_empty() {
        return Err("This pack has no Minecraft version set.".into());
    }
    let mut warnings = Vec::new();
    let known = ["minecraft", "forge", "neoforge", "fabric-loader", "quilt-loader"];
    if let Some(other) = deps.as_object().and_then(|d| d.keys().find(|k| !known.contains(&k.as_str()))) {
        return Err(format!("This pack needs {other}, which Sour Client cannot install."));
    }
    let (loader, asked) = if let Some(v) = deps["forge"].as_str() {
        ("Forge", v.to_string())
    } else if let Some(v) = deps["fabric-loader"].as_str() {
        ("Fabric", v.to_string())
    } else if deps.get("neoforge").is_some() {
        ("NeoForge", String::new())
    } else if deps.get("quilt-loader").is_some() {
        ("Quilt", String::new())
    } else {
        ("Vanilla", String::new())
    };
    if !crate::version::supported(loader, &mc) {
        let what = if loader == "Vanilla" { String::new() } else { format!(" with {loader}") };
        return Err(format!("This pack is for Minecraft {mc}{what}. Sour Client can run packs for {} right now.", crate::version::supported_text()));
    }
    if loader == "Fabric" {
        if let Some(ours) = crate::version::fabric_loader(&mc).filter(|o| *o != asked) {
            warnings.push(format!("The pack was made with Fabric Loader {asked}; Sour Client uses {ours}. Most packs run fine on the newer loader."));
        }
    }
    let mut files = Vec::new();
    let mut skipped = Vec::new();
    for f in index["files"].as_array().into_iter().flatten() {
        let raw = f["path"].as_str().unwrap_or("");
        let label = raw.rsplit('/').next().unwrap_or(raw).to_string();
        if f["env"]["client"].as_str() == Some("unsupported") {
            skipped.push(format!("{label} (server only)"));
            continue;
        }
        let Some(path) = safe_rel(raw) else { return Err(format!("The pack tries to write outside its folder ({raw}). It was not imported.")) };
        if let Some(why) = protected(&path) {
            return Err(format!("The pack tries to replace {why} ({raw}). It was not imported."));
        }
        let (sha1, sha512) = (hex(&f["hashes"]["sha1"]), hex(&f["hashes"]["sha512"]));
        if sha1.len() != 40 || sha512.len() != 128 {
            return Err(format!("{label} has no proper checksum in the pack, so it cannot be checked. It was not imported."));
        }
        let urls: Vec<String> = f["downloads"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|u| allowed(u)).map(str::to_string).collect();
        if urls.is_empty() {
            return Err(format!("{label} downloads from a site Sour Client does not trust. It was not imported."));
        }
        files.push(PackFile { path, urls, sha1, sha512, size: f["fileSize"].as_u64().unwrap_or(0) });
    }
    let mut copies = Vec::new();
    for prefix in ["overrides/", "client-overrides/"] {
        for name in entries.iter().filter(|n| n.starts_with(prefix) && !n.ends_with('/')) {
            let rel = &name[prefix.len()..];
            let Some(path) = safe_rel(rel) else { return Err(format!("The pack tries to write outside its folder ({name}). It was not imported.")) };
            if is_link(name) {
                return Err(format!("The pack holds a link ({name}) where a file should be. It was not imported."));
            }
            if let Some(why) = protected(&path) {
                return Err(format!("The pack tries to replace {why} ({name}). It was not imported."));
            }
            copies.push((name.clone(), path));
        }
    }
    let unknown_jars = copies.iter().filter(|(_, to)| to.starts_with("mods/") && to.to_lowercase().ends_with(".jar")).count();
    if unknown_jars > 0 {
        warnings.push(format!(
            "{unknown_jars} {} inside the pack file instead of from Modrinth, so {} not checked by Modrinth.",
            if unknown_jars == 1 { "mod comes" } else { "mods come" },
            if unknown_jars == 1 { "it was" } else { "they were" }
        ));
    }
    Ok(Plan {
        kind: Kind::Mrpack,
        name: clean_name(index["name"].as_str().unwrap_or("Modpack")),
        version: index["versionId"].as_str().unwrap_or("").to_string(),
        mc,
        loader: loader.to_string(),
        files,
        copies,
        skipped,
        warnings,
        settings: Value::Null,
    })
}

/// Our own export zip into a plan: every entry but the settings file is copied (pure, for tests).
pub fn sour(settings: &Value, entries: &[String], mut is_link: impl FnMut(&str) -> bool, label: &str) -> Result<Plan, String> {
    let mc = settings["gameVersion"].as_str().unwrap_or("1.8.9").to_string();
    let loader = match settings["modLoader"].as_str().unwrap_or("Forge").to_lowercase().as_str() {
        "fabric" => "Fabric",
        "vanilla" => "Vanilla",
        "forge" => "Forge",
        other => return Err(format!("This profile uses {other}, which Sour Client cannot install.")),
    };
    if !crate::version::supported(loader, &mc) {
        return Err(format!("This profile is for Minecraft {mc} with {loader}. Sour Client can run {} right now.", crate::version::supported_text()));
    }
    let mut copies = Vec::new();
    let mut skipped = Vec::new();
    for name in entries.iter().filter(|n| *n != "sourclient-profile.json" && !n.ends_with('/')) {
        let Some(path) = safe_rel(name) else { return Err(format!("{label} tries to write outside its folder ({name}). It was not imported.")) };
        if is_link(name) {
            return Err(format!("{label} holds a link ({name}) where a file should be. It was not imported."));
        }
        if let Some(why) = protected(&path) {
            skipped.push(format!("{} ({why})", path.rsplit('/').next().unwrap_or(&path)));
            continue;
        }
        copies.push((name.clone(), path));
    }
    let mut warnings = Vec::new();
    if settings["extraJavaArgs"].as_str().is_some_and(|a| !a.trim().is_empty()) {
        warnings.push("The profile had its own Java arguments. They were left out; you can add them in the profile's settings.".into());
    }
    let jars = copies.iter().filter(|(_, to)| to.starts_with("mods/") && to.to_lowercase().ends_with(".jar")).count();
    if jars > 0 {
        warnings.push(format!("{jars} {} from the file, made by whoever shared it.", if jars == 1 { "mod comes" } else { "mods come" }));
    }
    let keep = json!({ "maxRamMb": settings["maxRamMb"], "windowResolution": settings["windowResolution"] });
    Ok(Plan {
        kind: Kind::Sour,
        name: clean_name(settings["name"].as_str().unwrap_or("Shared profile")),
        version: settings["exportedBy"].as_str().unwrap_or("").to_string(),
        mc,
        loader: loader.to_string(),
        files: Vec::new(),
        copies,
        skipped,
        warnings,
        settings: keep,
    })
}

/// A pack's copy of a mod Sour Client brings itself is left out.
fn skip_bundled(plan: &mut Plan, state: &Value) {
    let ours = crate::modlocal::bundled_projects(state, &plan.mc, &plan.loader);
    if ours.is_empty() {
        return;
    }
    plan.files.retain(|f| {
        let project = f.urls.iter().find_map(|u| u.split("cdn.modrinth.com/data/").nth(1).and_then(|r| r.split('/').next()).map(str::to_string));
        match project.and_then(|p| ours.get(&p).cloned()) {
            Some(title) => {
                plan.skipped.push(format!("{} (Sour Client already includes {title})", f.path.rsplit('/').next().unwrap_or(&f.path)));
                false
            }
            None => true,
        }
    });
}

fn clean_name(raw: &str) -> String {
    let name: String = raw.chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(48).collect();
    if name.is_empty() { "Modpack".into() } else { name }
}

fn hex(v: &Value) -> String {
    v.as_str().map(|s| s.trim().to_lowercase()).filter(|s| s.chars().all(|c| c.is_ascii_hexdigit())).unwrap_or_default()
}

/// HTTPS on a host packs may use (a subdomain of one counts).
pub fn allowed(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("").to_lowercase();
    if host.contains('@') || host.contains(':') {
        return false;
    }
    HOSTS.iter().any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

/// A relative path that stays inside the folder it is joined to, with forward slashes; None when it could
/// escape or Windows would read it as something else.
pub fn safe_rel(raw: &str) -> Option<String> {
    let path = raw.replace('\\', "/");
    if path.is_empty() || path.starts_with('/') || path.contains(':') || path.chars().any(|c| c.is_control()) {
        return None;
    }
    let parts: Vec<&str> = path.split('/').collect();
    for part in &parts {
        if part.is_empty() || *part == "." || *part == ".." || part.ends_with('.') || part.ends_with(' ') || part.chars().any(|c| "<>\"|?*".contains(c)) {
            return None;
        }
        let stem = part.split('.').next().unwrap_or("").to_uppercase();
        if DEVICES.contains(&stem.as_str()) {
            return None;
        }
    }
    Some(parts.join("/"))
}

/// What a path would overwrite that a pack may never touch, in words.
pub fn protected(rel: &str) -> Option<&'static str> {
    let lower = rel.to_lowercase();
    let first = lower.split('/').next().unwrap_or("");
    if first == "sourclient" {
        return Some("Sour Client's own files");
    }
    if lower.rsplit('/').next() == Some("experiment-jvm-flags.txt") {
        return Some("a launcher settings file");
    }
    if let Some(file) = lower.strip_prefix("mods/") {
        let file = file.rsplit('/').next().unwrap_or(file);
        if OURS.iter().any(|p| file.starts_with(p)) {
            return Some("Sour Client's own mod");
        }
    }
    None
}

// ---- importing ------------------------------------------------------------------------------------

async fn start(app: &AppHandle, request: &Value, state: &Value) -> Result<String, String> {
    let path = PathBuf::from(request["path"].as_str().unwrap_or(""));
    if !SEEN.lock().unwrap().contains(&path) {
        return Ok(json!({ "error": "Pick the modpack again." }).to_string());
    }
    let plan = match inspect(&path, state) {
        Ok(plan) => plan,
        Err(reason) => return Ok(json!({ "error": reason }).to_string()),
    };
    let Ok(guard) = RUNNING.try_lock() else { return Ok(json!({ "error": "A modpack is already being imported. Wait for it to finish." }).to_string()) };
    drop(guard);
    let wanted = request["name"].as_str().filter(|n| !n.trim().is_empty()).map(clean_name).unwrap_or_else(|| plan.name.clone());
    let name = crate::imports::unique_name(&wanted, &names(state));
    let made = crate::profiles::create_imported_profile(app, &name, None).await?;
    let Some(instance) = made["importInstance"].as_str().map(PathBuf::from) else { return Ok(json!({ "error": "The profile could not be created." }).to_string()) };
    if let Some(e) = made["importError"].as_str() {
        return Ok(json!({ "error": e }).to_string());
    }
    // The profile is made as Forge 1.8.9: set what the pack runs on (and our export's RAM + window size).
    let after = app.state::<crate::state::StateHub>().get(&[]).unwrap_or(Value::Null);
    let id = after["activeProfileId"].as_str().unwrap_or("").to_string();
    let mut profiles = after["profiles"].clone();
    if let Some(p) = profiles.as_array_mut().and_then(|l| l.iter_mut().find(|p| p["id"].as_str() == Some(id.as_str()))) {
        p["gameVersion"] = json!(plan.mc);
        p["modLoader"] = json!(plan.loader);
        p["notes"] = json!(if plan.kind == Kind::Mrpack { format!("From the modpack {} {}", plan.name, plan.version).trim().to_string() } else { format!("Imported from {}", plan.name) });
        if let Some(ram) = plan.settings["maxRamMb"].as_i64().filter(|r| (1024..=65536).contains(r)) {
            p["maxRamMb"] = json!(ram);
        }
        if let Some(res) = plan.settings["windowResolution"].as_str().filter(|r| r.len() < 24) {
            p["windowResolution"] = json!(res);
        }
    }
    crate::actions::set_many(app, vec![(vec!["profiles".into()], profiles)]).await?;
    let app2 = app.clone();
    let (profile_name, pack_path) = (name.clone(), path.clone());
    std::thread::spawn(move || {
        let _one = RUNNING.lock().unwrap();
        let push = |v: Value| app2.state::<crate::PushQueue>().push(&app2, v);
        let report = run(&plan, &pack_path, &instance, &|done, total, current: &str| {
            push(json!({ "type": "modpack.progress", "profile": profile_name, "done": done, "total": total, "current": current }));
        });
        crate::profmods::scan_later(&app2);
        let message = match (&report.error, report.failed.len()) {
            (Some(e), _) => format!("{profile_name} was made, but the import stopped: {e}"),
            (None, 0) => format!("{profile_name} is ready"),
            (None, n) => format!("{profile_name} is ready, but {n} {} could not be downloaded", if n == 1 { "file" } else { "files" }),
        };
        push(json!({ "type": "modpack.done", "profile": profile_name, "added": report.added, "failed": report.failed, "message": message }));
        push(json!({ "type": "toast", "message": message }));
    });
    let mut answer = made;
    answer["started"] = json!(true);
    answer["profile"] = json!(name);
    Ok(answer.to_string())
}

#[derive(Debug, Default)]
pub struct Report {
    pub added: usize,
    pub failed: Vec<String>,
    pub error: Option<String>,
}

/// Copies, then downloads, then the record. Never leaves a `.part` behind.
pub fn run(plan: &Plan, pack: &Path, instance: &Path, progress: &(dyn Fn(usize, usize, &str) + Sync)) -> Report {
    let mut report = Report::default();
    let total = plan.copies.len() + plan.files.len();
    let mut written: Vec<(String, String)> = Vec::new();
    if let Err(e) = copy_out(plan, pack, instance, &mut written, &|n, current| progress(n, total, current)) {
        report.error = Some(e);
        return report;
    }
    let done = Mutex::new(written.len());
    let queue = Mutex::new(plan.files.iter().collect::<Vec<_>>());
    let results: Mutex<Vec<Result<(String, String), String>>> = Mutex::new(Vec::new());
    let client = match crate::http::Client::with_agent(&format!("SourClient/{} (sourclient.com)", env!("CARGO_PKG_VERSION"))) {
        Ok(c) => Some(c),
        Err(e) => {
            report.error = Some(format!("no network client ({e})"));
            None
        }
    };
    if let Some(client) = &client {
        std::thread::scope(|scope| {
            for _ in 0..WORKERS.min(plan.files.len().max(1)) {
                scope.spawn(|| loop {
                    let Some(file) = queue.lock().unwrap().pop() else { break };
                    let label = file.path.rsplit('/').next().unwrap_or(&file.path).to_string();
                    let result = fetch(&|url, to| client.download_to(url, to), file, instance).map(|sha1| (file.path.clone(), sha1)).map_err(|e| format!("{label}: {e}"));
                    results.lock().unwrap().push(result);
                    let mut n = done.lock().unwrap();
                    *n += 1;
                    progress(*n, total, &label);
                });
            }
        });
    }
    for r in results.into_inner().unwrap() {
        match r {
            Ok(pair) => written.push(pair),
            Err(e) => report.failed.push(e),
        }
    }
    report.added = written.len();
    let record = json!({
        "format": 1,
        "source": if plan.kind == Kind::Mrpack { "modrinth" } else { "sourclient" },
        "name": plan.name,
        "version": plan.version,
        "minecraft": plan.mc,
        "loader": plan.loader,
        "importedAt": chrono::Utc::now().to_rfc3339(),
        "files": written.iter().map(|(p, h)| json!({ "path": p, "sha1": h })).collect::<Vec<_>>(),
        "failed": report.failed,
    });
    let dir = instance.join("sourclient");
    let _ = fs::create_dir_all(&dir).and_then(|_| fs::write(dir.join("modpack.json"), serde_json::to_string_pretty(&record).unwrap_or_default()));
    report
}

/// The zip's own files into the game folder, each cut off at the size it declared.
fn copy_out(plan: &Plan, pack: &Path, instance: &Path, written: &mut Vec<(String, String)>, progress: &dyn Fn(usize, &str)) -> Result<(), String> {
    if plan.copies.is_empty() {
        return Ok(());
    }
    let mut zip = zip::ZipArchive::new(fs::File::open(pack).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let root = instance.to_path_buf();
    for (i, (entry, rel)) in plan.copies.iter().enumerate() {
        let to = root.join(rel);
        if !to.starts_with(&root) {
            return Err(format!("{rel} is outside the profile folder"));
        }
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("{rel}: {e}"))?;
        }
        let mut file = zip.by_name(entry).map_err(|e| format!("{entry}: {e}"))?;
        let declared = file.size();
        let part = part_of(&to);
        let mut out = fs::File::create(&part).map_err(|e| format!("{rel}: {e}"))?;
        let copied = std::io::copy(&mut (&mut file).take(declared + 1), &mut out);
        drop(out);
        match copied {
            Ok(n) if n <= declared => {}
            Ok(_) => {
                let _ = fs::remove_file(&part);
                return Err(format!("{rel} is bigger than the pack says"));
            }
            Err(e) => {
                let _ = fs::remove_file(&part);
                return Err(format!("{rel}: {e}"));
            }
        }
        if to.exists() {
            let _ = fs::remove_file(&to);
        }
        fs::rename(&part, &to).map_err(|e| format!("{rel}: {e}"))?;
        written.push((rel.clone(), crate::http::sha1_file(&to).unwrap_or_default()));
        progress(i + 1, rel.rsplit('/').next().unwrap_or(rel));
    }
    Ok(())
}

fn part_of(to: &Path) -> PathBuf {
    let mut name = to.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(".part");
    to.with_file_name(name)
}

/// One pack file: each URL in turn into `.part`, both hashes checked, then renamed. The SHA-1 on success.
pub fn fetch(download: &dyn Fn(&str, &Path) -> Result<(), String>, file: &PackFile, instance: &Path) -> Result<String, String> {
    let to = instance.join(&file.path);
    if !to.starts_with(instance) {
        return Err("outside the profile folder".into());
    }
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let part = part_of(&to);
    let mut last = String::from("no download link");
    for url in &file.urls {
        let _ = fs::remove_file(&part);
        if let Err(e) = download(url, &part) {
            last = e;
            continue;
        }
        let (sha1, sha512) = (crate::http::sha1_file(&part).unwrap_or_default(), sha512_file(&part).unwrap_or_default());
        if sha1 != file.sha1 || sha512 != file.sha512 {
            last = "the download did not match the pack's checksum".into();
            continue;
        }
        if to.exists() {
            let _ = fs::remove_file(&to);
        }
        return match fs::rename(&part, &to) {
            Ok(()) => Ok(sha1),
            Err(e) => {
                let _ = fs::remove_file(&part);
                Err(e.to_string())
            }
        };
    }
    let _ = fs::remove_file(&part);
    Err(last)
}

pub fn sha512_file(path: &Path) -> Result<String, String> {
    use sha2::Digest;
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = sha2::Sha512::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sour-modpack-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn sha1_of(bytes: &[u8]) -> String {
        let p = tmp("h1").join("x");
        fs::write(&p, bytes).unwrap();
        crate::http::sha1_file(&p).unwrap()
    }

    fn sha512_of(bytes: &[u8]) -> String {
        use sha2::Digest;
        sha2::Sha512::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
    }

    fn index(deps: Value, files: Value) -> Value {
        json!({ "formatVersion": 1, "game": "minecraft", "name": "Cool Pack", "versionId": "2.0", "dependencies": deps, "files": files })
    }

    fn file(path: &str, url: &str) -> Value {
        json!({ "path": path, "hashes": { "sha1": "a".repeat(40), "sha512": "b".repeat(128) }, "downloads": [url], "fileSize": 1000 })
    }

    #[test]
    fn bad_paths_are_refused() {
        for bad in ["../x.jar", "mods/../../x", "/etc/passwd", "C:/Windows/x", "mods\\..\\..\\x", "a//b", "mods/CON.jar", "mods/x.jar:ads", "mods/x. ", "./x", ""] {
            assert_eq!(safe_rel(bad), None, "{bad:?} must be refused");
        }
        assert_eq!(safe_rel("mods\\sodium.jar").as_deref(), Some("mods/sodium.jar"));
        assert_eq!(safe_rel("config/a/b.toml").as_deref(), Some("config/a/b.toml"));
        assert!(protected("sourclient/runtime-lock.json").is_some());
        assert!(protected("SourClient/x").is_some());
        assert!(protected("mods/sourclient-core-game-side-SourClient-1.8.9.jar").is_some());
        assert!(protected("mods/perf12111-sodium.jar").is_some());
        assert!(protected("settings/experiment-jvm-flags.txt").is_some());
        assert!(protected("mods/sodium.jar").is_none());
        assert!(protected("saves/World/level.dat").is_none());
    }

    #[test]
    fn only_https_on_known_hosts() {
        assert!(allowed("https://cdn.modrinth.com/data/AANobbMI/versions/x/sodium.jar"));
        assert!(allowed("https://github.com/a/b/releases/download/1/x.jar"));
        assert!(!allowed("http://cdn.modrinth.com/data/x.jar"));
        assert!(!allowed("https://evil.example/x.jar"));
        assert!(!allowed("https://cdn.modrinth.com.evil.example/x.jar"));
        assert!(!allowed("https://cdn.modrinth.com@evil.example/x.jar"));
        assert!(!allowed("https://notgithub.com/x.jar"));
    }

    #[test]
    fn a_fabric_1_21_11_pack_reads_and_others_are_refused() {
        let entries: Vec<String> = ["modrinth.index.json", "overrides/config/a.toml", "overrides/mods/extra.jar", "client-overrides/options.txt", "server-overrides/server.properties", "overrides/"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let files = json!([
            file("mods/a.jar", "https://cdn.modrinth.com/data/AAAA/versions/1/a.jar"),
            { "path": "mods/server.jar", "env": { "client": "unsupported", "server": "required" }, "hashes": {}, "downloads": [] },
        ]);
        let plan = mrpack(&index(json!({ "minecraft": "1.21.11", "fabric-loader": "0.16.14" }), files.clone()), &entries, |_| false).unwrap();
        assert_eq!((plan.mc.as_str(), plan.loader.as_str(), plan.name.as_str()), ("1.21.11", "Fabric", "Cool Pack"));
        assert_eq!(plan.files.len(), 1);
        assert_eq!(plan.skipped, vec!["server.jar (server only)"]);
        let to: Vec<&str> = plan.copies.iter().map(|(_, t)| t.as_str()).collect();
        assert_eq!(to, vec!["config/a.toml", "mods/extra.jar", "options.txt"], "client-overrides after overrides; server-overrides never");
        assert!(plan.warnings.iter().any(|w| w.contains("0.16.14")));
        assert!(plan.warnings.iter().any(|w| w.contains("1 mod comes inside the pack")));
        assert_eq!(plan.mods(), 2);

        let refuse = |deps: Value| mrpack(&index(deps, json!([])), &[], |_| false).unwrap_err();
        assert!(refuse(json!({ "minecraft": "1.20.1", "forge": "47.2.0" })).contains("Minecraft 1.20.1 with Forge"));
        assert!(refuse(json!({ "minecraft": "1.21.11", "neoforge": "21.11.1" })).contains("with NeoForge"));
        assert!(refuse(json!({ "minecraft": "1.21.11", "quilt-loader": "0.26" })).contains("with Quilt"));
        assert!(refuse(json!({ "minecraft": "1.21.11", "fabric-loader": "0.19.5", "babric": "1" })).contains("babric"));
        assert!(mrpack(&index(json!({ "minecraft": "1.8.9", "forge": "11.15.1.2318" }), json!([])), &[], |_| false).is_ok());
        assert_eq!(mrpack(&index(json!({ "minecraft": "1.20.4" }), json!([])), &[], |_| false).unwrap().loader, "Vanilla");
    }

    #[test]
    fn a_pack_that_reaches_out_is_refused_whole() {
        let deps = json!({ "minecraft": "1.21.11", "fabric-loader": "0.19.5" });
        let one = |f: Value| mrpack(&index(deps.clone(), json!([f])), &[], |_| false).unwrap_err();
        assert!(one(file("../../evil.jar", "https://cdn.modrinth.com/x.jar")).contains("outside its folder"));
        assert!(one(file("sourclient/runtime-lock.json", "https://cdn.modrinth.com/x")).contains("Sour Client's own files"));
        assert!(one(file("mods/a.jar", "https://evil.example/a.jar")).contains("does not trust"));
        assert!(one(json!({ "path": "mods/a.jar", "hashes": { "sha1": "x" }, "downloads": ["https://cdn.modrinth.com/a.jar"] })).contains("checksum"));
        let bad_entry = vec!["overrides/../x.txt".to_string()];
        assert!(mrpack(&index(deps.clone(), json!([])), &bad_entry, |_| false).unwrap_err().contains("outside its folder"));
        let link = vec!["overrides/config/x".to_string()];
        assert!(mrpack(&index(deps, json!([])), &link, |_| true).unwrap_err().contains("link"));
    }

    #[test]
    fn our_export_reads_and_drops_java_args() {
        let entries: Vec<String> = ["sourclient-profile.json", "mods/keystrokes.jar", "config/a.cfg", "options.txt", "sourclient/x.json", "mods/sourclient-core-x.jar"].iter().map(|s| s.to_string()).collect();
        let settings = json!({ "format": 1, "name": "Bedwars", "gameVersion": "1.8.9", "modLoader": "Forge", "maxRamMb": 3072, "extraJavaArgs": "-javaagent:evil.jar", "javaMajor": 21 });
        let plan = sour(&settings, &entries, |_| false, "x.zip").unwrap();
        let to: Vec<&str> = plan.copies.iter().map(|(_, t)| t.as_str()).collect();
        assert_eq!(to, vec!["mods/keystrokes.jar", "config/a.cfg", "options.txt"]);
        assert_eq!(plan.skipped.len(), 2);
        assert!(plan.warnings.iter().any(|w| w.contains("Java arguments")));
        assert_eq!(plan.settings, json!({ "maxRamMb": 3072, "windowResolution": null }), "no extraJavaArgs, no javaMajor");
        assert!(sour(&json!({ "gameVersion": "1.12.2", "modLoader": "Forge" }), &[], |_| false, "x").is_err());
    }

    #[test]
    fn downloads_are_checked_and_copies_written() {
        let inst = tmp("run");
        let good = b"real jar bytes".to_vec();
        let file = PackFile { path: "mods/a.jar".into(), urls: vec!["https://cdn.modrinth.com/bad".into(), "https://cdn.modrinth.com/good".into()], sha1: sha1_of(&good), sha512: sha512_of(&good), size: 14 };
        let dl = |url: &str, to: &Path| -> Result<(), String> {
            fs::write(to, if url.ends_with("good") { good.as_slice() } else { b"tampered".as_slice() }).map_err(|e| e.to_string())
        };
        assert_eq!(fetch(&dl, &file, &inst).unwrap(), file.sha1, "a bad mirror falls through to the next one");
        assert_eq!(fs::read(inst.join("mods/a.jar")).unwrap(), good);
        let only_bad = PackFile { urls: vec!["https://cdn.modrinth.com/bad".into()], path: "mods/b.jar".into(), ..file.clone() };
        assert!(fetch(&dl, &only_bad, &inst).unwrap_err().contains("checksum"));
        assert!(!inst.join("mods/b.jar").exists() && !inst.join("mods/b.jar.part").exists());

        // the whole run on a real zip: copies land, modpack.json records them
        let pack = inst.join("pack.mrpack");
        let mut zip = zip::ZipWriter::new(fs::File::create(&pack).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        zip.start_file("modrinth.index.json", o).unwrap();
        zip.write_all(index(json!({ "minecraft": "1.21.11", "fabric-loader": "0.19.5" }), json!([])).to_string().as_bytes()).unwrap();
        zip.start_file("overrides/config/a.toml", o).unwrap();
        zip.write_all(b"x = 1").unwrap();
        zip.finish().unwrap();
        let plan = inspect(&pack, &json!({})).unwrap();
        let game = inst.join("game");
        let report = run(&plan, &pack, &game, &|_, _, _| {});
        assert_eq!((report.added, report.failed.len(), report.error.is_none()), (1, 0, true));
        assert_eq!(fs::read_to_string(game.join("config/a.toml")).unwrap(), "x = 1");
        let record: Value = serde_json::from_str(&fs::read_to_string(game.join("sourclient/modpack.json")).unwrap()).unwrap();
        assert_eq!(record["files"][0]["path"], "config/a.toml");
        assert_eq!(record["name"], "Cool Pack");
    }

    #[test]
    fn not_a_pack_says_so() {
        let d = tmp("notpack");
        fs::write(d.join("x.mrpack"), b"hello").unwrap();
        assert!(inspect(&d.join("x.mrpack"), &json!({})).unwrap_err().contains("not a zip"));
        let cf = d.join("cf.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&cf).unwrap());
        zip.start_file("manifest.json", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(br#"{"manifestType":"minecraftModpack"}"#).unwrap();
        zip.finish().unwrap();
        assert!(inspect(&cf, &json!({})).unwrap_err().contains("CurseForge"));
    }
}
